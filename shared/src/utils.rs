//! Utilities Module / Módulo de Utilidades
//! =======================================
//! Common utility functions used throughout the project.
//! Funciones de utilidad comunes usadas en todo el proyecto.

// ============================================================================
// Time Utilities / Utilidades de Tiempo
// ============================================================================

/// Get current timestamp in milliseconds / Obtener marca de tiempo actual en milisegundos
pub fn current_timestamp_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Get current timestamp in seconds / Obtener marca de tiempo actual en segundos
pub fn current_timestamp_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Format duration as human-readable string
/// Formatear duración como cadena legible por humanos
pub fn format_duration(seconds: i64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;

    if hours > 0 {
        format!("{}h {}m {}s", hours, minutes, secs)
    } else if minutes > 0 {
        format!("{}m {}s", minutes, secs)
    } else {
        format!("{}s", secs)
    }
}

/// Format timestamp as HH:MM / Formatear marca de tiempo como HH:MM
pub fn format_time(timestamp: i64) -> String {
    let dt = chrono::DateTime::from_timestamp(timestamp, 0)
        .unwrap_or_else(|| chrono::Utc::now());
    dt.format("%H:%M").to_string()
}

// ============================================================================
// String Utilities / Utilidades de Cadena
// ============================================================================

/// Validate username format (3-16 alphanumeric characters)
/// Validar formato de nombre de usuario (3-16 caracteres alfanuméricos)
pub fn validate_username(username: &str) -> bool {
    let len = username.len();
    len >= 3 && len <= 16 && username.chars().all(|c| c.is_alphanumeric())
}

/// Validate password format (minimum 8 characters)
/// Validar formato de contraseña (mínimo 8 caracteres)
pub fn validate_password(password: &str) -> bool {
    password.len() >= 8
}

/// Validate character name (2-20 characters)
/// Validar nombre de personaje (2-20 caracteres)
pub fn validate_character_name(name: &str) -> bool {
    let len = name.len();
    len >= 2 && len <= 20 && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Validate guild name (3-20 characters)
/// Validar nombre de clan (3-20 caracteres)
pub fn validate_guild_name(name: &str) -> bool {
    let len = name.len();
    len >= 3 && len <= 20 && name.chars().all(|c| c.is_alphanumeric())
}

// ============================================================================
// Math Utilities / Utilidades Matemáticas
// ============================================================================

/// Linear interpolation / Interpolación lineal
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Clamp value between min and max / Limitar valor entre mínimo y máximo
pub fn clamp<T: PartialOrd>(value: T, min: T, max: T) -> T {
    if value < min { min } else if value > max { max } else { value }
}

/// Calculate percentage / Calcular porcentaje
pub fn percentage(value: f32, total: f32) -> f32 {
    if total == 0.0 { 0.0 } else { (value / total) * 100.0 }
}

// ============================================================================
// Random Utilities / Utilidades Aleatorias
// ============================================================================

/// Generate random value in range (0.9 to 1.1) for damage variance
/// Generar valor aleatorio en rango (0.9 a 1.1) para varianza de daño
pub fn damage_variance() -> f32 {
    0.9 + (rand::random::<f32>() * 0.2)
}

// ============================================================================
// Configuration Constants / Constantes de Configuración
// ============================================================================

/// Network configuration / Configuración de red
pub mod config {
    /// Default server port / Puerto de servidor por defecto
    pub const DEFAULT_PORT: u16 = 8080;
    /// WebSocket port / Puerto WebSocket
    pub const WEBSOCKET_PORT: u16 = 8081;
    /// Maximum connections / Conexiones máximas
    pub const MAX_CONNECTIONS: usize = 10_000;
    /// Keep-alive interval in seconds / Intervalo de mantener vivo en segundos
    pub const KEEP_ALIVE_INTERVAL: u64 = 30;
    /// Connection timeout in seconds / Timeout de conexión en segundos
    pub const CONNECTION_TIMEOUT: u64 = 10;
    /// Rate limit: max requests per second / Límite de tasa: máx requests por segundo
    pub const RATE_LIMIT_MAX_REQUESTS: u32 = 100;
}

/// Game configuration / Configuración del juego
pub mod game {
    /// Starting attribute points / Puntos de atributos iniciales
    pub const STARTING_ATTRIBUTE_POINTS: u32 = 100;
    /// Minimum attribute value / Valor mínimo de atributo
    pub const MIN_ATTRIBUTE: u8 = 5;
    /// Maximum attribute value / Valor máximo de atributo
    pub const MAX_ATTRIBUTE: u8 = 50;
    /// Level up attribute bonus / Bonus de atributo al subir de nivel
    pub const LEVEL_UP_BONUS: u8 = 5;
    /// Inventory slot count / Cantidad de ranuras de inventario
    pub const INVENTORY_SLOTS: u32 = 20;
    /// Interaction range (tiles) / Rango de interacción (baldosas)
    pub const INTERACTION_RANGE: i32 = 3;
    /// Respawn timer in seconds / Temporizador de respawn en segundos
    pub const RESPAWN_TIME: i64 = 30;
    /// Aggro range for NPCs / Rango de agresión para NPCs
    pub const AGGRO_RANGE: f32 = 10.0;
    /// Chase range (aggro + 5) / Rango de persecución (agresión + 5)
    pub const CHASE_RANGE: f32 = 15.0;
    /// NPC respawn time in seconds / Tiempo de respawn de NPC en segundos
    pub const NPC_RESPAWN_TIME: i64 = 60;
}

/// Chat configuration / Configuración de chat
pub mod chat {
    /// Say channel range (tiles) / Rango del canal decir (baldosas)
    pub const SAY_RANGE: i32 = 30;
    /// Max messages per window / Máx mensajes por ventana
    pub const RATE_LIMIT_MESSAGES: u32 = 5;
    /// Rate limit window in seconds / Ventana de límite de tasa en segundos
    pub const RATE_LIMIT_WINDOW: u32 = 10;
    /// Mute duration in seconds / Duración de silencio en segundos
    pub const MUTE_DURATION: i64 = 30;
}

/// Authentication configuration / Configuración de autenticación
pub mod auth {
    /// Session token validity in seconds / Validez del token de sesión en segundos
    pub const SESSION_DURATION: i64 = 24 * 60 * 60; // 24 hours
    /// Max characters per account / Máx personajes por cuenta
    pub const MAX_CHARACTERS: u32 = 8;
    /// Failed attempts before lockout / Intentos fallidos antes de bloqueo
    pub const MAX_FAILED_ATTEMPTS: u32 = 5;
    /// Lockout duration in minutes / Duración de bloqueo en minutos
    pub const LOCKOUT_DURATION: i64 = 15;
    /// Failed attempt window in seconds / Ventana de intentos fallidos en segundos
    pub const FAILED_ATTEMPT_WINDOW: i64 = 5 * 60;
    /// Bcrypt cost factor / Factor de costo bcrypt
    pub const BCRYPT_COST: u32 = 12;
}

// ============================================================================
// Tests / Pruebas
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_username() {
        assert!(validate_username("validuser"));
        assert!(validate_username("abc"));
        assert!(!validate_username("ab"));
        assert!(!validate_username("a"));
        assert!(!validate_username("user@name"));
    }

    #[test]
    fn test_validate_password() {
        assert!(validate_password("password123"));
        assert!(!validate_password("short"));
    }

    #[test]
    fn test_validate_character_name() {
        assert!(validate_character_name("ValidName"));
        assert!(validate_character_name("Name_123"));
        assert!(!validate_character_name("a"));
    }

    #[test]
    fn test_lerp() {
        assert!((lerp(0.0, 10.0, 0.5) - 5.0).abs() < 0.001);
        assert!((lerp(0.0, 10.0, 0.0) - 0.0).abs() < 0.001);
        assert!((lerp(0.0, 10.0, 1.0) - 10.0).abs() < 0.001);
    }

    #[test]
    fn test_clamp() {
        assert_eq!(clamp(5, 0, 10), 5);
        assert_eq!(clamp(-1, 0, 10), 0);
        assert_eq!(clamp(11, 0, 10), 10);
    }

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(45), "45s");
        assert_eq!(format_duration(90), "1m 30s");
        assert_eq!(format_duration(3661), "1h 1m 1s");
    }

    #[test]
    fn test_damage_variance() {
        for _ in 0..1000 {
            let variance = damage_variance();
            assert!(variance >= 0.9 && variance <= 1.1);
        }
    }
}