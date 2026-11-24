//! Foreign controller → Ferron Gateway translation (VictoriaMetrics-style enable switch).
//!
mod nginx;
mod traefik;
mod istio;
mod cilium;
mod model;

pub use model::*;

use ferron_gateway_api::MigrationSource;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MigrateError {
    #[error("unsupported document kind: {0}")]
    UnsupportedKind(String),
    #[error("yaml error: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Message(String),
}

/// Convert a raw YAML document from a foreign controller into Ferron Gateway IR.
pub fn convert_document(source: MigrationSource, yaml: &str) -> Result<TranslationBundle, MigrateError> {
    let value: serde_yaml::Value = serde_yaml::from_str(yaml)?;
    let kind = value
        .get("kind")
        .and_then(|k| k.as_str())
        .unwrap_or("")
        .to_string();
    let api = value
        .get("apiVersion")
        .and_then(|k| k.as_str())
        .unwrap_or("")
        .to_string();

    let detected = detect_source(&api, &kind, source.clone());
    match detected {
        MigrationSource::NginxIngress => nginx::convert(&value),
        MigrationSource::Traefik => traefik::convert(&value),
        MigrationSource::Istio => istio::convert(&value),
        MigrationSource::Cilium => cilium::convert(&value),
        MigrationSource::Auto => Err(MigrateError::Message(
            "could not auto-detect source controller".into(),
        )),
    }
}

fn detect_source(api: &str, kind: &str, requested: MigrationSource) -> MigrationSource {
    if requested != MigrationSource::Auto {
        return requested;
    }
    if api.starts_with("networking.k8s.io") && kind == "Ingress" {
        return MigrationSource::NginxIngress;
    }
    if api.contains("traefik") {
        return MigrationSource::Traefik;
    }
    if api.contains("istio") {
        return MigrationSource::Istio;
    }
    if api.contains("cilium") {
        return MigrationSource::Cilium;
    }
    MigrationSource::Auto
}

/// Rough compatibility score for a set of annotations given known maps.
pub fn compatibility_score(annotations: &indexmap::IndexMap<String, String>, known_prefixes: &[&str]) -> u8 {
    if annotations.is_empty() {
        return 100;
    }
    let mut known = 0u32;
    let total = annotations.len() as u32;
    for key in annotations.keys() {
        if known_prefixes.iter().any(|p| key.starts_with(p)) && translate_annotation_key(key).is_some() {
            known += 1;
        } else if known_prefixes.iter().any(|p| key.starts_with(p)) {
            // recognized prefix but no mapper yet
        } else {
            known += 1; // non-controller annotations ignored as compatible
        }
    }
    ((known * 100) / total.max(1)) as u8
}

pub fn translate_annotation_key(key: &str) -> Option<TranslatedAnnotation> {
    let k = key.rsplit('/').next().unwrap_or(key);
    match k {
        "rewrite-target" | "rewrite-path" => Some(TranslatedAnnotation::Rewrite),
        "ssl-redirect" | "force-ssl-redirect" => Some(TranslatedAnnotation::SslRedirect),
        "limit-rps" | "rate-limit" | "ratelimit.average" => Some(TranslatedAnnotation::RateLimit),
        "auth-url" | "forwardauth.address" | "auth-type" => Some(TranslatedAnnotation::Auth),
        "enable-cors" | "cors-allow-origin" => Some(TranslatedAnnotation::Cors),
        "canary" | "canary-weight" => Some(TranslatedAnnotation::Canary),
        "proxy-body-size" | "buffering" => Some(TranslatedAnnotation::Buffer),
        "configuration-snippet" | "server-snippet" => Some(TranslatedAnnotation::UnsupportedSnippet),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslatedAnnotation {
    Rewrite,
    SslRedirect,
    RateLimit,
    Auth,
    Cors,
    Canary,
    Buffer,
    UnsupportedSnippet,
}
