//! Параметры dataplane / GatewayClass.

use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::status::FerronStatus;

/// Параметры Ferron 3 dataplane для GatewayClass (`parametersRef`).
#[derive(CustomResource, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[kube(
    group = "ferron.dev",
    version = "v1alpha1",
    kind = "FerronGatewayConfig",
    plural = "ferrongatewayconfigs",
    shortname = "fgc",
    status = "FerronStatus"
)]
#[serde(rename_all = "camelCase")]
pub struct FerronGatewayConfigSpec {
    pub dataplane: DataplaneSpec,
    /// TLS/ACME defaults для listeners.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<TlsDefaults>,
    /// LB / health / circuit / retry defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<UpstreamDefaults>,
    /// Какие API (Gateway/Ingress) забирает этот инстанс.
    #[serde(default)]
    pub claims: ApiClaims,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DataplaneSpec {
    /// По умолчанию Deployment; DaemonSet — осознанный node-local выбор.
    #[serde(default = "default_mode")]
    pub mode: DataplaneMode,
    #[serde(default = "default_ferron_image")]
    pub image: String,
    /// Только для mode=Deployment.
    #[serde(default = "default_replicas")]
    pub replicas: i32,
    /// Admin API (reload/status); лучше 127.0.0.1.
    #[serde(default = "default_admin_addr")]
    pub admin_listen: String,
    /// `ferron validate`/`doctor` перед публикацией конфига.
    #[serde(default = "default_true")]
    pub validate_before_reload: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_args: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub enum DataplaneMode {
    #[default]
    Deployment,
    DaemonSet,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct TlsDefaults {
    /// ACME. Выкл. по умолчанию — нужны DNS и challenge.
    #[serde(default)]
    pub acme: bool,
    /// URL ACME directory (по умолчанию Let's Encrypt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acme_directory: Option<String>,
    /// Challenge: Http01 | TlsAlpn01 | Dns01.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<String>,
    /// On-demand ACME для неизвестных host. Выкл. по умолчанию (риск SNI-abuse).
    #[serde(default)]
    pub on_demand: bool,
    /// Мин. TLS. По умолчанию 1.2; 1.3 — если клиенты позволяют.
    #[serde(default = "default_tls_min")]
    pub min_version: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpstreamDefaults {
    /// random | round-robin | least-conn | p2c-ewma
    #[serde(default = "default_lb")]
    pub load_balancing: String,
    #[serde(default = "default_true")]
    pub health_checks: bool,
    #[serde(default = "default_true")]
    pub circuit_breaking: bool,
    /// Retry budgets Ferron — защита от retry storm.
    #[serde(default = "default_true")]
    pub retry_budgets: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiClaims {
    #[serde(default = "default_true")]
    pub gateway_api: bool,
    /// Только Ingress с class `ferron`.
    #[serde(default = "default_true")]
    pub ingress: bool,
    /// Имя controller/class этого инстанса.
    #[serde(default = "default_controller_name")]
    pub controller_name: String,
}

impl Default for ApiClaims {
    fn default() -> Self {
        Self {
            gateway_api: true,
            ingress: true,
            controller_name: default_controller_name(),
        }
    }
}

fn default_mode() -> DataplaneMode {
    DataplaneMode::Deployment
}
fn default_ferron_image() -> String {
    "ghcr.io/ferronweb/ferron:3".into()
}
fn default_replicas() -> i32 {
    2
}
fn default_admin_addr() -> String {
    "127.0.0.1:9980".into()
}
fn default_true() -> bool {
    true
}
fn default_tls_min() -> String {
    "1.2".into()
}
fn default_lb() -> String {
    "p2c-ewma".into()
}
fn default_controller_name() -> String {
    "ferron.dev/gateway-controller".into()
}
