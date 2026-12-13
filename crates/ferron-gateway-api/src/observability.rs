//! OTLP / Prometheus / control_plane span links.

use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::status::FerronStatus;

/// Профиль observability dataplane (W3C Trace Context, OTLP, control_plane).
#[derive(CustomResource, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[kube(
    group = "ferron.dev",
    version = "v1alpha1",
    kind = "FerronObservability",
    plural = "ferronobservabilities",
    shortname = "fobs",
    namespaced,
    status = "FerronStatus"
)]
#[serde(rename_all = "camelCase")]
pub struct FerronObservabilitySpec {
    /// Кластерный профиль при `clusterScope`.
    #[serde(default)]
    pub cluster_scope: bool,
    /// К каким Gateway/Ingress применять.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<LabelSelector>,
    pub tracing: TracingSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<MetricsSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<LoggingSpec>,
    /// Метаданные `ferron.control_plane.*` на сигналах.
    #[serde(default)]
    pub control_plane: ControlPlaneMeta,
    /// Линковать reconcile-span оператора с request-span dataplane.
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
    /// W3C traceparent (в Ferron включено по сути всегда).
    #[serde(default = "default_true")]
    pub w3c_trace_context: bool,
    /// OTLP endpoint, например http://otel-collector:4318
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub otlp_endpoint: Option<String>,
    /// http/protobuf | grpc
    #[serde(default = "default_otlp_protocol")]
    pub protocol: String,
    #[serde(default = "default_service_name")]
    pub service_name: String,
    /// Sample export в OTLP (propagation не отключается). По умолчанию 0.1.
    #[serde(default = "default_sample_ratio")]
    pub sample_ratio: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSpec {
    /// Prometheus scrape endpoint Ferron.
    #[serde(default = "default_true")]
    pub prometheus: bool,
    #[serde(default = "default_metrics_path")]
    pub path: String,
    #[serde(default)]
    pub statsd: bool,
    /// ServiceMonitor. Выкл. по умолчанию — включать при наличии prometheus-operator.
    #[serde(default)]
    pub service_monitor: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoggingSpec {
    /// json | text
    #[serde(default = "default_json")]
    pub format: String,
    /// Access log с trace id.
    #[serde(default = "default_true")]
    pub access_log: bool,
}

impl Default for LoggingSpec {
    fn default() -> Self {
        Self {
            format: default_json(),
            access_log: true,
        }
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
    /// Доп. ключи ferron.control_plane.*.
    #[serde(default)]
    pub extra: std::collections::BTreeMap<String, String>,
}

fn default_true() -> bool {
    true
}
fn default_otlp_protocol() -> String {
    "http/protobuf".into()
}
fn default_service_name() -> String {
    "ferron-gateway".into()
}
fn default_sample_ratio() -> f64 {
    0.1
}
fn default_metrics_path() -> String {
    "/metrics".into()
}
fn default_json() -> String {
    "json".into()
}
