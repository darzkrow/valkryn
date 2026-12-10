//! Client Combat Visualization / Visualización de Combate del Cliente
//! ====================================================================
//! Floating damage numbers with 1.5-second display duration and critical hit indicators.
//! See Requirement: 4.9

use bevy::prelude::*;
use valkryn_shared::types::Position3D;

/// Floating damage number lifetime in seconds (Requirement 4.9)
pub const DAMAGE_NUMBER_DURATION_SECS: f32 = 1.5;

/// Bevy ECS component representing a floating damage number above a target.
#[derive(Debug, Clone, Component)]
pub struct FloatingDamageNumber {
    pub amount: u32,
    pub is_critical: bool,
    pub remaining_secs: f32,
    pub world_pos: Position3D,
    pub rise_speed: f32,
}

impl FloatingDamageNumber {
    pub fn new(amount: u32, is_critical: bool, world_pos: Position3D) -> Self {
        Self {
            amount,
            is_critical,
            remaining_secs: DAMAGE_NUMBER_DURATION_SECS,
            world_pos,
            rise_speed: 24.0,
        }
    }

    /// Formatted display text with critical hit indicator (`CRIT!`).
    pub fn display_text(&self) -> String {
        if self.is_critical {
            format!("{}! CRIT", self.amount)
        } else {
            self.amount.to_string()
        }
    }
}

/// Spawn a floating damage number entity in the Bevy world.
pub fn spawn_damage_number(
    commands: &mut Commands,
    amount: u32,
    is_critical: bool,
    world_pos: Position3D,
) -> Entity {
    commands
        .spawn((
            FloatingDamageNumber::new(amount, is_critical, world_pos),
            Transform::default(),
        ))
        .id()
}

/// Tick floating damage numbers, rising them smoothly and despawning after 1.5 seconds.
pub fn update_floating_damage_numbers(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut FloatingDamageNumber, &mut Transform)>,
) {
    let dt = time.delta_seconds();
    for (entity, mut dmg, mut transform) in &mut query {
        dmg.remaining_secs -= dt;
        transform.translation.y += dmg.rise_speed * dt;
        if dmg.remaining_secs <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Bevy plugin registering floating damage number updates.
pub struct DamageVisualizationPlugin;

impl Plugin for DamageVisualizationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_floating_damage_numbers);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_floating_damage_number_crit_text_and_lifetime() {
        let normal = FloatingDamageNumber::new(42, false, Position3D::zero());
        assert_eq!(normal.display_text(), "42");
        assert_eq!(normal.remaining_secs, 1.5);

        let crit = FloatingDamageNumber::new(99, true, Position3D::zero());
        assert_eq!(crit.display_text(), "99! CRIT");
    }

    #[test]
    fn test_floating_damage_number_despawns_after_1_5_seconds() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DamageVisualizationPlugin)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(200),
            ));

        let entity = app
            .world
            .spawn((
                FloatingDamageNumber::new(50, true, Position3D::new(3, 4, 0.0)),
                Transform::default(),
            ))
            .id();

        // Frame 0 initializes time (dt = 0); next 5 updates advance 1.0s total (< 1.5s)
        app.update();
        for _ in 0..5 {
            app.update();
        }
        assert!(app.world.get_entity(entity).is_some());
        assert!(app.world.get::<Transform>(entity).unwrap().translation.y > 0.0);

        // 3 more updates advance +0.6s (1.6s total > 1.5s) -> despawned
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world.get_entity(entity).is_none());
    }
}
