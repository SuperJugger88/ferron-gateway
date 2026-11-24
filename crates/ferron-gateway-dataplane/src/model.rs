//! Intermediate representation between K8s objects and Ferron config.
//!
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Full Ferron configuration document Ferron Gateway intends to publish.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FerronConfig {
    pub global: GlobalBlock,
    pub hosts: Vec<HostBlock>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GlobalBlock {
    pub control_plane: ControlPlaneBlock,
    pub observability: Option<ObservabilityBlock>,
    pub admin_listen: Option<String>,
    pub tls: Option<GlobalTls>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ControlPlaneBlock {
    pub metadata: IndexMap<String, String>,
    pub span_links: Vec<SpanLink>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpanLink {
    pub trace_id: String,
    pub span_id: String,
    pub sampled: bool,
    pub attributes: IndexMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservabilityBlock {
    pub service_name: String,
    pub otlp_endpoint: Option<String>,
    pub protocol: String,
    pub prometheus: bool,
    pub access_log_json: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalTls {
    pub acme: bool,
    pub on_demand: bool,
    pub min_version: String,
    pub acme_directory: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostBlock {
    pub hostname: String,
    pub listen_port: u16,
    pub https: bool,
    pub control_plane: Option<ControlPlaneBlock>,
    pub locations: Vec<LocationBlock>,
    pub default_proxy: Option<Upstream>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocationBlock {
    pub path: String,
    pub path_type: PathType,
    pub upstream: Option<Upstream>,
    pub canary: Option<CanarySplit>,
    pub rate_limit: Option<RateLimitCfg>,
    pub abuse: Option<AbuseCfg>,
    pub security_headers: bool,
    pub rewrite_strip_prefix: Option<String>,
    pub redirect: Option<String>,
    pub auth: Option<AuthCfg>,
    pub timeout_secs: Option<u32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "PascalCase")]
pub enum PathType {
    Exact,
    #[default]
    Prefix,
    Regex,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Upstream {
    pub targets: Vec<String>,
    pub load_balancing: String,
    pub health_checks: bool,
    pub circuit_breaking: bool,
    pub retry_budgets: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanarySplit {
    pub weight: u8,
    pub canary: Upstream,
    pub header: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitCfg {
    pub rps: u32,
    pub burst: Option<u32>,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbuseCfg {
    pub enabled: bool,
    pub ban_seconds: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthCfg {
    pub mode: String,
    pub forward_url: Option<String>,
}
