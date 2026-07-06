//! Simplified minimap scene: flat-color tiles, rivers as plain blue lines,
//! and the main camera's viewport rectangle — all on a minimap-only render
//! layer, so an offscreen minimap camera can show the map without rendering
//! the real terrain/decor meshes.

mod material;
mod setup;

pub use material::*;
pub use setup::*;

/// Render layer holding the minimap-only scene. The minimap camera renders
/// exclusively this layer; the main camera (default layer 0) never sees it.
pub const MINIMAP_LAYER: usize = 1;
