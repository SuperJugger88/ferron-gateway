use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use kube::Client;
use uuid::Uuid;

#[derive(Clone)]
pub struct Ctx {
    pub client: Client,
    /// Trace id for this operator process — linked into Ferron control_plane span_links.
    pub reconcile_trace_id: Arc<String>,
}

impl Ctx {
    pub fn new(client: Client) -> Arc<Self> {
        // 32 hex chars for OTEL trace_id — stable for process lifetime
        let id = Uuid::new_v4().simple().to_string() + &Uuid::new_v4().simple().to_string();
        let reconcile_trace_id = Arc::new(id[..32].to_string());
        Arc::new(Self { client, reconcile_trace_id })
    }

    /// Stable span id derived from resource identity (must not change every reconcile).
    pub fn span_id_for(resource_key: &str) -> String {
        let mut h = DefaultHasher::new();
        resource_key.hash(&mut h);
        format!("{:016x}", h.finish())
    }
}
