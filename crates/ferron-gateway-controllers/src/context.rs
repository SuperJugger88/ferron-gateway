use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use kube::Client;
use uuid::Uuid;

#[derive(Clone)]
pub struct Ctx {
    pub client: Client,
    /// Process-level OTEL trace id (не класть в ferron.conf — ломает config hash).
    pub reconcile_trace_id: Arc<String>,
}

impl Ctx {
    pub fn new(client: Client) -> Arc<Self> {
        let id = Uuid::new_v4().simple().to_string() + &Uuid::new_v4().simple().to_string();
        let reconcile_trace_id = Arc::new(id[..32].to_string());
        Arc::new(Self {
            client,
            reconcile_trace_id,
        })
    }

    /// Стабильный 16-hex id от ключа ресурса — чтобы hash конфига не плясал между reconcile.
    pub fn span_id_for(resource_key: &str) -> String {
        let mut h = DefaultHasher::new();
        resource_key.hash(&mut h);
        format!("{:016x}", h.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn span_id_is_stable_for_same_key() {
        let a = Ctx::span_id_for("ns/name");
        let b = Ctx::span_id_for("ns/name");
        assert_eq!(a, b);
        assert_eq!(a.len(), 16);
        assert_ne!(a, Ctx::span_id_for("other"));
    }

    #[test]
    fn uuid_simple_is_32_hex() {
        assert_eq!(uuid::Uuid::new_v4().simple().to_string().len(), 32);
    }
}
