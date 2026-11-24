use std::sync::Arc;
use std::time::Duration;

use kube::api::{Patch, PatchParams};
use kube::runtime::controller::Action;
use kube::{Api, ResourceExt};
use tracing::{info, warn};

use ferron_gateway_api::{FerronObservability, FerronStatus};

use crate::context::Ctx;
use crate::error::{Error, Result};

pub async fn reconcile(obj: Arc<FerronObservability>, ctx: Arc<Ctx>) -> Result<Action> {
    let ns = obj.namespace().unwrap_or_else(|| "default".into());
    let name = obj.name_any();
    info!(%ns, %name, "reconcile FerronObservability");

    if obj.spec.tracing.w3c_trace_context && obj.spec.tracing.otlp_endpoint.is_none() {
        info!(%name, "OTLP endpoint unset — Ferron still emits local trace ids");
    }

    let generation = obj.metadata.generation.unwrap_or(0);
    let already_ready = obj
        .status
        .as_ref()
        .is_some_and(|s| s.phase.as_deref() == Some("Ready") && s.observed_generation == Some(generation));
    if !already_ready {
        let api: Api<FerronObservability> = Api::namespaced(ctx.client.clone(), &ns);
        let status = FerronStatus::ready(generation, "obs-profile");
        api.patch_status(
            &name,
            &PatchParams::default(),
            &Patch::Merge(serde_json::json!({ "status": status })),
        )
        .await?;
    }

    Ok(Action::requeue(Duration::from_secs(300)))
}

pub fn error_policy(obj: Arc<FerronObservability>, err: &Error, _ctx: Arc<Ctx>) -> Action {
    warn!(name = %obj.name_any(), error = %err, "FerronObservability reconcile failed");
    Action::requeue(Duration::from_secs(20))
}
