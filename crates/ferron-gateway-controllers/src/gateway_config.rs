use std::sync::Arc;
use std::time::Duration;

use k8s_openapi::api::core::v1::ConfigMap;
use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
use kube::api::{Patch, PatchParams};
use kube::runtime::controller::Action;
use kube::{Api, ResourceExt};
use tracing::{info, warn};

use ferron_gateway_api::{FerronGatewayConfig, FerronStatus};
use ferron_gateway_dataplane::{
    ControlPlaneBlock, FerronConfig, GlobalBlock, GlobalTls, ObservabilityBlock, config_hash,
    render_ferron_conf,
};
use indexmap::IndexMap;

use crate::context::Ctx;
use crate::error::{Error, Result};

pub async fn reconcile(obj: Arc<FerronGatewayConfig>, ctx: Arc<Ctx>) -> Result<Action> {
    let name = obj.name_any();
    let mut meta = IndexMap::new();
    meta.insert("controller".into(), "ferron-gateway".into());
    meta.insert("gateway_config".into(), name.clone());

    let tls = obj.spec.tls.as_ref();
    let cfg = FerronConfig {
        global: GlobalBlock {
            control_plane: ControlPlaneBlock {
                metadata: meta,
                span_links: vec![ferron_gateway_dataplane::SpanLink {
                    // Стабильные id от имени ресурса — иначе hash конфига меняется каждый reconcile.
                    trace_id: Ctx::span_id_for(&format!("trace/ferrongatewayconfig/{name}"))
                        .repeat(2),
                    span_id: Ctx::span_id_for(&format!("ferrongatewayconfig/{name}")),
                    sampled: true,
                    attributes: IndexMap::from([
                        ("relationship".into(), "manages".into()),
                        ("resource_type".into(), "ferrongatewayconfig".into()),
                        ("resource_name".into(), name.clone()),
                    ]),
                }],
            },
            observability: Some(ObservabilityBlock {
                service_name: "ferron-gateway".into(),
                otlp_endpoint: None,
                protocol: "http/protobuf".into(),
                prometheus: true,
                access_log_json: true,
            }),
            admin_listen: Some(obj.spec.dataplane.admin_listen.clone()),
            tls: tls.map(|t| GlobalTls {
                acme: t.acme,
                on_demand: t.on_demand,
                min_version: t.min_version.clone(),
                acme_directory: t.acme_directory.clone(),
            }),
        },
        hosts: vec![],
    };

    let conf = render_ferron_conf(&cfg)?;
    let hash = config_hash(&conf);

    // Cluster-scoped CR → ConfigMap в ferron-system.
    let cms: Api<ConfigMap> = Api::namespaced(ctx.client.clone(), "ferron-system");
    let cm = ConfigMap {
        metadata: ObjectMeta {
            name: Some(format!("ferron-gateway-{name}")),
            namespace: Some("ferron-system".into()),
            labels: Some(
                [
                    ("app.kubernetes.io/name".into(), "ferron-gateway".into()),
                    ("ferron.dev/gateway-config".into(), name.clone()),
                ]
                .into(),
            ),
            ..Default::default()
        },
        data: Some([("ferron.conf".into(), conf.clone())].into()),
        ..Default::default()
    };
    let cm_name = format!("ferron-gateway-{name}");
    let should_write = match cms.get(&cm_name).await {
        Ok(existing) => existing
            .data
            .as_ref()
            .and_then(|d| d.get("ferron.conf"))
            .map(|c| c.as_str() != conf.as_str())
            .unwrap_or(true),
        Err(_) => true,
    };
    if should_write {
        cms.patch(
            &cm_name,
            &PatchParams::apply("ferron-gateway-operator").force(),
            &Patch::Apply(&cm),
        )
        .await
        .map_err(Error::Kube)?;
    }

    let generation = obj.metadata.generation.unwrap_or(0);
    let already_ready = obj.status.as_ref().is_some_and(|s| {
        s.phase.as_deref() == Some("Ready")
            && s.config_hash.as_deref() == Some(hash.as_str())
            && s.observed_generation == Some(generation)
    });
    if should_write || !already_ready {
        info!(%name, %hash, should_write, "FerronGatewayConfig synced");
    }
    if !already_ready {
        let api: Api<FerronGatewayConfig> = Api::all(ctx.client.clone());
        let status = FerronStatus::ready(generation, hash);
        api.patch_status(
            &name,
            &PatchParams::default(),
            &Patch::Merge(serde_json::json!({ "status": status })),
        )
        .await?;
    }

    Ok(Action::requeue(Duration::from_secs(300)))
}

pub fn error_policy(obj: Arc<FerronGatewayConfig>, err: &Error, _ctx: Arc<Ctx>) -> Action {
    warn!(name = %obj.name_any(), error = %err, "FerronGatewayConfig reconcile failed");
    Action::requeue(Duration::from_secs(30))
}
