//! Isometric Rendering Engine / Motor de Renderizado Isométrico
//! ==============================================================
//! 2:1 isometric coordinate projection, Z-ordering, viewport culling, and parallax layers.

pub mod coords;
pub mod parallax;
pub mod pipeline;
pub mod z_order;

pub use coords::{grid_to_screen, screen_to_grid, IsometricTile, TileSize};
pub use parallax::{ParallaxBackground, ParallaxLayer};
pub use pipeline::{
    ambient_occlusion_factor, cull_visible_tiles, IsometricPosition, IsometricRenderConfig,
    IsometricRenderPlugin, TileData, Viewport, DEFAULT_VIEWPORT_HEIGHT_TILES,
    DEFAULT_VIEWPORT_WIDTH_TILES,
};
pub use z_order::{
    calculate_render_priority, calculate_render_priority_3d, priority_to_bevy_z,
    sort_for_rendering, RenderableEntity,
};
