//! Isometric Coordinate System / Sistema de Coordenadas Isométricas
//! ==================================================================
//! Implements 2:1 isometric projection supporting 64x32, 128x64, and 256x128 tiles.
//! See Requirements: 1.1, 1.4, 1.5

use valkryn_shared::types::{Position2D, Position3D, ScreenPosition};
use serde::{Deserialize, Serialize};

/// Supported isometric tile sizes (all maintaining a 2:1 width:height ratio).
/// Tamaños de baldosa isométrica soportados (todos mantienen proporción 2:1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TileSize {
    #[default]
    Tile64x32,
    Tile128x64,
    Tile256x128,
}

impl TileSize {
    /// Tile width in pixels / Ancho de la baldosa en píxeles
    pub const fn width(&self) -> i32 {
        match self {
            TileSize::Tile64x32 => 64,
            TileSize::Tile128x64 => 128,
            TileSize::Tile256x128 => 256,
        }
    }

    /// Tile height in pixels / Alto de la baldosa en píxeles
    pub const fn height(&self) -> i32 {
        match self {
            TileSize::Tile64x32 => 32,
            TileSize::Tile128x64 => 64,
            TileSize::Tile256x128 => 128,
        }
    }

    /// Half tile width in pixels / Mitad del ancho en píxeles
    pub const fn half_width(&self) -> i32 {
        self.width() / 2
    }

    /// Half tile height in pixels / Mitad del alto en píxeles
    pub const fn half_height(&self) -> i32 {
        self.height() / 2
    }

    /// Aspect ratio (width / height), always 2.0 for 2:1 isometric projection
    pub fn aspect_ratio(&self) -> f32 {
        self.width() as f32 / self.height() as f32
    }
}

/// Isometric tile with logical grid coordinates and projected screen coordinates.
/// Baldosa isométrica con coordenadas lógicas de cuadrícula y coordenadas de pantalla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsometricTile {
    pub grid_x: i32,
    pub grid_y: i32,
    pub screen_x: i32,
    pub screen_y: i32,
    pub tile_size: TileSize,
}

impl IsometricTile {
    /// Create a projector/tile anchored at `(0, 0)` for the given `TileSize`.
    pub fn new(tile_size: TileSize) -> Self {
        Self {
            grid_x: 0,
            grid_y: 0,
            screen_x: 0,
            screen_y: 0,
            tile_size,
        }
    }

    /// Create an `IsometricTile` positioned at `grid` using `tile_size`.
    pub fn at(grid: Position2D, tile_size: TileSize) -> Self {
        let base = Self::new(tile_size);
        let screen = base.grid_to_screen(grid);
        Self {
            grid_x: grid.x,
            grid_y: grid.y,
            screen_x: screen.x,
            screen_y: screen.y,
            tile_size,
        }
    }

    /// Convert grid position to 2:1 isometric screen position.
    /// Formula:
    /// - `screen_x = (grid_x - grid_y) * (tile_width / 2)`
    /// - `screen_y = (grid_x + grid_y) * (tile_height / 2)`
    pub fn grid_to_screen(&self, grid: Position2D) -> ScreenPosition {
        let half_w = self.tile_size.half_width();
        let half_h = self.tile_size.half_height();
        ScreenPosition::new((grid.x - grid.y) * half_w, (grid.x + grid.y) * half_h)
    }

    /// Convert 3D grid position (with Z elevation) to screen position.
    pub fn grid_3d_to_screen(
        &self,
        pos: Position3D,
        elevation_pixels_per_unit: f32,
    ) -> ScreenPosition {
        let base = self.grid_to_screen(pos.to_2d());
        let z_offset = (pos.z * elevation_pixels_per_unit).round() as i32;
        ScreenPosition::new(base.x, base.y - z_offset)
    }

    /// Convert 2:1 isometric screen position back to logical grid coordinates.
    pub fn screen_to_grid(&self, screen: ScreenPosition) -> Position2D {
        let half_w = self.tile_size.half_width() as f32;
        let half_h = self.tile_size.half_height() as f32;

        let gx = ((screen.y as f32 / half_h) + (screen.x as f32 / half_w)) * 0.5;
        let gy = ((screen.y as f32 / half_h) - (screen.x as f32 / half_w)) * 0.5;

        Position2D::new(gx.round() as i32, gy.round() as i32)
    }
}

/// Convenience helper: convert grid coordinates to screen coordinates.
pub fn grid_to_screen(grid: Position2D, tile_size: TileSize) -> ScreenPosition {
    IsometricTile::new(tile_size).grid_to_screen(grid)
}

/// Convenience helper: convert screen coordinates to grid coordinates.
pub fn screen_to_grid(screen: ScreenPosition, tile_size: TileSize) -> Position2D {
    IsometricTile::new(tile_size).screen_to_grid(screen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_tile_sizes_have_2_to_1_ratio() {
        for size in [
            TileSize::Tile64x32,
            TileSize::Tile128x64,
            TileSize::Tile256x128,
        ] {
            assert_eq!(size.aspect_ratio(), 2.0);
            assert_eq!(size.width(), size.height() * 2);
            assert_eq!(size.half_width() * 2, size.width());
            assert_eq!(size.half_height() * 2, size.height());
        }
    }

    #[test]
    fn test_known_projections() {
        let tile = IsometricTile::new(TileSize::Tile64x32);
        assert_eq!(
            tile.grid_to_screen(Position2D::new(0, 0)),
            ScreenPosition::new(0, 0)
        );
        assert_eq!(
            tile.grid_to_screen(Position2D::new(1, 0)),
            ScreenPosition::new(32, 16)
        );
        assert_eq!(
            tile.grid_to_screen(Position2D::new(0, 1)),
            ScreenPosition::new(-32, 16)
        );
        assert_eq!(
            tile.grid_to_screen(Position2D::new(3, 2)),
            ScreenPosition::new(32, 80)
        );
    }

    #[test]
    fn test_3d_elevation_projection() {
        let tile = IsometricTile::new(TileSize::Tile64x32);
        let flat = tile.grid_3d_to_screen(Position3D::new(4, 4, 0.0), 16.0);
        let elevated = tile.grid_3d_to_screen(Position3D::new(4, 4, 2.0), 16.0);
        assert_eq!(flat.x, elevated.x);
        assert_eq!(flat.y - 32, elevated.y);
    }

    fn tile_size_strategy() -> impl Strategy<Value = TileSize> {
        prop_oneof![
            Just(TileSize::Tile64x32),
            Just(TileSize::Tile128x64),
            Just(TileSize::Tile256x128),
        ]
    }

    // Property 1: Isometric Coordinate Conversion
    // Validates: Requirements 1.1, 1.4
    proptest! {
        #[test]
        fn proptest_isometric_roundtrip(
            grid_x in 0i32..1024,
            grid_y in 0i32..1024,
            tile_size in tile_size_strategy(),
        ) {
            let tile = IsometricTile::new(tile_size);
            let origin = Position2D::new(grid_x, grid_y);
            let screen = tile.grid_to_screen(origin);
            let roundtrip = tile.screen_to_grid(screen);
            prop_assert_eq!(roundtrip, origin);
        }

        #[test]
        fn proptest_isometric_roundtrip_signed(
            grid_x in -512i32..512,
            grid_y in -512i32..512,
            tile_size in tile_size_strategy(),
        ) {
            let origin = Position2D::new(grid_x, grid_y);
            let screen = grid_to_screen(origin, tile_size);
            let roundtrip = screen_to_grid(screen, tile_size);
            prop_assert_eq!(roundtrip, origin);
        }
    }
}
