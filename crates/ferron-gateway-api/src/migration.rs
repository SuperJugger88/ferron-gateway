//! Миграция с nginx / Traefik / Istio / Cilium (как converters у VictoriaMetrics).

use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Конвертация чужих Ingress/Gateway/VirtualService в ресурсы Ferron Gateway.
///
/// Включается через `spec.enabled` (observe → translate → dual-write → cutover).
#[derive(CustomResource, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[kube(
    group = "ferron.dev",
    version = "v1alpha1",
    kind = "FerronMigration",
    plural = "ferronmigrations",
    shortname = "fmig",
    namespaced,
    status = "FerronMigrationStatus"
)]
#[serde(rename_all = "camelCase")]
pub struct FerronMigrationSpec {
    /// Главный рубильник — без true пайплайн спит.
    #[serde(default)]
    pub enabled: bool,
    /// nginx-ingress | traefik | istio | cilium | auto
    pub source: MigrationSource,
    /// observe | translate | dual-write | cutover
    #[serde(default)]
    pub mode: MigrationMode,
    /// Фильтр объектов для конвертации.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<MigrationSelector>,
    /// Целевой GatewayClass.
    #[serde(default = "default_gateway_class")]
    pub target_gateway_class: String,
    /// Не удалять исходные объекты на cutover.
    #[serde(default = "default_true")]
    pub preserve_source: bool,
    /// Писать отчёт конвертации в ConfigMap.
    #[serde(default = "default_true")]
    pub emit_report: bool,
    /// Префиксы аннотаций для маппинга.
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
    /// Только discovery и оценка совместимости.
    #[default]
    Observe,
    /// Сгенерировать перевод в report/status.
    Translate,
    /// Применить перевод, трафик ещё у старого контроллера.
    DualWrite,
    /// Переключить class на Ferron и выйти из dual-write.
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
    /// Например nginx.ingress.kubernetes.io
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
    /// Оценка покрытия аннотаций 0..=100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compatibility_score: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<k8s_openapi::apimachinery::pkg::apis::meta::v1::Condition>,
}

fn default_gateway_class() -> String {
    "ferron".into()
}
fn default_true() -> bool {
    true
}
