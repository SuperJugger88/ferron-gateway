//! Observability bridge: OTLP + Prometheus + Ferron control_plane span links.
//!
use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::status::FerronStatus;

/// FerronObservability configures request-correlated debugging that Ferron
/// embeds natively (W3C Trace Context, OTLP, control_plane metadata/span links).
#[derive(CustomResource, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[kube(
    group = "ferron.dev",
    version = "v1alpha1",
    kind = "FerronObservability",
    plural = "ferronobservabilities",
    shortname = "fobs",
    namespaced,
    status = "FerronStatus",
)]
#[serde(rename_all = "camelCase")]
pub struct FerronObservabilitySpec {
    /// Scope: cluster-wide when namespace empty + clusterScope, else namespaced.
    #[serde(default)]
    pub cluster_scope: bool,
    /// Selector of Gateways / Ingresses this profile applies to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<LabelSelector>,
    pub tracing: TracingSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<MetricsSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<LoggingSpec>,
    /// Injected as ferron.control_plane.* on every signal.
    #[serde(default)]
    pub control_plane: ControlPlaneMeta,
    /// Emit static OTEL span links from reconcile traces into dataplane request spans.
    #[serde(default = "default_true")]
    pub link_reconcile_spans: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct LabelSelector {
    #[serde(default)]
    pub match_labels: std::collections::BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TracingSpec {
    /// Always-on W3C traceparent propagation (Ferron default).
    #[serde(default = "default_true")]
    pub w3c_trace_context: bool,
    /// OTLP HTTP or gRPC endpoint, e.g. http://otel-collector:4318
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub otlp_endpoint: Option<String>,
    /// http/protobuf | grpc
    #[serde(default = "default_otlp_protocol")]
    pub protocol: String,
    #[serde(default = "default_service_name")]
    pub service_name: String,
    /// Trace export sample ratio. Propagation (W3C) stays on; only OTLP export is sampled.
    /// Default 0.1 — raise deliberately for debug; 1.0 is expensive in prod.
    #[serde(default = "default_sample_ratio")]
    pub sample_ratio: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSpec {
    /// Expose Ferron Prometheus scrape endpoint.
    #[serde(default = "default_true")]
    pub prometheus: bool,
    #[serde(default = "default_metrics_path")]
    pub path: String,
    #[serde(default)]
    pub statsd: bool,
    /// Create PodMonitor/ServiceMonitor. Off by default — enable when prometheus-operator CRDs exist.
    #[serde(default)]
    pub service_monitor: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoggingSpec {
    /// json | text
    #[serde(default = "default_json")]
    pub format: String,
    /// Access logs always carry trace id for single-grep debugging.
    #[serde(default = "default_true")]
    pub access_log: bool,
}

impl Default for LoggingSpec {
    fn default() -> Self {
        Self { format: default_json(), access_log: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct ControlPlaneMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cluster: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// Arbitrary extra ferron.control_plane.* keys.
    #[serde(default)]
    pub extra: std::collections::BTreeMap<String, String>,
}

fn default_true() -> bool { true }
fn default_otlp_protocol() -> String { "http/protobuf".into() }
fn default_service_name() -> String { "ferron-gateway".into() }
fn default_sample_ratio() -> f64 { 0.1 }
fn default_metrics_path() -> String { "/metrics".into() }
fn default_json() -> String { "json".into() }
