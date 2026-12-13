//! HTTPRoute → ferron.conf.

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use indexmap::IndexMap;
use k8s_openapi::api::core::v1::ConfigMap;
use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
use kube::api::{Patch, PatchParams};
use kube::runtime::controller::{Action, Controller};
use kube::runtime::watcher::Config;
use kube::{Api, ResourceExt};
use tracing::{info, warn};

use ferron_gateway_dataplane::{
    ControlPlaneBlock, FerronConfig, GlobalBlock, HostBlock, LocationBlock, ObservabilityBlock,
    PathType, SpanLink, Upstream, config_hash, render_ferron_conf,
};
use gateway_api::httproutes::{HttpRoute, HttpRouteRulesMatchesPathType};

use crate::context::Ctx;
use crate::error::{Error, Result};

pub async fn run(ctx: Arc<Ctx>) {
    let routes = Api::<HttpRoute>::all(ctx.client.clone());
    Controller::new(routes, Config::default())
        .run(reconcile, error_policy, ctx)
        .for_each(|_| futures::future::ready(()))
        .await;
}

pub async fn reconcile(obj: Arc<HttpRoute>, ctx: Arc<Ctx>) -> Result<Action> {
    let ns = obj.namespace().unwrap_or_else(|| "default".into());
    let name = obj.name_any();

    if !parent_claimed(&obj) {
        return Ok(Action::requeue(Duration::from_secs(600)));
    }

    info!(%ns, %name, "reconcile HTTPRoute → Ferron");

    let hostnames = obj
        .spec
        .hostnames
        .clone()
        .unwrap_or_else(|| vec!["_".into()]);

    let mut locations = Vec::new();
    for rule in obj.spec.rules.iter().flatten() {
        let matches = rule.matches.clone().unwrap_or_default();
        let backends = rule.backend_refs.clone().unwrap_or_default();
        if backends.is_empty() {
            continue;
        }
        let backend = &backends[0];
        let port = backend.port.unwrap_or(80);
        let target = format!(
            "http://{}.{}.svc:{}",
            backend.name,
            backend.namespace.as_deref().unwrap_or(&ns),
            port
        );

        if matches.is_empty() {
            locations.push(location("/".into(), PathType::Prefix, target));
        } else {
            for m in matches {
                let (path, pt) = match m.path.as_ref() {
                    Some(p) => {
                        let pt = match p.r#type {
                            Some(HttpRouteRulesMatchesPathType::Exact) => PathType::Exact,
                            Some(HttpRouteRulesMatchesPathType::RegularExpression) => {
                                PathType::Regex
                            }
                            _ => PathType::Prefix,
                        };
                        (p.value.clone().unwrap_or_else(|| "/".into()), pt)
                    }
                    None => ("/".into(), PathType::Prefix),
                };
                locations.push(location(path, pt, target.clone()));
            }
        }
    }

    let hosts: Vec<HostBlock> = hostnames
        .into_iter()
        .map(|hostname| HostBlock {
            hostname,
            listen_port: 443,
            https: true,
            control_plane: None,
            locations: locations.clone(),
            default_proxy: None,
        })
        .collect();

    let mut meta = IndexMap::new();
    meta.insert("controller".into(), "ferron-gateway".into());
    meta.insert("resource_type".into(), "httproute".into());
    meta.insert("resource_name".into(), name.clone());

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
                        ("resource_type".into(), "httproute".into()),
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
            admin_listen: None,
            tls: None,
        },
        hosts,
    };

    let conf = render_ferron_conf(&cfg)?;
    let hash = config_hash(&conf);
    let cm_name = format!("ferron-httproute-{name}");
    let cms: Api<ConfigMap> = Api::namespaced(ctx.client.clone(), &ns);
    let cm = ConfigMap {
        metadata: ObjectMeta {
            name: Some(cm_name.clone()),
            namespace: Some(ns.clone()),
            labels: Some(
                [(
                    "app.kubernetes.io/managed-by".into(),
                    "ferron-gateway".into(),
                )]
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

fn location(path: String, path_type: PathType, target: String) -> LocationBlock {
    LocationBlock {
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
    }
}

fn parent_claimed(route: &HttpRoute) -> bool {
    route.spec.parent_refs.iter().flatten().any(|p| {
        p.name.contains("ferron") || p.group.as_deref() == Some("gateway.networking.k8s.io")
    })
}

pub fn error_policy(obj: Arc<HttpRoute>, err: &Error, _ctx: Arc<Ctx>) -> Action {
    warn!(name = %obj.name_any(), error = %err, "HTTPRoute reconcile failed");
    Action::requeue(Duration::from_secs(30))
}
