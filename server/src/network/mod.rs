//! Server Networking Module / Módulo de Red del Servidor
//! =======================================================
//! Handles TCP and WebSocket connections, 20Hz delta synchronization,
//! and server-authoritative movement validation.

pub mod delta;
pub mod server;
pub mod validation;

pub use delta::{DeltaTracker, EntitySyncState, TICK_INTERVAL, TICK_RATE_HZ};
pub use server::{IncomingPacket, NetworkServer};
pub use validation::{MovementValidationConfig, MovementValidationResult, MovementValidator};
