//! Ferron Gateway CRD surface: control-plane types beyond stock Gateway API / Ingress.
//!
//! Ferron Gateway keeps Gateway API and Ingress as the user-facing traffic APIs and adds
//! policy, observability, dataplane, and migration resources that expose Ferron 3
//! capabilities Controllers like nginx/Traefik/Istio/Cilium do not ship natively.
//!
pub mod gateway_config;
pub mod migration;
pub mod observability;
pub mod policy;
pub mod status;

pub use gateway_config::*;
pub use migration::*;
pub use observability::*;
pub use policy::*;
pub use status::*;

/// API group for all Ferron Gateway custom resources.
pub const GROUP: &str = "ferron.dev";
/// Storage / served version.
pub const VERSION: &str = "v1alpha1";
