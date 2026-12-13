use std::sync::Arc;
use std::time::Duration;

use indexmap::IndexMap;
use k8s_openapi::api::core::v1::ConfigMap;
use k8s_openapi::api::networking::v1::Ingress;
use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
use kube::api::{Patch, PatchParams};
use kube::runtime::controller::Action;
use kube::{Api, ResourceExt};
use tracing::{debug, info, warn};

use ferron_gateway_dataplane::{
    ControlPlaneBlock, FerronConfig, GlobalBlock, HostBlock, LocationBlock, ObservabilityBlock,
    PathType, SpanLink, Upstream, config_hash, render_ferron_conf,
};

use crate::context::Ctx;
use crate::error::{Error, Result};

const CONTROLLER: &str = "ferron.dev/gateway-controller";

pub async fn reconcile(obj: Arc<Ingress>, ctx: Arc<Ctx>) -> Result<Action> {
    let ns = obj.namespace().unwrap_or_else(|| "default".into());
    let name = obj.name_any();

    if !claimed(&obj) {
        debug!(%ns, %name, "ingress not claimed by ferron-gateway — skip");
        return Ok(Action::requeue(Duration::from_secs(600)));
    }

    info!(%ns, %name, "reconcile Ingress → Ferron");

    let hosts = build_hosts(&obj, &ctx)?;
    let mut meta = IndexMap::new();
    meta.insert("controller".into(), "ferron-gateway".into());
    meta.insert("resource_type".into(), "ingress".into());
    meta.insert("resource_name".into(), name.clone());
    meta.insert("resource_namespace".into(), ns.clone());

    let cfg = FerronConfig {
        global: GlobalBlock {
            control_plane: ControlPlaneBlock {
                metadata: meta,
                span_links: vec![SpanLink {
                    trace_id: Ctx::span_id_for(&format!("trace/{ns}/{name}")).repeat(2),
                    span_id: Ctx::span_id_for(&format!("{ns}/{name}")),
                    sampled: true,
                    attributes: IndexMap::from([
                        ("relationship".into(), "manages".into()),
                        ("resource_type".into(), "ingress".into()),
                        ("resource_name".into(), name.clone()),
                        ("resource_namespace".into(), ns.clone()),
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
            admin_listen: Some("127.0.0.1:9980".into()),
            tls: None,
        },
        hosts,
    };

    let conf = render_ferron_conf(&cfg)?;
    let hash = config_hash(&conf);
    let cm_name = format!("ferron-ingress-{name}");
    let cms: Api<ConfigMap> = Api::namespaced(ctx.client.clone(), &ns);
    let cm = ConfigMap {
        metadata: ObjectMeta {
            name: Some(cm_name.clone()),
            namespace: Some(ns.clone()),
            labels: Some(
                [
                    (
                        "app.kubernetes.io/managed-by".into(),
                        "ferron-gateway".into(),
                    ),
                    ("ferron.dev/ingress".into(), name.clone()),
                ]
                .into(),
            ),
            annotations: Some([("ferron.dev/config-hash".into(), hash)].into()),
            ..Default::default()
        },
        data: Some([("ferron.conf".into(), conf)].into()),
        ..Default::default()
    };
    cms.patch(
        &cm_name,
        &PatchParams::apply("ferron-gateway-operator").force(),
        &Patch::Apply(&cm),
    )
    .await?;

    Ok(Action::requeue(Duration::from_secs(300)))
}

fn claimed(ing: &Ingress) -> bool {
    if let Some(class) = ing
        .spec
        .as_ref()
        .and_then(|s| s.ingress_class_name.as_deref())
    {
        return class == "ferron" || class == CONTROLLER;
    }
    ing.metadata
        .annotations
        .as_ref()
        .and_then(|a| a.get("kubernetes.io/ingress.class"))
        .map(|c| c == "ferron")
        .unwrap_or(false)
}

fn build_hosts(ing: &Ingress, _ctx: &Ctx) -> Result<Vec<HostBlock>> {
    let spec = ing
        .spec
        .as_ref()
        .ok_or_else(|| Error::Message("missing spec".into()))?;
    let tls_hosts: Vec<&str> = spec
        .tls
        .as_ref()
        .into_iter()
        .flatten()
        .flat_map(|t| t.hosts.iter().flatten().map(String::as_str))
        .collect();

    let mut hosts = Vec::new();
    for rule in spec.rules.iter().flatten() {
        let hostname = rule.host.clone().unwrap_or_else(|| "_".into());
        let https = tls_hosts.iter().any(|h| *h == hostname);
        let mut locations = Vec::new();
        if let Some(http) = &rule.http {
            for p in &http.paths {
                let path = p.path.clone().unwrap_or_else(|| "/".into());
                let path_type = match p.path_type.as_str() {
                    "Exact" => PathType::Exact,
                    _ => PathType::Prefix,
                };
                let backend = p.backend.service.as_ref().ok_or_else(|| {
                    Error::Message(format!("ingress path {path} missing service backend"))
                })?;
                let port = backend.port.as_ref().and_then(|p| p.number).unwrap_or(80);
                let target = format!(
                    "http://{}.{}.svc:{}",
                    backend.name,
                    ing.namespace().unwrap_or_else(|| "default".into()),
                    port
                );

                locations.push(LocationBlock {
                    path,
                    path_type,
                    upstream: Some(Upstream {
                        targets: vec![target],
                        load_balancing: "p2c-ewma".into(),
                        health_checks: true,
                        circuit_breaking: true,
                        retry_budgets: true,
                    }),
                    canary: None,
                    rate_limit: None,
                    abuse: None,
                    security_headers: true,
                    rewrite_strip_prefix: None,
                    redirect: None,
                    auth: None,
                    timeout_secs: None,
                });
            }
        }
        hosts.push(HostBlock {
            hostname,
            listen_port: if https { 443 } else { 80 },
            https,
            control_plane: None,
            locations,
            default_proxy: None,
        });
    }
    Ok(hosts)
}

pub fn error_policy(obj: Arc<Ingress>, err: &Error, _ctx: Arc<Ctx>) -> Action {
    warn!(name = %obj.name_any(), error = %err, "Ingress reconcile failed");
    Action::requeue(Duration::from_secs(30))
}
