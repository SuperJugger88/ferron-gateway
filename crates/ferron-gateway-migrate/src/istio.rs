//! Istio VirtualService / Gateway → IR.

use ferron_gateway_dataplane::PathType;
use indexmap::IndexMap;

use crate::model::{TranslatedPolicy, TranslationBundle, host_from_rule};
use crate::{MigrateError, compatibility_score};

pub fn convert(value: &serde_yaml::Value) -> Result<TranslationBundle, MigrateError> {
    let kind = value["kind"].as_str().unwrap_or("VirtualService");
    match kind {
        "VirtualService" => convert_virtual_service(value),
        "Gateway" => convert_istio_gateway(value),
        other => Err(MigrateError::UnsupportedKind(other.into())),
    }
}

fn convert_virtual_service(value: &serde_yaml::Value) -> Result<TranslationBundle, MigrateError> {
    let meta = &value["metadata"];
    let name = meta["name"].as_str().unwrap_or("unnamed").to_string();
    let ns = meta["namespace"].as_str().unwrap_or("default").to_string();

    let hosts_meta: Vec<String> = value["spec"]["hosts"]
        .as_sequence()
        .into_iter()
        .flatten()
        .filter_map(|h| h.as_str().map(str::to_string))
        .collect();

    let mut warnings = Vec::new();
    let mut all_hosts = Vec::new();
    let http = value["spec"]["http"]
        .as_sequence()
        .cloned()
        .unwrap_or_default();

    for hostname in &hosts_meta {
        let mut paths = Vec::new();
        let mut canary_weight = None;
        let mut canary_service = None;

        for route in &http {
            let match_path = route["match"]
                .as_sequence()
                .and_then(|m| m.first())
                .and_then(|m| m.get("uri"))
                .map(|u| {
                    u.get("prefix")
                        .or_else(|| u.get("exact"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("/")
                        .to_string()
                })
                .unwrap_or_else(|| "/".into());

            let path_type = if route["match"]
                .as_sequence()
                .and_then(|m| m.first())
                .and_then(|m| m.get("uri"))
                .and_then(|u| u.get("exact"))
                .is_some()
            {
                PathType::Exact
            } else {
                PathType::Prefix
            };

            let destinations = route["route"].as_sequence().cloned().unwrap_or_default();
            if destinations.is_empty() {
                continue;
            }
            // Primary: max weight, иначе первый.
            let primary = destinations
                .iter()
                .max_by_key(|d| d["weight"].as_u64().unwrap_or(100))
                .unwrap();
            let svc = primary["destination"]["host"]
                .as_str()
                .unwrap_or("")
                .to_string();
            let port = primary["destination"]["port"]["number"]
                .as_u64()
                .unwrap_or(80) as u16;

            if destinations.len() > 1 {
                for d in &destinations {
                    let w = d["weight"].as_u64().unwrap_or(0) as u8;
                    let host = d["destination"]["host"].as_str().unwrap_or("");
                    if w < 100 && host != svc {
                        canary_weight = Some(w);
                        canary_service = Some(host.to_string());
                    }
                }
            }

            if !svc.is_empty() {
                paths.push((match_path, path_type, svc, port));
            }
        }

        all_hosts.push(host_from_rule(hostname, true, paths));
        if canary_weight.is_some() {
            warnings.push(format!(
                "canary weights detected on {hostname} — emitted as FerronPolicy"
            ));
        }

        let _ = (canary_weight, canary_service);
    }

    // Canary из первого http-route с несколькими destination.
    let mut canary_weight = None;
    let mut canary_service = None;
    for route in &http {
        let destinations = route["route"].as_sequence().cloned().unwrap_or_default();
        if destinations.len() > 1 {
            for d in destinations {
                let w = d["weight"].as_u64().unwrap_or(0) as u8;
                if w > 0 && w < 100 {
                    canary_weight = Some(w);
                    canary_service = d["destination"]["host"].as_str().map(str::to_string);
                }
            }
        }
    }

    Ok(TranslationBundle {
        source_kind: "VirtualService".into(),
        source_name: name.clone(),
        source_namespace: ns,
        hosts: all_hosts,
        policies: vec![TranslatedPolicy {
            name: format!("{name}-from-istio"),
            rate_limit_rps: None,
            auth_forward_url: None,
            canary_weight,
            canary_service,
            ssl_redirect: true,
            cors_origins: vec![],
        }],
        warnings,
        annotations_seen: IndexMap::new(),
        compatibility_score: 85,
    })
}

fn convert_istio_gateway(value: &serde_yaml::Value) -> Result<TranslationBundle, MigrateError> {
    let meta = &value["metadata"];
    let name = meta["name"].as_str().unwrap_or("unnamed").to_string();
    let ns = meta["namespace"].as_str().unwrap_or("default").to_string();
    let mut hosts = Vec::new();
    let servers = value["spec"]["servers"]
        .as_sequence()
        .cloned()
        .unwrap_or_default();
    for server in servers {
        let https = server["port"]["protocol"].as_str() == Some("HTTPS");
        let port = server["port"]["number"]
            .as_u64()
            .unwrap_or(if https { 443 } else { 80 }) as u16;
        for h in server["hosts"].as_sequence().into_iter().flatten() {
            let hostname = h.as_str().unwrap_or("*");
            let mut host = host_from_rule(
                hostname,
                https,
                vec![(
                    "/".into(),
                    PathType::Prefix,
                    format!("{name}-placeholder"),
                    port,
                )],
            );
            host.listen_port = port;
            hosts.push(host);
        }
    }
    Ok(TranslationBundle {
        source_kind: "Gateway".into(),
        source_name: name,
        source_namespace: ns,
        hosts,
        policies: vec![],
        warnings: vec![
            "Istio Gateway translated as host listeners; bind VirtualServices next".into(),
        ],
        annotations_seen: IndexMap::new(),
        compatibility_score: compatibility_score(&IndexMap::new(), &[]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_virtualservice_canary() {
        let yaml = r#"
apiVersion: networking.istio.io/v1beta1
kind: VirtualService
metadata:
  name: reviews
  namespace: default
spec:
  hosts: [reviews.example.com]
  http:
    - match:
        - uri:
            prefix: /
      route:
        - destination:
            host: reviews-v1
            port:
              number: 9080
          weight: 90
        - destination:
            host: reviews-v2
            port:
              number: 9080
          weight: 10
"#;
        let v: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let bundle = convert(&v).unwrap();
        assert_eq!(bundle.policies[0].canary_weight, Some(10));
        assert_eq!(
            bundle.policies[0].canary_service.as_deref(),
            Some("reviews-v2")
        );
    }
}
