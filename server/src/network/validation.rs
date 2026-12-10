//! Movement Validation & Anti-Speed-Hack / Validación de Movimiento
//! ===================================================================
//! Validates incoming client movement requests against speed limits and terrain modifiers.
//! See Requirements: 2.6, 2.7

use valkryn_shared::network::{DisconnectReason, PlayerInput};
use valkryn_shared::types::{ClientId, Position2D, TerrainType};
use std::collections::HashMap;
use tracing::warn;

/// Configuration for server-side movement validation
#[derive(Debug, Clone)]
pub struct MovementValidationConfig {
    /// Base movement speed in tiles per second / Velocidad base en baldosas/seg
    pub max_speed_tiles_per_sec: f32,
    /// Latency/jitter tolerance multiplier / Multiplicador de tolerancia por latencia
    pub tolerance_multiplier: f32,
    /// Minimum per-step distance allowance (e.g. 1.5 tiles for single tile step)
    pub min_step_allowance: f32,
    /// Number of violations before forcing disconnect
    pub max_violations_before_disconnect: u32,
    /// Distance threshold for immediate speed-hack disconnect
    pub instant_disconnect_distance: f32,
    /// Minimum valid map coordinate
    pub map_min_coord: i32,
    /// Maximum valid map coordinate
    pub map_max_coord: i32,
}

impl Default for MovementValidationConfig {
    fn default() -> Self {
        Self {
            max_speed_tiles_per_sec: 8.0,
            tolerance_multiplier: 1.35,
            min_step_allowance: 1.5,
            max_violations_before_disconnect: 3,
            instant_disconnect_distance: 25.0,
            map_min_coord: 0,
            map_max_coord: 1024,
        }
    }
}

/// Outcome of validating a client movement packet
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MovementValidationResult {
    Accepted,
    Rejected { reason: String, violations: u32 },
    DisconnectRequired(DisconnectReason),
}

#[derive(Debug, Clone)]
struct ClientMovementState {
    last_position: Position2D,
    last_timestamp_ms: i64,
    violation_count: u32,
}

/// Server-side validator tracking client positions and detecting speed hacks.
#[derive(Debug)]
pub struct MovementValidator {
    config: MovementValidationConfig,
    states: HashMap<ClientId, ClientMovementState>,
}

impl Default for MovementValidator {
    fn default() -> Self {
        Self::new(MovementValidationConfig::default())
    }
}

impl MovementValidator {
    pub fn new(config: MovementValidationConfig) -> Self {
        Self {
            config,
            states: HashMap::new(),
        }
    }

    /// Initialize movement tracking for a newly spawned/logged-in client.
    pub fn register_client(
        &mut self,
        client_id: ClientId,
        initial_pos: Position2D,
        timestamp_ms: i64,
    ) {
        self.states.insert(
            client_id,
            ClientMovementState {
                last_position: initial_pos,
                last_timestamp_ms: timestamp_ms,
                violation_count: 0,
            },
        );
    }

    /// Remove tracking state when a client disconnects.
    pub fn remove_client(&mut self, client_id: ClientId) {
        self.states.remove(&client_id);
    }

    /// Validate a client's `PlayerInput` movement against bounds, timestamps, and speed limits.
    pub fn validate_movement(
        &mut self,
        client_id: ClientId,
        input: &PlayerInput,
        terrain: TerrainType,
    ) -> MovementValidationResult {
        let target = input.target_position;
        if target.x < self.config.map_min_coord
            || target.x > self.config.map_max_coord
            || target.y < self.config.map_min_coord
            || target.y > self.config.map_max_coord
        {
            warn!(
                "Client {} sent out-of-bounds movement ({}, {})",
                client_id, target.x, target.y
            );
            return MovementValidationResult::DisconnectRequired(DisconnectReason::InvalidPacket);
        }

        let Some(state) = self.states.get_mut(&client_id) else {
            self.register_client(client_id, target, input.timestamp);
            return MovementValidationResult::Accepted;
        };

        if input.timestamp < state.last_timestamp_ms {
            state.violation_count += 1;
            warn!(
                "Client {} sent non-monotonic movement timestamp ({} < {})",
                client_id, input.timestamp, state.last_timestamp_ms
            );
            if state.violation_count >= self.config.max_violations_before_disconnect {
                return MovementValidationResult::DisconnectRequired(
                    DisconnectReason::InvalidPacket,
                );
            }
            return MovementValidationResult::Rejected {
                reason: "Invalid movement timestamp".to_string(),
                violations: state.violation_count,
            };
        }

        let distance = state.last_position.distance_to(&target);
        let elapsed_secs = ((input.timestamp - state.last_timestamp_ms) as f32 / 1000.0).max(0.05);
        let max_allowed = self.config.max_speed_tiles_per_sec
            * terrain.speed_multiplier()
            * elapsed_secs
            * self.config.tolerance_multiplier
            + self.config.min_step_allowance;

        if distance > self.config.instant_disconnect_distance {
            warn!(
                "Speed hack detected for client {}: moved {:.2} tiles in {:.3}s (instant threshold {:.2})",
                client_id, distance, elapsed_secs, self.config.instant_disconnect_distance
            );
            return MovementValidationResult::DisconnectRequired(
                DisconnectReason::SpeedHackDetected,
            );
        }

        if distance > max_allowed {
            state.violation_count += 1;
            warn!(
                "Movement violation #{} for client {}: moved {:.2} tiles (max allowed {:.2})",
                state.violation_count, client_id, distance, max_allowed
            );
            if state.violation_count >= self.config.max_violations_before_disconnect {
                return MovementValidationResult::DisconnectRequired(
                    DisconnectReason::SpeedHackDetected,
                );
            }
            return MovementValidationResult::Rejected {
                reason: format!(
                    "Speed limit exceeded: {:.2} > {:.2}",
                    distance, max_allowed
                ),
                violations: state.violation_count,
            };
        }

        state.last_position = target;
        state.last_timestamp_ms = input.timestamp;
        state.violation_count = 0;
        MovementValidationResult::Accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_movement_accepted() {
        let mut validator = MovementValidator::default();
        let client_id = ClientId::new();
        validator.register_client(client_id, Position2D::new(10, 10), 1000);

        let input = PlayerInput {
            input_id: 1,
            target_position: Position2D::new(12, 10),
            timestamp: 1500,
        };
        assert_eq!(
            validator.validate_movement(client_id, &input, TerrainType::Grass),
            MovementValidationResult::Accepted
        );
    }

    #[test]
    fn test_speed_hack_triggers_disconnect() {
        let mut validator = MovementValidator::default();
        let client_id = ClientId::new();
        validator.register_client(client_id, Position2D::new(10, 10), 1000);

        let teleport = PlayerInput {
            input_id: 1,
            target_position: Position2D::new(200, 200),
            timestamp: 1100,
        };
        assert_eq!(
            validator.validate_movement(client_id, &teleport, TerrainType::Grass),
            MovementValidationResult::DisconnectRequired(DisconnectReason::SpeedHackDetected)
        );
    }

    #[test]
    fn test_repeated_moderate_violations_trigger_disconnect() {
        let mut validator = MovementValidator::default();
        let client_id = ClientId::new();
        validator.register_client(client_id, Position2D::new(10, 10), 1000);

        for i in 1..=2 {
            let input = PlayerInput {
                input_id: i,
                target_position: Position2D::new(20, 10),
                timestamp: 1000 + (i as i64) * 50,
            };
            assert!(matches!(
                validator.validate_movement(client_id, &input, TerrainType::Water),
                MovementValidationResult::Rejected { .. }
            ));
        }

        let third = PlayerInput {
            input_id: 3,
            target_position: Position2D::new(20, 10),
            timestamp: 1150,
        };
        assert_eq!(
            validator.validate_movement(client_id, &third, TerrainType::Water),
            MovementValidationResult::DisconnectRequired(DisconnectReason::SpeedHackDetected)
        );
    }
}
