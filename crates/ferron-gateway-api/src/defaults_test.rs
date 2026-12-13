#![cfg(test)]

use kube::CustomResourceExt;

use crate::{
    AbusePolicy, ApiClaims, DataplaneMode, DataplaneSpec, FerronGatewayConfig,
    FerronGatewayConfigSpec, FerronMigration, FerronMigrationSpec, FerronObservability,
    FerronPolicy, FerronPolicySpec, FerronStatus, MigrationMode, MigrationSource, PolicyTargetRef,
    RateLimit, SecurityHeaders, TlsDefaults, TracingSpec, UpstreamDefaults,
};

#[test]
fn dataplane_defaults_are_safe() {
    let json = serde_json::json!({
        "dataplane": {}
    });
    let spec: FerronGatewayConfigSpec = serde_json::from_value(json).unwrap();
    assert_eq!(spec.dataplane.mode, DataplaneMode::Deployment);
    assert_eq!(spec.dataplane.replicas, 2);
    assert!(spec.dataplane.validate_before_reload);
    assert_eq!(spec.dataplane.admin_listen, "127.0.0.1:9980");
    assert!(spec.claims.gateway_api);
    assert!(spec.claims.ingress);
}

#[test]
fn tls_and_upstream_defaults() {
    let tls: TlsDefaults = serde_json::from_value(serde_json::json!({})).unwrap();
    assert!(!tls.acme);
    assert!(!tls.on_demand);
    assert_eq!(tls.min_version, "1.2");

    let up: UpstreamDefaults = serde_json::from_value(serde_json::json!({})).unwrap();
    assert_eq!(up.load_balancing, "p2c-ewma");
    assert!(up.health_checks && up.circuit_breaking && up.retry_budgets);
}

#[test]
fn observability_sampling_default_is_frugal() {
    let t: TracingSpec = serde_json::from_value(serde_json::json!({})).unwrap();
    assert!(t.w3c_trace_context);
    assert!((t.sample_ratio - 0.1).abs() < f64::EPSILON);
}

#[test]
fn migration_defaults_are_safe() {
    let spec: FerronMigrationSpec = serde_json::from_value(serde_json::json!({
        "source": "nginx-ingress"
    }))
    .unwrap();
    assert!(!spec.enabled);
    assert_eq!(spec.mode, MigrationMode::Observe);
    assert!(spec.preserve_source);
    assert!(spec.emit_report);
    assert_eq!(spec.target_gateway_class, "ferron");
}

#[test]
fn security_headers_defaults_harden_when_present() {
    let h: SecurityHeaders = serde_json::from_value(serde_json::json!({})).unwrap();
    assert!(h.hsts && h.frame_deny && h.content_type_nosniff);
    assert!(h.csp.is_none());
}

#[test]
fn abuse_policy_opt_in_defaults() {
    let a: AbusePolicy = serde_json::from_value(serde_json::json!({})).unwrap();
    assert!(a.enabled);
    assert_eq!(a.ban_seconds, 600);
}

#[test]
fn rate_limit_default_key_is_ip() {
    let r: RateLimit =
        serde_json::from_value(serde_json::json!({"requestsPerSecond": 10})).unwrap();
    assert_eq!(r.key, "ip");
}

#[test]
fn crds_have_ferron_group() {
    let g = FerronGatewayConfig::crd();
    assert_eq!(g.spec.group, "ferron.dev");
    let p = FerronPolicy::crd();
    assert_eq!(p.spec.names.kind, "FerronPolicy");
    let o = FerronObservability::crd();
    assert_eq!(o.spec.names.plural, "ferronobservabilities");
    let m = FerronMigration::crd();
    assert_eq!(m.spec.names.short_names.as_ref().unwrap()[0], "fmig");
}

#[test]
fn policy_roundtrip() {
    let spec = FerronPolicySpec {
        target_ref: PolicyTargetRef {
            group: Some("gateway.networking.k8s.io".into()),
            kind: "HTTPRoute".into(),
            name: "app".into(),
            namespace: None,
            section_name: None,
        },
        rate_limit: Some(RateLimit {
            requests_per_second: 50,
            burst: Some(20),
            key: "ip".into(),
        }),
        auth: None,
        cors: None,
        canary: None,
        security_headers: Some(SecurityHeaders::default()),
        abuse: None,
        timeout: None,
        rewrite: None,
    };
    let v = serde_json::to_value(&spec).unwrap();
    let back: FerronPolicySpec = serde_json::from_value(v).unwrap();
    assert_eq!(back.target_ref.name, "app");
    assert_eq!(back.rate_limit.unwrap().requests_per_second, 50);
}

#[test]
fn api_claims_default() {
    let c = ApiClaims::default();
    assert_eq!(c.controller_name, "ferron.dev/gateway-controller");
}

#[test]
fn dataplane_spec_image_default() {
    let d: DataplaneSpec = serde_json::from_value(serde_json::json!({})).unwrap();
    assert!(d.image.contains("ferron"));
}

#[test]
fn migration_source_serde() {
    let s: MigrationSource = serde_json::from_value(serde_json::json!("cilium")).unwrap();
    assert_eq!(s, MigrationSource::Cilium);
}

#[test]
fn status_ready_and_degraded() {
    let ready = FerronStatus::ready(3, "abc123");
    assert_eq!(ready.phase.as_deref(), Some("Ready"));
    assert_eq!(ready.observed_generation, Some(3));
    assert_eq!(ready.config_hash.as_deref(), Some("abc123"));
    assert!(ready.message.is_none());
    assert_eq!(ready.conditions.len(), 1);
    assert_eq!(ready.conditions[0].type_, "Ready");
    assert_eq!(ready.conditions[0].status, "True");

    let deg = FerronStatus::degraded(4, "Boom", "failed to apply");
    assert_eq!(deg.phase.as_deref(), Some("Degraded"));
    assert_eq!(deg.observed_generation, Some(4));
    assert!(deg.config_hash.is_none());
    assert_eq!(deg.message.as_deref(), Some("failed to apply"));
    assert_eq!(deg.conditions[0].reason, "Boom");
    assert_eq!(deg.conditions[0].status, "False");
}

#[test]
fn logging_spec_default() {
    let l = crate::LoggingSpec::default();
    assert_eq!(l.format, "json");
    assert!(l.access_log);
}
