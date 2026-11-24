//! CRD-типы Ferron Gateway поверх Gateway API / Ingress.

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

pub const GROUP: &str = "ferron.dev";
pub const VERSION: &str = "v1alpha1";

#[cfg(test)]
mod defaults_test;
