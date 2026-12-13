//! Конвертеры чужих контроллеров → Ferron Gateway.

mod cilium;
mod istio;
mod model;
mod nginx;
mod traefik;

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

/// YAML чужого контроллера → IR Ferron Gateway.
pub fn convert_document(
    source: MigrationSource,
    yaml: &str,
) -> Result<TranslationBundle, MigrateError> {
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

/// Грубая оценка совместимости аннотаций.
pub fn compatibility_score(
    annotations: &indexmap::IndexMap<String, String>,
    known_prefixes: &[&str],
) -> u8 {
    if annotations.is_empty() {
        return 100;
    }
    let mut known = 0u32;
    let total = annotations.len() as u32;
    for key in annotations.keys() {
        if known_prefixes.iter().any(|p| key.starts_with(p))
            && translate_annotation_key(key).is_some()
        {
            known += 1;
        } else if known_prefixes.iter().any(|p| key.starts_with(p)) {
            // Префикс знакомый, маппера ещё нет.
        } else {
            known += 1; // чужие аннотации не считаем несовместимостью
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
        "configuration-snippet" | "server-snippet" => {
            Some(TranslatedAnnotation::UnsupportedSnippet)
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use ferron_gateway_api::MigrationSource;
    use indexmap::IndexMap;

    #[test]
    fn compatibility_score_empty_is_100() {
        let a = IndexMap::new();
        assert_eq!(
            compatibility_score(&a, &["nginx.ingress.kubernetes.io/"]),
            100
        );
    }

    #[test]
    fn translate_known_annotations() {
        assert_eq!(
            translate_annotation_key("nginx.ingress.kubernetes.io/limit-rps"),
            Some(TranslatedAnnotation::RateLimit)
        );
        assert_eq!(
            translate_annotation_key("nginx.ingress.kubernetes.io/configuration-snippet"),
            Some(TranslatedAnnotation::UnsupportedSnippet)
        );
        assert_eq!(translate_annotation_key("unrelated.io/foo"), None);
    }

    #[test]
    fn convert_document_auto_nginx() {
        let yaml = r#"
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: x
  namespace: ns
spec:
  rules:
    - host: x.test
      http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: svc
                port:
                  number: 80
"#;
        let bundle = convert_document(MigrationSource::Auto, yaml).unwrap();
        assert_eq!(bundle.source_name, "x");
        assert_eq!(bundle.hosts[0].hostname, "x.test");
    }

    #[test]
    fn convert_document_unknown_kind_errors() {
        let yaml = "apiVersion: v1
kind: ConfigMap
metadata:
  name: x
";
        let err = convert_document(MigrationSource::Istio, yaml).unwrap_err();
        assert!(matches!(err, MigrateError::UnsupportedKind(_)));
    }
}
