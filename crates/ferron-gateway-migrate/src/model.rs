//! Результат трансляции для контроллеров / отчётов.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use ferron_gateway_dataplane::{HostBlock, LocationBlock, PathType, Upstream};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranslationBundle {
    pub source_kind: String,
    pub source_name: String,
    pub source_namespace: String,
    pub hosts: Vec<HostBlock>,
    pub policies: Vec<TranslatedPolicy>,
    pub warnings: Vec<String>,
    pub annotations_seen: IndexMap<String, String>,
    pub compatibility_score: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslatedPolicy {
    pub name: String,
    pub rate_limit_rps: Option<u32>,
    pub auth_forward_url: Option<String>,
    pub canary_weight: Option<u8>,
    pub canary_service: Option<String>,
    pub ssl_redirect: bool,
    pub cors_origins: Vec<String>,
}

impl TranslationBundle {
    pub fn push_warning(&mut self, w: impl Into<String>) {
        self.warnings.push(w.into());
    }
}

pub fn host_from_rule(
    hostname: &str,
    https: bool,
    paths: Vec<(String, PathType, String, u16)>,
) -> HostBlock {
    let locations = paths
        .into_iter()
        .map(|(path, path_type, service, port)| LocationBlock {
            path,
            path_type,
            upstream: Some(Upstream {
                targets: vec![format!("http://{service}:{port}")],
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
        })
        .collect();
    HostBlock {
        hostname: if hostname.is_empty() {
            "_".into()
        } else {
            hostname.into()
        },
        listen_port: if https { 443 } else { 80 },
        https,
        control_plane: None,
        locations,
        default_proxy: None,
    }
}
