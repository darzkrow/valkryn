//! Delta State Updates / Actualizaciones Delta de Estado
//! ======================================================
//! Tracks entity state changes and emits minimal 20Hz DeltaUpdate packets.
//! See Requirement: 2.4

use valkryn_shared::network::{DeltaUpdate, EntityDelta};
use valkryn_shared::types::{EntityId, Position3D};
use std::collections::HashMap;
use std::time::Duration;

/// Network synchronization tick rate (20 Hz)
pub const TICK_RATE_HZ: u32 = 20;
/// Duration between delta broadcast ticks (50 ms)
pub const TICK_INTERVAL: Duration = Duration::from_millis(1000 / TICK_RATE_HZ as u64);

/// Authoritative synchronized fields for a single entity
#[derive(Debug, Clone, PartialEq)]
pub struct EntitySyncState {
    pub position: Position3D,
    pub health: i32,
    pub mana: i32,
}

/// Tracks dirty entity state and generates minimal `DeltaUpdate` payloads.
#[derive(Debug, Default)]
pub struct DeltaTracker {
    current: HashMap<EntityId, EntitySyncState>,
    last_sent: HashMap<EntityId, EntitySyncState>,
}

impl DeltaTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record the latest authoritative state for `id`.
    pub fn update_entity(&mut self, id: EntityId, state: EntitySyncState) {
        self.current.insert(id, state);
    }

    /// Remove an entity from delta tracking (e.g., despawn/disconnect).
    pub fn remove_entity(&mut self, id: EntityId) {
        self.current.remove(&id);
        self.last_sent.remove(&id);
    }

    /// Collect all fields that changed since the last `collect_delta` call and reset dirty tracking.
    /// Returns `None` if no entity state changed.
    pub fn collect_delta(&mut self) -> Option<DeltaUpdate> {
        let mut updates = Vec::new();

        for (&entity_id, cur) in &self.current {
            match self.last_sent.get(&entity_id) {
                None => {
                    updates.push(EntityDelta {
                        entity_id,
                        position: Some(cur.position),
                        health: Some(cur.health),
                        mana: Some(cur.mana),
                    });
                }
                Some(prev) => {
                    let pos_changed = cur.position != prev.position;
                    let hp_changed = cur.health != prev.health;
                    let mana_changed = cur.mana != prev.mana;

                    if pos_changed || hp_changed || mana_changed {
                        updates.push(EntityDelta {
                            entity_id,
                            position: if pos_changed { Some(cur.position) } else { None },
                            health: if hp_changed { Some(cur.health) } else { None },
                            mana: if mana_changed { Some(cur.mana) } else { None },
                        });
                    }
                }
            }
        }

        if updates.is_empty() {
            return None;
        }

        self.last_sent = self.current.clone();
        Some(DeltaUpdate { updates })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_delta_tracker_emits_only_changed_fields() {
        let mut tracker = DeltaTracker::new();
        let e1 = EntityId::new();
        let e2 = EntityId::new();

        tracker.update_entity(
            e1,
            EntitySyncState {
                position: Position3D::new(1, 2, 0.0),
                health: 100,
                mana: 50,
            },
        );
        tracker.update_entity(
            e2,
            EntitySyncState {
                position: Position3D::new(5, 5, 0.0),
                health: 80,
                mana: 40,
            },
        );

        let first = tracker.collect_delta().expect("initial delta expected");
        assert_eq!(first.updates.len(), 2);

        // No changes -> None
        assert!(tracker.collect_delta().is_none());

        // Change only e1's health
        tracker.update_entity(
            e1,
            EntitySyncState {
                position: Position3D::new(1, 2, 0.0),
                health: 75,
                mana: 50,
            },
        );

        let second = tracker.collect_delta().expect("delta expected for e1");
        assert_eq!(second.updates.len(), 1);
        let d = &second.updates[0];
        assert_eq!(d.entity_id, e1);
        assert!(d.position.is_none());
        assert_eq!(d.health, Some(75));
        assert!(d.mana.is_none());
    }
}
