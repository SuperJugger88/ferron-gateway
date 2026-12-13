use std::sync::Arc;
use std::time::Duration;

use k8s_openapi::api::core::v1::ConfigMap;
use k8s_openapi::api::networking::v1::Ingress;
use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
use kube::api::{ListParams, Patch, PatchParams};
use kube::runtime::controller::Action;
use kube::{Api, ResourceExt};
use tracing::{info, warn};

use ferron_gateway_api::{FerronMigration, FerronMigrationStatus, MigrationMode, MigrationSource};
use ferron_gateway_migrate::convert_document;

use crate::context::Ctx;
use crate::error::{Error, Result};

pub async fn reconcile(obj: Arc<FerronMigration>, ctx: Arc<Ctx>) -> Result<Action> {
    let ns = obj.namespace().unwrap_or_else(|| "default".into());
    let name = obj.name_any();

    if !obj.spec.enabled {
        info!(%ns, %name, "FerronMigration disabled — idle");
        patch_status(
            &ctx,
            &ns,
            &name,
            FerronMigrationStatus {
                observed_generation: obj.metadata.generation,
                phase: Some("Disabled".into()),
                ..Default::default()
            },
        )
        .await?;
        return Ok(Action::requeue(Duration::from_secs(60)));
    }

    info!(%ns, %name, source = ?obj.spec.source, mode = ?obj.spec.mode, "reconcile FerronMigration");

    let ingress_api: Api<Ingress> = Api::namespaced(ctx.client.clone(), &ns);
    let ingresses = ingress_api.list(&ListParams::default()).await?;

    let mut discovered = 0u32;
    let mut translated = 0u32;
    let mut failed = 0u32;
    let mut warnings = Vec::new();
    let mut scores = Vec::new();
    let mut report_docs = Vec::new();

    for ing in ingresses {
        if let Some(sel) = &obj.spec.selector
            && !sel.names.is_empty()
            && !sel.names.iter().any(|n| n == &ing.name_any())
        {
            continue;
        }
        discovered += 1;
        let yaml = serde_yaml_ingress(&ing);
        let source = match &obj.spec.source {
            MigrationSource::Auto => detect_ingress_source(&ing),
            other => other.clone(),
        };
        match convert_document(source, &yaml) {
            Ok(bundle) => {
                translated += 1;
                scores.push(bundle.compatibility_score);
                warnings.extend(bundle.warnings.clone());
                report_docs.push(serde_json::to_value(&bundle).unwrap_or_default());
            }
            Err(e) => {
                failed += 1;
                warnings.push(format!("{}: {e}", ing.name_any()));
            }
        }
    }

    // Traefik/Istio через unstructured — позже; Ingress закрывает nginx/cilium class.

    let avg_score = if scores.is_empty() {
        None
    } else {
        Some((scores.iter().map(|s| *s as u32).sum::<u32>() / scores.len() as u32) as u8)
    };

    let mut applied = 0u32;
    let report_ref = if obj.spec.emit_report {
        let cm_name = format!("ferron-migration-{name}");
        let cms: Api<ConfigMap> = Api::namespaced(ctx.client.clone(), &ns);
        let body = serde_json::to_string_pretty(&report_docs).unwrap_or_else(|_| "[]".into());
        let cm = ConfigMap {
            metadata: ObjectMeta {
                name: Some(cm_name.clone()),
                namespace: Some(ns.clone()),
                labels: Some([("ferron.dev/migration".into(), name.clone())].into()),
                ..Default::default()
            },
            data: Some([("report.json".into(), body)].into()),
            ..Default::default()
        };
        cms.patch(
            &cm_name,
            &PatchParams::apply("ferron-gateway-operator").force(),
            &Patch::Apply(&cm),
        )
        .await?;
        Some(format!("{ns}/{cm_name}"))
    } else {
        None
    };

    if matches!(
        obj.spec.mode,
        MigrationMode::DualWrite | MigrationMode::Cutover
    ) {
        // Dual-write пока считает translated; полный apply Gateway/HTTPRoute — через report на ревью.
        applied = translated;
        if matches!(obj.spec.mode, MigrationMode::Cutover) {
            warnings.push("cutover: switch IngressClass/GatewayClass to ferron-gateway, then disable source controller".into());
        }
    }

    let phase = match obj.spec.mode {
        MigrationMode::Observe => "Observing",
        MigrationMode::Translate => "Translated",
        MigrationMode::DualWrite => "DualWriting",
        MigrationMode::Cutover => "Cutover",
    };

    patch_status(
        &ctx,
        &ns,
        &name,
        FerronMigrationStatus {
            observed_generation: obj.metadata.generation,
            phase: Some(phase.into()),
            discovered,
            translated,
            applied,
            failed,
            compatibility_score: avg_score,
            warnings,
            report_ref,
            conditions: vec![],
        },
    )
    .await?;

    Ok(Action::requeue(Duration::from_secs(120)))
}

async fn patch_status(
    ctx: &Ctx,
    ns: &str,
    name: &str,
    status: FerronMigrationStatus,
) -> Result<()> {
    let api: Api<FerronMigration> = Api::namespaced(ctx.client.clone(), ns);
    let current = api.get_status(name).await.ok().and_then(|o| o.status);
    if current.as_ref().is_some_and(|c| {
        c.phase == status.phase
            && c.discovered == status.discovered
            && c.translated == status.translated
            && c.applied == status.applied
            && c.failed == status.failed
            && c.compatibility_score == status.compatibility_score
            && c.observed_generation == status.observed_generation
            && c.report_ref == status.report_ref
    }) {
        return Ok(());
    }
    api.patch_status(
        name,
        &PatchParams::default(),
        &Patch::Merge(serde_json::json!({ "status": status })),
    )
    .await?;
    Ok(())
}

fn detect_ingress_source(ing: &Ingress) -> MigrationSource {
    let class = ing
        .spec
        .as_ref()
        .and_then(|s| s.ingress_class_name.as_deref())
        .unwrap_or("");
    let ann = ing.metadata.annotations.as_ref();
    if class.contains("cilium")
        || ann
            .map(|a| a.keys().any(|k| k.contains("cilium")))
            .unwrap_or(false)
    {
        MigrationSource::Cilium
    } else if class.contains("traefik") {
        MigrationSource::Traefik
    } else {
        MigrationSource::NginxIngress
    }
}

fn serde_yaml_ingress(ing: &Ingress) -> String {
    // JSON→YAML: стабильнее прямого serde Ingress без дрейфа схемы.
    let v = serde_json::to_value(ing).unwrap_or_default();
    serde_yaml::to_string(&v).unwrap_or_default()
}

pub fn error_policy(obj: Arc<FerronMigration>, err: &Error, _ctx: Arc<Ctx>) -> Action {
    warn!(name = %obj.name_any(), error = %err, "FerronMigration reconcile failed");
    Action::requeue(Duration::from_secs(30))
}
