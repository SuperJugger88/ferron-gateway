//! Cluster-scoped dataplane / GatewayClass parameters.
//!
use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::status::FerronStatus;

/// FerronGatewayConfig parameterizes the Ferron 3 dataplane Deployment/DaemonSet
/// attached to a GatewayClass (`parametersRef`).
#[derive(CustomResource, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[kube(
    group = "ferron.dev",
    version = "v1alpha1",
    kind = "FerronGatewayConfig",
    plural = "ferrongatewayconfigs",
    shortname = "fgc",
    status = "FerronStatus",
)]
#[serde(rename_all = "camelCase")]
pub struct FerronGatewayConfigSpec {
    /// Dataplane placement and Ferron image.
    pub dataplane: DataplaneSpec,
    /// TLS / ACME defaults applied to every listener unless overridden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<TlsDefaults>,
    /// Default load-balancing & resilience for backends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<UpstreamDefaults>,
    /// Which stock APIs this controller claims.
    #[serde(default)]
    pub claims: ApiClaims,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DataplaneSpec {
    /// Placement topology. Default Deployment (safe, no hostNetwork). DaemonSet is an explicit
    /// ops choice (node-local proxy / Cilium-like) — pick it only with a clear networking plan.
    #[serde(default = "default_mode")]
    pub mode: DataplaneMode,
    /// Ferron container image.
    #[serde(default = "default_ferron_image")]
    pub image: String,
    /// Replicas when mode=Deployment.
    #[serde(default = "default_replicas")]
    pub replicas: i32,
    /// Admin API bind for live reload / status (Ferron unique).
    #[serde(default = "default_admin_addr")]
    pub admin_listen: String,
    /// Run `ferron validate` + `ferron doctor` before publishing config.
    #[serde(default = "default_true")]
    pub validate_before_reload: bool,
    /// Extra Ferron CLI args.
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
    /// Automatic ACME for public hostnames. Off by default — needs public DNS + challenge path;
    /// enable per environment, do not assume cluster egress/DNS.
    #[serde(default)]
    pub acme: bool,
    /// ACME directory URL (defaults to Let's Encrypt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acme_directory: Option<String>,
    /// Challenge: Http01 | TlsAlpn01 | Dns01.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<String>,
    /// On-demand ACME for unknown hostnames (SaaS custom domains). Off by default:
    /// powerful but abuse-prone (SNI spam) — enable only behind allowlists / known SaaS flows.
    #[serde(default)]
    pub on_demand: bool,
    /// Minimum TLS version. Default 1.2 for compatibility; set "1.3" when clients allow.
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
    /// Ferron retry budgets prevent retry storms (Istio-inspired, Ferron-native).
    #[serde(default = "default_true")]
    pub retry_budgets: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiClaims {
    /// Reconcile Gateway API Gateways/HTTPRoutes/GRPCRoutes.
    #[serde(default = "default_true")]
    pub gateway_api: bool,
    /// Reconcile networking.k8s.io/v1 Ingress (class `ferron` only — never steals other classes).
    #[serde(default = "default_true")]
    pub ingress: bool,
    /// Ingress class name / GatewayClass name this instance owns.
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

fn default_mode() -> DataplaneMode { DataplaneMode::Deployment }
fn default_ferron_image() -> String { "ghcr.io/ferronweb/ferron:3".into() }
fn default_replicas() -> i32 { 2 }
fn default_admin_addr() -> String { "127.0.0.1:9980".into() }
fn default_true() -> bool { true }
fn default_tls_min() -> String { "1.2".into() }
fn default_lb() -> String { "p2c-ewma".into() }
fn default_controller_name() -> String { "ferron.dev/gateway-controller".into() }
