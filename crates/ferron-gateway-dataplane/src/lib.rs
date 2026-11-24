//! Ferron 3 dataplane model and config rendering.
//!
mod render;
mod model;

pub use model::*;
pub use render::{RenderError, render_ferron_conf, config_hash};
