//! Built-in migration from nginx / Traefik / Istio / Cilium (VictoriaMetrics-style).
//!
use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};


/// FerronMigration converts foreign Ingress / Gateway / VirtualService objects
/// into Ferron Gateway-managed Gateway API + FerronPolicy resources.
///
/// Enable like VictoriaMetrics `VMServiceScrape` converters for Prometheus Operator:
/// set `spec.enabled: true` and pick a source; the controller dual-reads and optionally
/// dual-writes until cutover.
#[derive(CustomResource, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[kube(
    group = "ferron.dev",
    version = "v1alpha1",
    kind = "FerronMigration",
    plural = "ferronmigrations",
    shortname = "fmig",
    namespaced,
    status = "FerronMigrationStatus",
)]
#[serde(rename_all = "camelCase")]
pub struct FerronMigrationSpec {
    /// Master switch — migration pipeline is inert until true.
    #[serde(default)]
    pub enabled: bool,
    /// nginx-ingress | traefik | istio | cilium | auto
    pub source: MigrationSource,
    /// observe | translate | dual-write | cutover
    #[serde(default)]
    pub mode: MigrationMode,
    /// Restrict conversion to matching objects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<MigrationSelector>,
    /// Target GatewayClass / controller name for translated routes.
    #[serde(default = "default_gateway_class")]
    pub target_gateway_class: String,
    /// Preserve original objects (do not delete on cutover).
    #[serde(default = "default_true")]
    pub preserve_source: bool,
    /// Write dry-run translation report ConfigMap.
    #[serde(default = "default_true")]
    pub emit_report: bool,
    /// Map of known annotation prefixes to translate.
    #[serde(default)]
    pub annotation_maps: AnnotationMaps,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MigrationSource {
    NginxIngress,
    Traefik,
    Istio,
    Cilium,
    Auto,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MigrationMode {
    /// Read-only discovery + compatibility score.
    #[default]
    Observe,
    /// Emit translated Gateway/HTTPRoute/FerronPolicy YAML into status/report.
    Translate,
    /// Apply translated objects while leaving source controllers serving traffic.
    DualWrite,
    /// Flip IngressClass/GatewayClass ownership to Ferron Gateway and stop dual-write.
    Cutover,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct MigrationSelector {
    #[serde(default)]
    pub match_labels: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub namespaces: Vec<String>,
    #[serde(default)]
    pub names: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationMaps {
    /// e.g. nginx.ingress.kubernetes.io
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nginx_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traefik_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub istio_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cilium_prefix: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct FerronMigrationStatus {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_generation: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(default)]
    pub discovered: u32,
    #[serde(default)]
    pub translated: u32,
    #[serde(default)]
    pub applied: u32,
    #[serde(default)]
    pub failed: u32,
    /// 0..=100 estimated annotation coverage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compatibility_score: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<k8s_openapi::apimachinery::pkg::apis::meta::v1::Condition>,
}

fn default_gateway_class() -> String { "ferron".into() }
fn default_true() -> bool { true }
