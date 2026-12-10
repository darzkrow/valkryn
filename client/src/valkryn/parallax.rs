//! Parallax Scrolling / Desplazamiento Parallax
//! ==============================================
//! Multi-layer background parallax scrolling at configurable scroll speeds.
//! See Requirement: 1.6

use bevy::prelude::Resource;

/// Single parallax background layer / Capa de fondo parallax individual
#[derive(Debug, Clone, PartialEq)]
pub struct ParallaxLayer {
    pub name: String,
    pub scroll_speed_x: f32,
    pub scroll_speed_y: f32,
    pub z_layer: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

impl ParallaxLayer {
    pub fn new(
        name: impl Into<String>,
        scroll_speed_x: f32,
        scroll_speed_y: f32,
        z_layer: f32,
    ) -> Self {
        Self {
            name: name.into(),
            scroll_speed_x,
            scroll_speed_y,
            z_layer,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }

    /// Update layer offset from camera coordinates / Actualizar desplazamiento según cámara
    pub fn update_offset(&mut self, camera_x: f32, camera_y: f32) {
        self.offset_x = -camera_x * self.scroll_speed_x;
        self.offset_y = -camera_y * self.scroll_speed_y;
    }
}

/// Ordered collection of parallax background layers / Colección ordenada de capas parallax
#[derive(Debug, Clone, Resource, Default)]
pub struct ParallaxBackground {
    layers: Vec<ParallaxLayer>,
}

impl ParallaxBackground {
    pub fn new() -> Self {
        Self { layers: Vec::new() }
    }

    /// Add a layer and maintain back-to-front Z ordering.
    pub fn add_layer(
        &mut self,
        name: impl Into<String>,
        scroll_speed_x: f32,
        scroll_speed_y: f32,
        z_layer: f32,
    ) {
        self.layers.push(ParallaxLayer::new(
            name,
            scroll_speed_x,
            scroll_speed_y,
            z_layer,
        ));
        self.layers
            .sort_by(|a, b| a.z_layer.total_cmp(&b.z_layer));
    }

    /// Update all layers based on the current camera position.
    pub fn update(&mut self, camera_x: f32, camera_y: f32) {
        for layer in &mut self.layers {
            layer.update_offset(camera_x, camera_y);
        }
    }

    /// Return `(name, offset_x, offset_y, z_layer)` tuples ordered back-to-front.
    pub fn layer_offsets(&self) -> Vec<(&str, f32, f32, f32)> {
        self.layers
            .iter()
            .map(|l| (l.name.as_str(), l.offset_x, l.offset_y, l.z_layer))
            .collect()
    }

    /// Read-only slice of configured layers.
    pub fn layers(&self) -> &[ParallaxLayer] {
        &self.layers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parallax_layers_scroll_proportionally() {
        let mut bg = ParallaxBackground::new();
        bg.add_layer("clouds", 0.2, 0.1, -90.0);
        bg.add_layer("sky", 0.05, 0.02, -100.0);
        bg.add_layer("mountains", 0.5, 0.25, -80.0);

        bg.update(200.0, 100.0);

        let offsets = bg.layer_offsets();
        assert_eq!(offsets.len(), 3);
        // Ordered back-to-front by z_layer
        assert_eq!(offsets[0].0, "sky");
        assert_eq!(offsets[1].0, "clouds");
        assert_eq!(offsets[2].0, "mountains");

        // Offsets are proportional to scroll speeds
        assert!((offsets[0].1 - (-10.0)).abs() < 0.001);
        assert!((offsets[1].1 - (-40.0)).abs() < 0.001);
        assert!((offsets[2].1 - (-100.0)).abs() < 0.001);
        assert!((offsets[2].2 - (-25.0)).abs() < 0.001);
    }
}
