//! Cilium Ingress / CEC → IR.

use ferron_gateway_dataplane::PathType;
use indexmap::IndexMap;

use crate::model::{TranslatedPolicy, TranslationBundle, host_from_rule};
use crate::{MigrateError, compatibility_score};

pub fn convert(value: &serde_yaml::Value) -> Result<TranslationBundle, MigrateError> {
    let kind = value["kind"].as_str().unwrap_or("");
    match kind {
        "Ingress" => convert_cilium_ingress(value),
        "CiliumEnvoyConfig" | "CiliumClusterwideEnvoyConfig" => convert_cec(value),
        other => Err(MigrateError::UnsupportedKind(other.into())),
    }
}

fn convert_cilium_ingress(value: &serde_yaml::Value) -> Result<TranslationBundle, MigrateError> {
    // Форма как у networking Ingress; отличаются cilium-аннотации.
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

    let mut hosts = Vec::new();
    for rule in value["spec"]["rules"].as_sequence().into_iter().flatten() {
        let hostname = rule["host"].as_str().unwrap_or("");
        let mut paths = Vec::new();
        for p in rule["http"]["paths"].as_sequence().into_iter().flatten() {
            let path = p["path"].as_str().unwrap_or("/");
            let svc = p["backend"]["service"]["name"].as_str().unwrap_or("");
            let port = p["backend"]["service"]["port"]["number"]
                .as_u64()
                .unwrap_or(80) as u16;
            if !svc.is_empty() {
                paths.push((path.to_string(), PathType::Prefix, svc.to_string(), port));
            }
        }
        hosts.push(host_from_rule(hostname, true, paths));
    }

    let mut warnings = Vec::new();
    if annotations
        .keys()
        .any(|k| k.contains("lb-mode") || k.contains("websocket"))
    {
        warnings.push("Cilium LB / websocket annotations mapped to Ferron defaults".into());
    }

    Ok(TranslationBundle {
        source_kind: "Ingress".into(),
        source_name: name.clone(),
        source_namespace: ns,
        hosts,
        policies: vec![TranslatedPolicy {
            name: format!("{name}-from-cilium"),
            rate_limit_rps: None,
            auth_forward_url: None,
            canary_weight: None,
            canary_service: None,
            ssl_redirect: true,
            cors_origins: vec![],
        }],
        warnings,
        annotations_seen: annotations.clone(),
        compatibility_score: compatibility_score(&annotations, &["ingress.cilium.io/"]),
    })
}

fn convert_cec(value: &serde_yaml::Value) -> Result<TranslationBundle, MigrateError> {
    let meta = &value["metadata"];
    let name = meta["name"].as_str().unwrap_or("unnamed").to_string();
    let ns = meta["namespace"].as_str().unwrap_or("default").to_string();
    Ok(TranslationBundle {
        source_kind: value["kind"].as_str().unwrap_or("CiliumEnvoyConfig").into(),
        source_name: name,
        source_namespace: ns,
        hosts: vec![],
        policies: vec![],
        warnings: vec![
            "CiliumEnvoyConfig is Envoy xDS native — Ferron Gateway translates high-level listeners only; review manually".into(),
        ],
        annotations_seen: IndexMap::new(),
        compatibility_score: 40,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_cilium_ingress() {
        let yaml = r#"
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: cilium-app
  namespace: default
  annotations:
    ingress.cilium.io/websocket: "enabled"
spec:
  ingressClassName: cilium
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
                  number: 80
"#;
        let v: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let bundle = convert(&v).unwrap();
        assert_eq!(bundle.hosts[0].hostname, "app.example.com");
        assert!(!bundle.warnings.is_empty());
    }
}
