//! Valkryn MMORPG - Shared Core Library
//! ======================================
//! Shared types and game systems used by both server and client.
//! Tipos y utilidades compartidas usadas por servidor y cliente.
//!
//! This module provides core game types, serialization support,
//! and common utilities for the entire project.
//! Este módulo proporciona tipos de juego centrales, soporte de serialización,
//! y utilidades comunes para todo el proyecto.
//!
//! # Modules / Módulos
//! - `types` - Core game data types
//! - `network` - Network protocol definitions
//! - `errors` - Error types
//! - `utils` - Common utilities
//!
//! # Usage / Uso
//! ```rust
//! use valkryn_shared::prelude::*;
//! ```

// ============================================================================
// Module Declarations / Declaraciones de Módulos
// ============================================================================

// Core game types / Tipos de juego principales
pub mod types;
// Character system / Sistema de personajes
pub mod character;
// Chat and social system / Sistema de chat y social
pub mod chat;
// Combat system / Sistema de combate
pub mod combat;
// Inventory system / Sistema de inventario
pub mod inventory;
// Item definitions and instances / Definiciones e instancias de ítem
pub mod items;
// Network protocol / Protocolo de red
pub mod network;
// NPC and AI system / Sistema de NPC e IA
pub mod npc;
// Quest system / Sistema de misiones
pub mod quests;
// World and map system / Sistema de mundo y mapas
pub mod world;
// Error types / Tipos de error
pub mod errors;
// Guild system / Sistema de clanes
pub mod guild;
// Common utilities / Utilidades comunes
pub mod utils;
// Serialization helpers / Ayudas de serialización
pub mod serialization;
// Panic handling and graceful shutdown / Manejo de pánicos y cierre elegante
pub mod panic_handler;

/// Prelude module for convenient imports
/// Módulo prelude para importaciones convenientes
pub mod prelude {
    // Re-export commonly used types / Re-exportar tipos de uso común
    pub use crate::types::*;
    pub use crate::errors::*;
    pub use crate::items::{ItemDatabase, ItemDefinition, ItemInstance, ItemStats, Enchantment};
    pub use crate::inventory::{Inventory, ItemContextAction, DEFAULT_INVENTORY_SLOTS};
}

// ============================================================================
// Version Information / Información de Versión
// ============================================================================

/// Library version / Versión de la librería
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Protocol version for network compatibility
/// Versión del protocolo para compatibilidad de red
pub const PROTOCOL_VERSION: u32 = 1;

/// Maximum supported players per server
/// Máximo de jugadores soportados por servidor
pub const MAX_PLAYERS: usize = 10_000;

/// Default network tick rate (20 Hz)
/// Tasa de tick de red por defecto (20 Hz)
pub const DEFAULT_TICK_RATE: u32 = 20;

/// Tick interval in milliseconds / Intervalo de tick en milisegundos
pub const TICK_INTERVAL_MS: u64 = 1000 / DEFAULT_TICK_RATE as u64;

// ============================================================================
// Module Implementations / Implementaciones de Módulos
// ============================================================================

/// Initialize the shared library
/// Inicializar la librería compartida
pub fn init() {
    // Initialize tracing / Inicializar tracing
    tracing::info!("Initializing valkryn-shared v{}", VERSION);
}

// ============================================================================
// Tests / Pruebas
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        // Verify version is set / Verificar que la versión está establecida
        assert_eq!(VERSION, "0.1.0");
    }

    #[test]
    fn test_protocol_version() {
        // Verify protocol compatibility / Verificar compatibilidad del protocolo
        assert!(PROTOCOL_VERSION >= 1);
    }

    #[test]
    fn test_constants() {
        // Verify constants are valid / Verificar que las constantes son válidas
        assert!(MAX_PLAYERS > 0);
        assert!(DEFAULT_TICK_RATE > 0);
        assert!(TICK_INTERVAL_MS > 0);
    }
}