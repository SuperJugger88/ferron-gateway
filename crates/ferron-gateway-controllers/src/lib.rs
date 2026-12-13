//! Reconcilers на kube-rs.

pub mod context;
pub mod error;
pub mod gateway_config;
pub mod ingress;
pub mod migration;
pub mod observability;
pub mod policy;
pub mod route;

pub use context::Ctx;
pub use error::Error;

use futures::StreamExt;
use kube::Api;
use kube::runtime::controller::Controller;
use kube::runtime::watcher::Config;
use tracing::info;

use ferron_gateway_api::{FerronGatewayConfig, FerronMigration, FerronObservability, FerronPolicy};

/// Запуск всех контроллеров (блокирует до shutdown).
pub async fn run(client: kube::Client) -> Result<(), Error> {
    let ctx = Ctx::new(client.clone());

    let gateway_configs = Api::<FerronGatewayConfig>::all(client.clone());
    let policies = Api::<FerronPolicy>::all(client.clone());
    let obs = Api::<FerronObservability>::all(client.clone());
    let migrations = Api::<FerronMigration>::all(client.clone());
    let ingresses = Api::<k8s_openapi::api::networking::v1::Ingress>::all(client.clone());

    info!("ferron-gateway controllers starting");

    let cfg_ctrl = Controller::new(gateway_configs, Config::default())
        .run(
            gateway_config::reconcile,
            gateway_config::error_policy,
            ctx.clone(),
        )
        .for_each(|_| futures::future::ready(()));

    let pol_ctrl = Controller::new(policies, Config::default())
        .run(policy::reconcile, policy::error_policy, ctx.clone())
        .for_each(|_| futures::future::ready(()));

    let obs_ctrl = Controller::new(obs, Config::default())
        .run(
            observability::reconcile,
            observability::error_policy,
            ctx.clone(),
        )
        .for_each(|_| futures::future::ready(()));

    let mig_ctrl = Controller::new(migrations, Config::default())
        .run(migration::reconcile, migration::error_policy, ctx.clone())
        .for_each(|_| futures::future::ready(()));

    let ing_ctrl = Controller::new(ingresses, Config::default())
        .run(ingress::reconcile, ingress::error_policy, ctx.clone())
        .for_each(|_| futures::future::ready(()));

    // HTTPRoute опционален: CRD Gateway API может отсутствовать.
    let route_ctrl = route::run(ctx.clone());

    tokio::select! {
        _ = cfg_ctrl => {},
        _ = pol_ctrl => {},
        _ = obs_ctrl => {},
        _ = mig_ctrl => {},
        _ = ing_ctrl => {},
        _ = route_ctrl => {},
    }
    Ok(())
}
