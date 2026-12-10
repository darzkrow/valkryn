//! Client-Side Prediction & Entity Interpolation / Predicción e Interpolación
//! ============================================================================
//! Smooth local movement prediction with server reconciliation and remote entity
//! interpolation for high-latency resilience (>200ms).
//! See Requirements: 2.3, 2.5

use valkryn_shared::network::PlayerInput;
use valkryn_shared::types::{EntityId, Position3D};
use valkryn_shared::utils::lerp;
use std::collections::{HashMap, VecDeque};

/// Local player movement predictor with unacknowledged input replay and smooth reconciliation.
#[derive(Debug, Clone)]
pub struct MovementPredictor {
    authoritative_position: Position3D,
    predicted_position: Position3D,
    smooth_position: (f32, f32, f32),
    pending_inputs: VecDeque<PlayerInput>,
    smooth_blend_factor: f32,
    snap_threshold: f32,
}

impl MovementPredictor {
    pub fn new(initial_pos: Position3D) -> Self {
        Self {
            authoritative_position: initial_pos,
            predicted_position: initial_pos,
            smooth_position: (initial_pos.x as f32, initial_pos.y as f32, initial_pos.z),
            pending_inputs: VecDeque::new(),
            smooth_blend_factor: 0.5,
            snap_threshold: 4.0,
        }
    }

    /// Apply local movement input immediately and record it until acknowledged by the server.
    pub fn apply_input(&mut self, input: PlayerInput) -> Position3D {
        let next = Position3D::new(
            input.target_position.x,
            input.target_position.y,
            self.predicted_position.z,
        );
        self.pending_inputs.push_back(input);
        self.predicted_position = next;
        self.smooth_position = (next.x as f32, next.y as f32, next.z);
        next
    }

    /// Current predicted discrete grid position.
    pub fn predicted_position(&self) -> Position3D {
        self.predicted_position
    }

    /// Current smoothly reconciled continuous position.
    pub fn smooth_position(&self) -> (f32, f32, f32) {
        self.smooth_position
    }

    /// Number of unacknowledged local movement inputs.
    pub fn pending_count(&self) -> usize {
        self.pending_inputs.len()
    }

    /// Reconcile local prediction against authoritative server position and last processed input ID.
    pub fn apply_server_correction(
        &mut self,
        authoritative_pos: Position3D,
        last_processed_input_id: u32,
    ) {
        self.authoritative_position = authoritative_pos;

        while let Some(front) = self.pending_inputs.front() {
            if front.input_id <= last_processed_input_id {
                self.pending_inputs.pop_front();
            } else {
                break;
            }
        }

        // Replay remaining unacknowledged inputs on top of the authoritative position
        let target = if let Some(last) = self.pending_inputs.back() {
            Position3D::new(
                last.target_position.x,
                last.target_position.y,
                authoritative_pos.z,
            )
        } else {
            authoritative_pos
        };

        let dx = target.x as f32 - self.smooth_position.0;
        let dy = target.y as f32 - self.smooth_position.1;
        let dz = target.z - self.smooth_position.2;
        let discrepancy = (dx * dx + dy * dy + dz * dz).sqrt();

        if discrepancy > self.snap_threshold {
            self.smooth_position = (target.x as f32, target.y as f32, target.z);
        } else {
            self.smooth_position = (
                lerp(self.smooth_position.0, target.x as f32, self.smooth_blend_factor),
                lerp(self.smooth_position.1, target.y as f32, self.smooth_blend_factor),
                lerp(self.smooth_position.2, target.z, self.smooth_blend_factor),
            );
        }

        self.predicted_position = Position3D::new(
            self.smooth_position.0.round() as i32,
            self.smooth_position.1.round() as i32,
            self.smooth_position.2,
        );
    }
}

/// Snapshot-based interpolator for remote entities under variable/high network latency.
#[derive(Debug, Clone)]
pub struct EntityInterpolator {
    snapshots: HashMap<EntityId, VecDeque<(i64, Position3D)>>,
    interpolation_delay_ms: i64,
    max_history: usize,
}

impl Default for EntityInterpolator {
    fn default() -> Self {
        Self::new(100)
    }
}

impl EntityInterpolator {
    pub fn new(interpolation_delay_ms: i64) -> Self {
        Self {
            snapshots: HashMap::new(),
            interpolation_delay_ms: interpolation_delay_ms.max(0),
            max_history: 32,
        }
    }

    /// Push a timestamped authoritative snapshot for `entity_id`.
    pub fn push_snapshot(&mut self, entity_id: EntityId, timestamp_ms: i64, position: Position3D) {
        let queue = self.snapshots.entry(entity_id).or_default();
        if let Some((last_ts, _)) = queue.back() {
            if timestamp_ms < *last_ts {
                return;
            }
        }
        queue.push_back((timestamp_ms, position));
        while queue.len() > self.max_history {
            queue.pop_front();
        }
    }

    /// Remove all snapshot history for `entity_id`.
    pub fn remove_entity(&mut self, entity_id: EntityId) {
        self.snapshots.remove(&entity_id);
    }

    /// Interpolate continuous `(x, y, z)` coordinates at `render_time_ms`.
    pub fn get_interpolated_f32(
        &self,
        entity_id: EntityId,
        render_time_ms: i64,
    ) -> Option<(f32, f32, f32)> {
        let queue = self.snapshots.get(&entity_id)?;
        if queue.is_empty() {
            return None;
        }

        let target_time = render_time_ms - self.interpolation_delay_ms;

        if target_time <= queue.front().unwrap().0 {
            let p = queue.front().unwrap().1;
            return Some((p.x as f32, p.y as f32, p.z));
        }
        if target_time >= queue.back().unwrap().0 {
            let p = queue.back().unwrap().1;
            return Some((p.x as f32, p.y as f32, p.z));
        }

        for i in 0..queue.len() - 1 {
            let (t0, p0) = queue[i];
            let (t1, p1) = queue[i + 1];
            if target_time >= t0 && target_time <= t1 {
                let span = (t1 - t0) as f32;
                let alpha = if span <= 0.0 {
                    1.0
                } else {
                    ((target_time - t0) as f32 / span).clamp(0.0, 1.0)
                };
                return Some((
                    lerp(p0.x as f32, p1.x as f32, alpha),
                    lerp(p0.y as f32, p1.y as f32, alpha),
                    lerp(p0.z, p1.z, alpha),
                ));
            }
        }

        let p = queue.back().unwrap().1;
        Some((p.x as f32, p.y as f32, p.z))
    }

    /// Interpolate rounded `Position3D` for `entity_id` at `render_time_ms`.
    pub fn get_interpolated(
        &self,
        entity_id: EntityId,
        render_time_ms: i64,
    ) -> Option<Position3D> {
        self.get_interpolated_f32(entity_id, render_time_ms)
            .map(|(x, y, z)| Position3D::new(x.round() as i32, y.round() as i32, z))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use valkryn_shared::types::Position2D;

    #[test]
    fn test_client_side_prediction_and_reconciliation() {
        let mut predictor = MovementPredictor::new(Position3D::new(0, 0, 0.0));
        predictor.apply_input(PlayerInput {
            input_id: 1,
            target_position: Position2D::new(1, 0),
            timestamp: 100,
        });
        predictor.apply_input(PlayerInput {
            input_id: 2,
            target_position: Position2D::new(2, 0),
            timestamp: 150,
        });

        assert_eq!(predictor.predicted_position(), Position3D::new(2, 0, 0.0));
        assert_eq!(predictor.pending_count(), 2);

        // Server acknowledges input 1; input 2 remains pending so prediction stays at (2, 0)
        predictor.apply_server_correction(Position3D::new(1, 0, 0.0), 1);
        assert_eq!(predictor.pending_count(), 1);
        assert_eq!(predictor.predicted_position(), Position3D::new(2, 0, 0.0));

        // Large authoritative correction (e.g. teleport/desync) snaps cleanly
        predictor.apply_server_correction(Position3D::new(20, 20, 0.0), 2);
        assert_eq!(predictor.pending_count(), 0);
        assert_eq!(predictor.predicted_position(), Position3D::new(20, 20, 0.0));
    }

    #[test]
    fn test_entity_interpolation_under_high_latency() {
        let mut interpolator = EntityInterpolator::new(200);
        let entity = EntityId::new();

        interpolator.push_snapshot(entity, 1000, Position3D::new(0, 0, 0.0));
        interpolator.push_snapshot(entity, 1200, Position3D::new(10, 0, 0.0));

        // At render_time = 1300 with 200ms interpolation delay -> target_time = 1100 (midpoint!)
        let mid = interpolator.get_interpolated_f32(entity, 1300).unwrap();
        assert!((mid.0 - 5.0).abs() < 0.001);
        assert_eq!(
            interpolator.get_interpolated(entity, 1300).unwrap(),
            Position3D::new(5, 0, 0.0)
        );
    }
}
