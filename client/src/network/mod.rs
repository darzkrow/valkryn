//! Client Networking Module / Módulo de Red del Cliente
//! ======================================================
//! TCP and WebSocket client with automatic keep-alive, client-side prediction,
//! and remote entity interpolation.

pub mod client;
pub mod prediction;

pub use client::{NetworkClient, DEFAULT_KEEPALIVE_INTERVAL};
pub use prediction::{EntityInterpolator, MovementPredictor};
