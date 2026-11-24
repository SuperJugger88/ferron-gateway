//! Shared status helpers.
//!
use k8s_openapi::apimachinery::pkg::apis::meta::v1::Condition;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Common progressive status used across Ferron Gateway CRs.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FerronStatus {
    /// Observed generation of the spec.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_generation: Option<i64>,
    /// Human-readable phase: Pending | Ready | Degraded | Migrating | Failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// Standard Kubernetes conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    /// Last rendered Ferron config hash (sha256 hex).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_hash: Option<String>,
    /// Optional message for operators.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl FerronStatus {
    pub fn ready(generation: i64, config_hash: impl Into<String>) -> Self {
        Self {
            observed_generation: Some(generation),
            phase: Some("Ready".into()),
            conditions: vec![condition("Ready", "True", "Reconciled", "resource is ready")],
            config_hash: Some(config_hash.into()),
            message: None,
        }
    }

    pub fn degraded(generation: i64, reason: &str, message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            observed_generation: Some(generation),
            phase: Some("Degraded".into()),
            conditions: vec![condition("Ready", "False", reason, &message)],
            config_hash: None,
            message: Some(message),
        }
    }
}

fn condition(type_: &str, status: &str, reason: &str, message: &str) -> Condition {
    Condition {
        type_: type_.into(),
        status: status.into(),
        reason: reason.into(),
        message: message.into(),
        last_transition_time: chrono_now(),
        observed_generation: None,
    }
}

fn chrono_now() -> k8s_openapi::apimachinery::pkg::apis::meta::v1::Time {
    k8s_openapi::apimachinery::pkg::apis::meta::v1::Time(k8s_openapi::jiff::Timestamp::now())
}
