//! Z-Ordering System / Sistema de Ordenamiento Z
//! =============================================
//! Depth sorting for isometric entities and tiles based on Y position and height.
//! See Requirements: 1.2, 1.4

use valkryn_shared::types::{EntityId, Position2D, Position3D};

/// Calculate render priority based on isometric Y position and elevation height.
/// Entities with lower priority are rendered before entities with higher priority.
pub fn calculate_render_priority(position: &Position2D, height: f32) -> i32 {
    let base = position.y;
    let height_offset = (height * 10.0) as i32;
    base.saturating_add(height_offset)
}

/// Calculate render priority directly from a `Position3D`.
pub fn calculate_render_priority_3d(position: &Position3D) -> i32 {
    calculate_render_priority(&position.to_2d(), position.z)
}

/// Map discrete render priority into Bevy's orthographic Z-buffer coordinate.
/// Higher render priority produces a strictly larger Z value (drawn in front).
pub fn priority_to_bevy_z(priority: i32, layer_offset: f32) -> f32 {
    (priority as f32) * 0.001 + layer_offset
}

/// Lightweight sortable render entry for depth-ordering entities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderableEntity {
    pub id: EntityId,
    pub position: Position2D,
    pub height: f32,
}

impl RenderableEntity {
    pub fn new(id: EntityId, position: Position2D, height: f32) -> Self {
        Self {
            id,
            position,
            height,
        }
    }

    pub fn priority(&self) -> i32 {
        calculate_render_priority(&self.position, self.height)
    }
}

/// Sort entities back-to-front by render priority so foreground entities draw on top.
pub fn sort_for_rendering(entities: &mut [RenderableEntity]) {
    entities.sort_by(|a, b| {
        let priority_a = a.priority();
        let priority_b = b.priority();
        priority_a
            .cmp(&priority_b)
            .then_with(|| a.position.x.cmp(&b.position.x))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_higher_y_renders_in_front() {
        let back = Position2D::new(5, 3);
        let front = Position2D::new(5, 8);
        assert!(calculate_render_priority(&back, 0.0) < calculate_render_priority(&front, 0.0));
        assert!(
            priority_to_bevy_z(calculate_render_priority(&back, 0.0), 0.0)
                < priority_to_bevy_z(calculate_render_priority(&front, 0.0), 0.0)
        );
    }

    #[test]
    fn test_elevation_increases_priority() {
        let pos = Position2D::new(10, 10);
        let ground = calculate_render_priority(&pos, 0.0);
        let elevated = calculate_render_priority(&pos, 2.5);
        assert!(ground < elevated);
    }

    // Property 2: Z-Ordering Correctness
    // Validates: Requirements 1.2, 1.4
    proptest! {
        #[test]
        fn proptest_z_ordering_correctness(
            items in proptest::collection::vec(
                (-512i32..512, -512i32..512, 0.0f32..50.0f32),
                1..64
            )
        ) {
            let mut entities: Vec<RenderableEntity> = items
                .into_iter()
                .map(|(x, y, z)| RenderableEntity::new(EntityId::new(), Position2D::new(x, y), z))
                .collect();

            sort_for_rendering(&mut entities);

            for pair in entities.windows(2) {
                let p_first = calculate_render_priority(&pair[0].position, pair[0].height);
                let p_second = calculate_render_priority(&pair[1].position, pair[1].height);
                prop_assert!(p_first <= p_second);
                prop_assert!(
                    priority_to_bevy_z(p_first, 0.0) <= priority_to_bevy_z(p_second, 0.0)
                );
            }
        }
    }
}
