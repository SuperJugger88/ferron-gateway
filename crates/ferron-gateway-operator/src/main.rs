use anyhow::Context;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .json()
        .init();

    info!(
        version = env!("CARGO_PKG_VERSION"),
        "Ferron Gateway operator starting (Ferron 3 dataplane)"
    );

    let client = kube::Client::try_default()
        .await
        .context("create kubernetes client")?;

    ferron_gateway_controllers::run(client)
        .await
        .map_err(|e| anyhow::anyhow!(e))?;
    Ok(())
}
