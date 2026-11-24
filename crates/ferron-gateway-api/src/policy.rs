//! Traffic / security policies attached to Gateways, Routes, or Services.
//!
use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::status::FerronStatus;

/// FerronPolicy is the single attachment point for rate limits, auth, CORS,
/// canaries, abuse bans, and security headers — compiled into Ferron host/location blocks.
#[derive(CustomResource, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[kube(
    group = "ferron.dev",
    version = "v1alpha1",
    kind = "FerronPolicy",
    plural = "ferronpolicies",
    shortname = "fpol",
    namespaced,
    status = "FerronStatus",
)]
#[serde(rename_all = "camelCase")]
pub struct FerronPolicySpec {
    /// What this policy targets (Gateway / HTTPRoute / Ingress / Service).
    pub target_ref: PolicyTargetRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit: Option<RateLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<AuthPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cors: Option<CorsPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canary: Option<CanaryPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub security_headers: Option<SecurityHeaders>,
    /// Ferron abuse protection / automatic bans (unique vs nginx/Traefik).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abuse: Option<AbusePolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<TimeoutPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewrite: Option<RewritePolicy>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PolicyTargetRef {
    /// gateway.networking.k8s.io | networking.k8s.io | ""
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Gateway | HTTPRoute | Ingress | Service
    pub kind: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_name: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RateLimit {
    pub requests_per_second: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst: Option<u32>,
    /// ip | header:<name> | jwt_sub
    #[serde(default = "default_key")]
    pub key: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuthPolicy {
    /// basic | forward | mtls
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forward_url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CorsPolicy {
    #[serde(default)]
    pub allow_origins: Vec<String>,
    #[serde(default)]
    pub allow_methods: Vec<String>,
    #[serde(default)]
    pub allow_headers: Vec<String>,
    #[serde(default)]
    pub allow_credentials: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_age_seconds: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CanaryPolicy {
    /// Weight 0..=100 sent to canary upstream.
    pub weight: u8,
    pub canary_service: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canary_port: Option<u16>,
    /// Optional header match that forces canary (sticky / debug).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
}

/// When this block is present, secure browser defaults turn on (HSTS / frame deny / nosniff).
/// CSP and referrer stay explicit — wrong CSP breaks apps, so devops must set them.
#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct SecurityHeaders {
    #[serde(default = "default_true")]
    pub hsts: bool,
    #[serde(default = "default_true")]
    pub frame_deny: bool,
    #[serde(default = "default_true")]
    pub content_type_nosniff: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer_policy: Option<String>,
}

/// Opt-in: presence of this block opts the target into Ferron abuse bans.
#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AbusePolicy {
    /// Enable Ferron automatic abuse bans.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Ban duration seconds after threshold. Tune per threat model.
    #[serde(default = "default_ban")]
    pub ban_seconds: u32,
    /// Fail2ban-style jail name for external integration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail2ban_jail: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct TimeoutPolicy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_seconds: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct RewritePolicy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redirect: Option<String>,
}

fn default_key() -> String { "ip".into() }
fn default_true() -> bool { true }
fn default_ban() -> u32 { 600 }
