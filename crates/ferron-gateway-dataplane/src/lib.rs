//! Модель dataplane и рендер Ferron 3.

mod render;
mod model;

pub use model::*;
pub use render::{RenderError, render_ferron_conf, config_hash};
