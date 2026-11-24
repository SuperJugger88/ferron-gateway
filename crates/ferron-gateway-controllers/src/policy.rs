use std::sync::Arc;
use std::time::Duration;

use kube::api::{Patch, PatchParams};
use kube::runtime::controller::Action;
use kube::{Api, ResourceExt};
use tracing::{info, warn};

use ferron_gateway_api::{FerronPolicy, FerronStatus};

use crate::context::Ctx;
use crate::error::{Error, Result};

pub async fn reconcile(obj: Arc<FerronPolicy>, ctx: Arc<Ctx>) -> Result<Action> {
    let ns = obj.namespace().unwrap_or_else(|| "default".into());
    let name = obj.name_any();
    info!(%ns, %name, target = %obj.spec.target_ref.kind, "reconcile FerronPolicy");

    // Policies are compiled into Ferron host/location blocks by the route/ingress reconcilers.
    // Here we validate attachment references and mark Ready.
    if obj.spec.target_ref.name.is_empty() {
        return Err(Error::Message("targetRef.name is required".into()));
    }

    let generation = obj.metadata.generation.unwrap_or(0);
    let already_ready = obj
        .status
        .as_ref()
        .is_some_and(|s| s.phase.as_deref() == Some("Ready") && s.observed_generation == Some(generation));
    if !already_ready {
        let api: Api<FerronPolicy> = Api::namespaced(ctx.client.clone(), &ns);
        let status = FerronStatus::ready(generation, "policy-attached");
        api.patch_status(
            &name,
            &PatchParams::default(),
            &Patch::Merge(serde_json::json!({ "status": status })),
        )
        .await?;
    }

    Ok(Action::requeue(Duration::from_secs(300)))
}

pub fn error_policy(obj: Arc<FerronPolicy>, err: &Error, _ctx: Arc<Ctx>) -> Action {
    warn!(name = %obj.name_any(), error = %err, "FerronPolicy reconcile failed");
    Action::requeue(Duration::from_secs(20))
}
