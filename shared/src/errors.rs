//! Error Types Module / Módulo de Tipos de Error
//! =============================================
//! Error types used throughout the project for consistent error handling.
//! Tipos de error usados en todo el proyecto para manejo consistente de errores.

use thiserror::Error;

// ============================================================================
// Network Errors / Errores de Red
// ============================================================================

/// Network-related errors / Errores relacionados con la red
#[derive(Debug, Error)]
pub enum NetworkError {
    #[error("Connection refused: {0}")]
    ConnectionRefused(String),

    #[error("Connection timeout: {0}")]
    ConnectionTimeout(String),

    #[error("Connection closed: {0}")]
    ConnectionClosed(String),

    #[error("Invalid packet: {0}")]
    InvalidPacket(String),

    #[error("Packet serialization error: {0}")]
    SerializationError(String),

    #[error("Unsupported protocol version: {0}")]
    UnsupportedProtocol(String),

    #[error("Rate limit exceeded")]
    RateLimitExceeded,

    #[error("Invalid address: {0}")]
    InvalidAddress(String),

    #[error("TLS error: {0}")]
    TlsError(String),
}

// ============================================================================
// Game Errors / Errores del Juego
// ============================================================================

/// Game logic errors / Errores de lógica del juego
#[derive(Debug, Error)]
pub enum GameError {
    #[error("Character not found: {0}")]
    CharacterNotFound(String),

    #[error("Account not found: {0}")]
    AccountNotFound(String),

    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("Account locked until: {0}")]
    AccountLocked(String),

    #[error("Character already online")]
    CharacterAlreadyOnline,

    #[error("Session expired")]
    SessionExpired,

    #[error("Invalid session token")]
    InvalidToken,

    #[error("Insufficient permissions: {0}")]
    InsufficientPermissions(String),

    #[error("Invalid movement: {0}")]
    InvalidMovement(String),

    #[error("Inventory full")]
    InventoryFull,

    #[error("Item not found: {0}")]
    ItemNotFound(String),

    #[error("Invalid equipment slot: {0}")]
    InvalidEquipmentSlot(String),

    #[error("Level requirement not met: {0}")]
    LevelRequirementNotMet(String),

    #[error("Quest not found: {0}")]
    QuestNotFound(String),

    #[error("Quest objective not complete")]
    QuestObjectiveNotComplete,

    #[error("Zone not found: {0}")]
    ZoneNotFound(String),

    #[error("Guild not found: {0}")]
    GuildNotFound(String),

    #[error("Guild name already taken")]
    GuildNameTaken,

    #[error("Not in guild")]
    NotInGuild,

    #[error("Already in guild")]
    AlreadyInGuild,
}

// ============================================================================
// Database Errors / Errores de Base de Datos
// ============================================================================

/// Database-related errors / Errores relacionados con la base de datos
#[derive(Debug, Error)]
pub enum DatabaseError {
    #[error("Connection failed: {0}")]
    ConnectionFailed(String),

    #[error("Query failed: {0}")]
    QueryFailed(String),

    #[error("Constraint violation: {0}")]
    ConstraintViolation(String),

    #[error("Transaction rolled back")]
    TransactionRolledBack,

    #[error("Migration failed: {0}")]
    MigrationFailed(String),

    #[error("Data not found: {0}")]
    DataNotFound(String),
}

impl DatabaseError {
    /// Check if error is retryable / Verificar si el error es reintentable
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::ConnectionFailed(_) | Self::QueryFailed(_))
    }
}

// ============================================================================
// Authentication Errors / Errores de Autenticación
// ============================================================================

/// Authentication errors / Errores de autenticación
#[derive(Debug, Error)]
pub enum AuthError {
    #[error("Invalid username or password")]
    InvalidCredentials,

    #[error("Account locked until: {0}")]
    AccountLocked(String),

    #[error("Too many failed attempts. Try again in {0} minutes")]
    TooManyAttempts(String),

    #[error("Session expired")]
    SessionExpired,

    #[error("Invalid 2FA code")]
    Invalid2FACode,

    #[error("2FA required but not configured")]
    TwoFactorNotConfigured,
}

// ============================================================================
// Combat Errors / Errores de Combate
// ============================================================================

/// Combat-related errors / Errores relacionados con combate
#[derive(Debug, Error)]
pub enum CombatError {
    #[error("Target not found: {0}")]
    TargetNotFound(String),

    #[error("Target out of range")]
    TargetOutOfRange,

    #[error("Not enough mana: {0}")]
    NotEnoughMana(String),

    #[error("Skill on cooldown: {0}")]
    SkillOnCooldown(String),

    #[error("Cannot attack in safe zone")]
    SafeZoneAttack,

    #[error("Cannot attack party member")]
    CannotAttackPartyMember,

    #[error("Cannot attack guild member")]
    CannotAttackGuildMember,
}

// ============================================================================
// Validation Errors / Errores de Validación
// ============================================================================

/// Input validation errors / Errores de validación de entrada
#[derive(Debug, Error)]
pub enum ValidationError {
    #[error("Username must be 3-16 alphanumeric characters")]
    InvalidUsername,

    #[error("Password must be at least 8 characters")]
    InvalidPassword,

    #[error("Character name must be 2-20 characters")]
    InvalidCharacterName,

    #[error("Invalid attribute distribution: {0}")]
    InvalidAttributeDistribution(String),

    #[error("Attribute points must sum to 100")]
    AttributePointsNot100,

    #[error("Attribute must be between 5 and 50")]
    AttributeOutOfRange,

    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

// ============================================================================
// Common Result Types / Tipos de Resultado Comunes
// ============================================================================

/// Result type for network operations
/// Tipo de resultado para operaciones de red
pub type NetworkResult<T> = Result<T, NetworkError>;

/// Result type for game operations
/// Tipo de resultado para operaciones de juego
pub type GameResult<T> = Result<T, GameError>;

/// Result type for database operations
/// Tipo de resultado para operaciones de base de datos
pub type DatabaseResult<T> = Result<T, DatabaseError>;

/// Result type for authentication operations
/// Tipo de resultado para operaciones de autenticación
pub type AuthResult<T> = Result<T, AuthError>;

/// Result type for combat operations
/// Tipo de resultado para operaciones de combate
pub type CombatResult<T> = Result<T, CombatError>;

/// Result type for validation
/// Tipo de resultado para validación
pub type ValidationResult<T> = Result<T, ValidationError>;

// ============================================================================
// Error Conversion / Conversión de Errores
// ============================================================================

impl From<serde_json::Error> for NetworkError {
    fn from(err: serde_json::Error) -> Self {
        NetworkError::SerializationError(err.to_string())
    }
}

impl From<bincode::Error> for NetworkError {
    fn from(err: bincode::Error) -> Self {
        NetworkError::SerializationError(err.to_string())
    }
}

impl From<tokio::io::Error> for NetworkError {
    fn from(err: tokio::io::Error) -> Self {
        NetworkError::ConnectionRefused(err.to_string())
    }
}

// ============================================================================
// Tests / Pruebas
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_database_retryable() {
        let conn_err = DatabaseError::ConnectionFailed("test".to_string());
        assert!(conn_err.is_retryable());

        let constraint_err = DatabaseError::ConstraintViolation("test".to_string());
        assert!(!constraint_err.is_retryable());
    }

    #[test]
    fn test_error_messages() {
        let err = NetworkError::ConnectionRefused("localhost:8080".to_string());
        assert_eq!(err.to_string(), "Connection refused: localhost:8080");

        let err = GameError::InventoryFull;
        assert_eq!(err.to_string(), "Inventory full");
    }
}