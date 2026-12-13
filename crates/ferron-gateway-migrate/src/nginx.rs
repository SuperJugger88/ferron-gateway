//! nginx-ingress → IR.

use ferron_gateway_dataplane::PathType;
use indexmap::IndexMap;

use crate::model::{TranslatedPolicy, TranslationBundle, host_from_rule};
use crate::{MigrateError, TranslatedAnnotation, compatibility_score, translate_annotation_key};

pub fn convert(value: &serde_yaml::Value) -> Result<TranslationBundle, MigrateError> {
    let meta = &value["metadata"];
    let name = meta["name"].as_str().unwrap_or("unnamed").to_string();
    let ns = meta["namespace"].as_str().unwrap_or("default").to_string();

    let mut annotations = IndexMap::new();
    if let Some(map) = meta.get("annotations").and_then(|a| a.as_mapping()) {
        for (k, v) in map {
            if let (Some(k), Some(v)) = (k.as_str(), v.as_str()) {
                annotations.insert(k.to_string(), v.to_string());
            }
        }
    }

    let tls_hosts: Vec<String> = value["spec"]["tls"]
        .as_sequence()
        .into_iter()
        .flatten()
        .filter_map(|t| t.get("hosts"))
        .filter_map(|h| h.as_sequence())
        .flatten()
        .filter_map(|h| h.as_str().map(str::to_string))
        .collect();

    let mut hosts = Vec::new();
    let rules = value["spec"]["rules"]
        .as_sequence()
        .cloned()
        .unwrap_or_default();
    for rule in rules {
        let hostname = rule["host"].as_str().unwrap_or("").to_string();
        let https = tls_hosts.iter().any(|h| h == &hostname)
            || annotations.keys().any(|k| k.contains("ssl-redirect"));
        let mut paths = Vec::new();
        if let Some(http_paths) = rule["http"]["paths"].as_sequence() {
            for p in http_paths {
                let path = p["path"].as_str().unwrap_or("/").to_string();
                let path_type = match p["pathType"].as_str().unwrap_or("Prefix") {
                    "Exact" => PathType::Exact,
                    "ImplementationSpecific" => PathType::Prefix,
                    _ => PathType::Prefix,
                };
                let svc = p["backend"]["service"]["name"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let port = p["backend"]["service"]["port"]["number"]
                    .as_u64()
                    .or_else(|| {
                        p["backend"]["service"]["port"]["number"]
                            .as_i64()
                            .map(|i| i as u64)
                    })
                    .unwrap_or(80) as u16;
                if svc.is_empty() {
                    continue;
                }
                paths.push((path, path_type, svc, port));
            }
        }
        hosts.push(host_from_rule(&hostname, https, paths));
    }

    let mut warnings = Vec::new();
    let mut policy = TranslatedPolicy {
        name: format!("{name}-from-nginx"),
        rate_limit_rps: None,
        auth_forward_url: None,
        canary_weight: None,
        canary_service: None,
        ssl_redirect: false,
        cors_origins: vec![],
    };

    for (k, v) in &annotations {
        match translate_annotation_key(k) {
            Some(TranslatedAnnotation::RateLimit) => {
                policy.rate_limit_rps = v.parse().ok();
            }
            Some(TranslatedAnnotation::Auth) => {
                if k.ends_with("auth-url") || k.contains("auth-url") {
                    policy.auth_forward_url = Some(v.clone());
                }
            }
            Some(TranslatedAnnotation::SslRedirect) => {
                policy.ssl_redirect = v == "true";
            }
            Some(TranslatedAnnotation::Cors) => {
                if v != "true" {
                    policy.cors_origins.push(v.clone());
                }
            }
            Some(TranslatedAnnotation::Canary) => {
                if k.ends_with("canary-weight") {
                    policy.canary_weight = v.parse().ok();
                }
            }
            Some(TranslatedAnnotation::UnsupportedSnippet) => {
                warnings.push(format!(
                    "snippet annotation {k} cannot be auto-migrated; use FerronPolicy"
                ));
            }
            Some(TranslatedAnnotation::Rewrite) => {
                warnings.push(format!(
                    "rewrite {k}={v} — verify path semantics (Ferron strips location prefix)"
                ));
            }
            Some(TranslatedAnnotation::Buffer) | None => {}
        }
    }

    let score = compatibility_score(&annotations, &["nginx.ingress.kubernetes.io/"]);

    Ok(TranslationBundle {
        source_kind: "Ingress".into(),
        source_name: name,
        source_namespace: ns,
        hosts,
        policies: vec![policy],
        warnings,
        annotations_seen: annotations,
        compatibility_score: score,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_basic_ingress() {
        let yaml = r#"
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: app
  namespace: default
  annotations:
    nginx.ingress.kubernetes.io/limit-rps: "50"
    nginx.ingress.kubernetes.io/ssl-redirect: "true"
spec:
  tls:
    - hosts: [app.example.com]
  rules:
    - host: app.example.com
      http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: app
                port:
                  number: 8080
"#;
        let v: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let bundle = convert(&v).unwrap();
        assert_eq!(bundle.hosts.len(), 1);
        assert_eq!(bundle.hosts[0].hostname, "app.example.com");
        assert!(bundle.hosts[0].https);
        assert_eq!(bundle.policies[0].rate_limit_rps, Some(50));
        assert!(bundle.compatibility_score >= 50);
    }
}
