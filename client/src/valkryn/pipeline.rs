//! Isometric Rendering Pipeline / Pipeline de Renderizado Isométrico
//! ===================================================================
//! Viewport culling (80x60 default), ambient occlusion, and Bevy ECS sync plugin.
//! See Requirements: 1.3, 1.5, 1.7

use bevy::prelude::*;
use valkryn_shared::types::{Position2D, Position3D, TerrainType};

use super::coords::{IsometricTile, TileSize};
use super::parallax::ParallaxBackground;
use super::z_order::{calculate_render_priority, calculate_render_priority_3d, priority_to_bevy_z};

/// Default viewport width in tiles / Ancho por defecto del viewport en baldosas
pub const DEFAULT_VIEWPORT_WIDTH_TILES: usize = 80;
/// Default viewport height in tiles / Alto por defecto del viewport en baldosas
pub const DEFAULT_VIEWPORT_HEIGHT_TILES: usize = 60;
/// Pixels per vertical Z elevation unit / Píxeles por unidad de elevación Z
pub const ELEVATION_PIXELS_PER_UNIT: f32 = 16.0;

/// Camera viewport configuration for tile culling / Configuración de viewport para culling
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub camera_grid: Position2D,
    pub width_tiles: usize,
    pub height_tiles: usize,
    pub tile_size: TileSize,
    pub margin_tiles: i32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            camera_grid: Position2D::zero(),
            width_tiles: DEFAULT_VIEWPORT_WIDTH_TILES,
            height_tiles: DEFAULT_VIEWPORT_HEIGHT_TILES,
            tile_size: TileSize::Tile64x32,
            margin_tiles: 2,
        }
    }
}

/// Logical tile data used by the renderer / Datos lógicos de baldosa para el renderizador
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileData {
    pub position: Position2D,
    pub elevation: f32,
    pub terrain: TerrainType,
    pub occluders: u8,
}

/// Compute ambient occlusion brightness multiplier (`[0.55, 1.0]`) from nearby occluders.
/// Requirement 1.7: darken tiles based on proximity to occluding geometry.
pub fn ambient_occlusion_factor(occluder_count: u8) -> f32 {
    let clamped = occluder_count.min(4) as f32;
    (1.0 - clamped * 0.1125).clamp(0.55, 1.0)
}

/// Cull visible map tiles for the given viewport, project them, and sort back-to-front.
/// Supports 80x60+ viewports within map bounds `[0, map_width) x [0, map_height)`.
pub fn cull_visible_tiles(
    viewport: &Viewport,
    map_width: i32,
    map_height: i32,
) -> Vec<IsometricTile> {
    if map_width <= 0 || map_height <= 0 {
        return Vec::new();
    }

    let half_w = (viewport.width_tiles as i32) / 2 + viewport.margin_tiles;
    let half_h = (viewport.height_tiles as i32) / 2 + viewport.margin_tiles;

    let min_x = (viewport.camera_grid.x - half_w).max(0);
    let max_x = (viewport.camera_grid.x + half_w).min(map_width - 1);
    let min_y = (viewport.camera_grid.y - half_h).max(0);
    let max_y = (viewport.camera_grid.y + half_h).min(map_height - 1);

    if min_x > max_x || min_y > max_y {
        return Vec::new();
    }

    let capacity = ((max_x - min_x + 1) * (max_y - min_y + 1)) as usize;
    let mut visible = Vec::with_capacity(capacity);

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            visible.push(IsometricTile::at(Position2D::new(x, y), viewport.tile_size));
        }
    }

    visible.sort_by(|a, b| {
        let pa = calculate_render_priority(&Position2D::new(a.grid_x, a.grid_y), 0.0);
        let pb = calculate_render_priority(&Position2D::new(b.grid_x, b.grid_y), 0.0);
        pa.cmp(&pb).then_with(|| a.grid_x.cmp(&b.grid_x))
    });

    visible
}

/// Global isometric rendering configuration resource for Bevy.
#[derive(Debug, Clone, Resource)]
pub struct IsometricRenderConfig {
    pub tile_size: TileSize,
    pub viewport: Viewport,
    pub ambient_occlusion_enabled: bool,
    pub elevation_pixels_per_unit: f32,
}

impl Default for IsometricRenderConfig {
    fn default() -> Self {
        Self {
            tile_size: TileSize::Tile64x32,
            viewport: Viewport::default(),
            ambient_occlusion_enabled: true,
            elevation_pixels_per_unit: ELEVATION_PIXELS_PER_UNIT,
        }
    }
}

/// Bevy ECS component holding an entity's logical 3D isometric position.
#[derive(Debug, Clone, Copy, Component, Default)]
pub struct IsometricPosition {
    pub position: Position3D,
    pub layer_offset: f32,
}

/// Bevy system that projects `IsometricPosition` into `Transform` (X, Y, Z)
/// and updates `ParallaxBackground` offsets from the camera grid position.
pub fn sync_isometric_transforms(
    config: Res<IsometricRenderConfig>,
    mut parallax: ResMut<ParallaxBackground>,
    mut query: Query<(&IsometricPosition, &mut Transform)>,
) {
    let projector = IsometricTile::new(config.tile_size);
    let cam_screen = projector.grid_to_screen(config.viewport.camera_grid);
    parallax.update(cam_screen.x as f32, cam_screen.y as f32);

    for (iso_pos, mut transform) in &mut query {
        let screen = projector.grid_3d_to_screen(iso_pos.position, config.elevation_pixels_per_unit);
        let priority = calculate_render_priority_3d(&iso_pos.position);
        transform.translation.x = screen.x as f32;
        // Bevy 2D Y axis points upward, whereas screen Y grows downward.
        transform.translation.y = -(screen.y as f32);
        transform.translation.z = priority_to_bevy_z(priority, iso_pos.layer_offset);
    }
}

/// Bevy plugin registering isometric rendering resources and transform sync systems.
pub struct IsometricRenderPlugin;

impl Plugin for IsometricRenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<IsometricRenderConfig>()
            .init_resource::<ParallaxBackground>()
            .add_systems(Update, sync_isometric_transforms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_viewport_culling_80x60_bounds() {
        let viewport = Viewport {
            camera_grid: Position2D::new(500, 500),
            width_tiles: 80,
            height_tiles: 60,
            tile_size: TileSize::Tile64x32,
            margin_tiles: 0,
        };
        let tiles = cull_visible_tiles(&viewport, 1024, 1024);
        // Range [460..=540] x [470..=530] => 81 * 61 = 4941 tiles
        assert_eq!(tiles.len(), 81 * 61);
        for pair in tiles.windows(2) {
            let pa = calculate_render_priority(&Position2D::new(pair[0].grid_x, pair[0].grid_y), 0.0);
            let pb = calculate_render_priority(&Position2D::new(pair[1].grid_x, pair[1].grid_y), 0.0);
            assert!(pa <= pb);
        }
    }

    #[test]
    fn test_viewport_culling_clamps_at_map_edges() {
        let viewport = Viewport {
            camera_grid: Position2D::new(0, 0),
            width_tiles: 80,
            height_tiles: 60,
            tile_size: TileSize::Tile128x64,
            margin_tiles: 2,
        };
        let tiles = cull_visible_tiles(&viewport, 1024, 1024);
        assert!(tiles.iter().all(|t| t.grid_x >= 0 && t.grid_y >= 0));
        assert_eq!(tiles[0].tile_size, TileSize::Tile128x64);
    }

    #[test]
    fn test_ambient_occlusion_factor() {
        assert_eq!(ambient_occlusion_factor(0), 1.0);
        assert!(ambient_occlusion_factor(2) < 1.0);
        assert_eq!(ambient_occlusion_factor(4), 0.55);
        assert_eq!(ambient_occlusion_factor(10), 0.55);
    }

    #[test]
    fn test_bevy_ecs_transform_sync_headless() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(IsometricRenderPlugin);

        let entity = app
            .world
            .spawn((
                IsometricPosition {
                    position: Position3D::new(2, 1, 0.0),
                    layer_offset: 0.5,
                },
                Transform::default(),
            ))
            .id();

        app.update();

        let transform = app.world.get::<Transform>(entity).unwrap();
        // (2 - 1) * 32 = 32, (2 + 1) * 16 = 48 => screen (32, 48) => Bevy (32, -48)
        assert_eq!(transform.translation.x, 32.0);
        assert_eq!(transform.translation.y, -48.0);
        assert!((transform.translation.z - 0.501).abs() < 0.0001);
    }
}
