//! Модель dataplane и рендер Ferron 3.

mod model;
mod render;

pub use model::*;
pub use render::{RenderError, config_hash, render_ferron_conf};
