//! Traefik IngressRoute → IR.

use ferron_gateway_dataplane::PathType;
use indexmap::IndexMap;

use crate::model::{TranslatedPolicy, TranslationBundle, host_from_rule};
use crate::{MigrateError, compatibility_score};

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

    let entry_points = value["spec"]["entryPoints"]
        .as_sequence()
        .cloned()
        .unwrap_or_default();
    let https = entry_points.iter().any(|e| e.as_str() == Some("websecure"));

    let mut paths = Vec::new();
    let mut hostname = String::new();
    let routes = value["spec"]["routes"]
        .as_sequence()
        .cloned()
        .unwrap_or_default();
    for route in routes {
        let match_expr = route["match"].as_str().unwrap_or("");
        let (host, path) = parse_traefik_match(match_expr);
        if hostname.is_empty() {
            hostname = host;
        }
        let services = route["services"].as_sequence().cloned().unwrap_or_default();
        for svc in services {
            let svc_name = svc["name"].as_str().unwrap_or("").to_string();
            let port = svc["port"].as_u64().unwrap_or(80) as u16;
            if !svc_name.is_empty() {
                paths.push((path.clone(), PathType::Prefix, svc_name, port));
            }
        }
    }

    let mut warnings = Vec::new();
    if value["spec"].get("tls").is_some() && !https {
        warnings.push("tls block present — marking host as https".into());
    }

    let hosts = vec![host_from_rule(
        &hostname,
        https || value["spec"].get("tls").is_some(),
        paths,
    )];
    let score = compatibility_score(
        &annotations,
        &["traefik.ingress.kubernetes.io/", "traefik.io/"],
    );

    Ok(TranslationBundle {
        source_kind: value["kind"].as_str().unwrap_or("IngressRoute").into(),
        source_name: name.clone(),
        source_namespace: ns,
        hosts,
        policies: vec![TranslatedPolicy {
            name: format!("{name}-from-traefik"),
            rate_limit_rps: None,
            auth_forward_url: None,
            canary_weight: None,
            canary_service: None,
            ssl_redirect: https,
            cors_origins: vec![],
        }],
        warnings,
        annotations_seen: annotations,
        compatibility_score: score,
    })
}

fn parse_traefik_match(expr: &str) -> (String, String) {
    // Traefik match: Host(`x`) && PathPrefix(`/y`).
    let mut host = String::new();
    let mut path = "/".to_string();
    if let Some(start) = expr.find("Host(`") {
        let rest = &expr[start + 6..];
        if let Some(end) = rest.find('`') {
            host = rest[..end].to_string();
        }
    }
    for key in ["PathPrefix(`", "Path(`"] {
        if let Some(start) = expr.find(key) {
            let rest = &expr[start + key.len()..];
            if let Some(end) = rest.find('`') {
                path = rest[..end].to_string();
            }
        }
    }
    (host, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_ingressroute() {
        let yaml = r#"
apiVersion: traefik.io/v1alpha1
kind: IngressRoute
metadata:
  name: app
  namespace: default
spec:
  entryPoints: [websecure]
  routes:
    - match: Host(`app.example.com`) && PathPrefix(`/api`)
      kind: Rule
      services:
        - name: app
          port: 8080
  tls: {}
"#;
        let v: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let bundle = convert(&v).unwrap();
        assert_eq!(bundle.hosts[0].hostname, "app.example.com");
        assert_eq!(bundle.hosts[0].locations[0].path, "/api");
        assert!(bundle.hosts[0].https);
    }
}
