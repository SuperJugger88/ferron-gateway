use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("kube error: {0}")]
    Kube(#[from] kube::Error),
    #[error("render error: {0}")]
    Render(#[from] ferron_gateway_dataplane::RenderError),
    #[error("migrate error: {0}")]
    Migrate(#[from] ferron_gateway_migrate::MigrateError),
    #[error("{0}")]
    Message(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
