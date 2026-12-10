//! Database Module / Módulo de Base de Datos
//! ==========================================
//! Database connection pooling and management for the game server.
//! Pool de conexiones a base de datos y gestión para el servidor de juego.
//!
//! This module provides:
//! - Connection pooling with SQLx PgPool
//! - Connectivity checks and health reporting
//! - Transaction management
//! - Error handling for database operations
//!
//! See Requirements: 14.5, 16.1, 16.2, 16.4

use valkryn_shared::errors::DatabaseError;
use sqlx::{postgres::PgPoolOptions, PgPool, Postgres, Transaction};
use std::time::Duration;
use tracing::info;

// ============================================================================
// Database Configuration / Configuración de Base de Datos
// ============================================================================

/// Database configuration from environment
/// Configuración de base de datos desde entorno
#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    /// Connection URL / URL de conexión
    pub url: String,
    /// Maximum connections in pool / Conexiones máximas en el pool
    pub max_connections: u32,
    /// Connection timeout in seconds / Timeout de conexión en segundos
    pub connection_timeout: u64,
    /// Statement timeout in seconds / Timeout de sentencias en segundos
    pub statement_timeout: u64,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: "postgres://valkryn:valkryn_dev@localhost:5432/valkryn".to_string(),
            max_connections: 20,
            connection_timeout: 10,
            statement_timeout: 30,
        }
    }
}

impl DatabaseConfig {
    /// Load configuration from environment
    /// Cargar configuración desde entorno
    pub fn from_env() -> Self {
        let mut config = Self::default();

        if let Ok(url) = std::env::var("VALKRYN_DB_URL") {
            config.url = url;
        }

        if let Ok(max) = std::env::var("VALKRYN_DB_MAX_CONNECTIONS") {
            if let Ok(max) = max.parse() {
                config.max_connections = max;
            }
        }

        if let Ok(timeout) = std::env::var("VALKRYN_DB_TIMEOUT") {
            if let Ok(timeout) = timeout.parse() {
                config.connection_timeout = timeout;
            }
        }

        config
    }
}

// ============================================================================
// Database Pool / Pool de Base de Datos
// ============================================================================

/// Database connection pool / Pool de conexiones a base de datos
#[derive(Debug, Clone)]
pub struct DatabasePool {
    pool: PgPool,
    config: DatabaseConfig,
}

impl DatabasePool {
    /// Create new database pool / Crear nuevo pool de base de datos
    pub async fn new(config: DatabaseConfig) -> Result<Self, DatabaseError> {
        info!(
            "Creating database pool with {} max connections",
            config.max_connections
        );

        let pool = PgPoolOptions::new()
            .max_connections(config.max_connections)
            .acquire_timeout(Duration::from_secs(config.connection_timeout))
            .connect(&config.url)
            .await
            .map_err(|e| DatabaseError::ConnectionFailed(e.to_string()))?;

        info!("Database pool created successfully");

        Ok(Self { pool, config })
    }

    /// Wrap an existing SQLx PgPool / Envolver un PgPool existente
    pub fn from_pool(pool: PgPool, config: DatabaseConfig) -> Self {
        Self { pool, config }
    }

    /// Get underlying SQLx pool reference / Obtener referencia al pool SQLx subyacente
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Begin transaction / Iniciar transacción
    pub async fn begin_transaction(&self) -> Result<Transaction<'_, Postgres>, DatabaseError> {
        self.pool
            .begin()
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))
    }

    /// Check database connectivity / Verificar conectividad de base de datos
    pub async fn check_connectivity(&self) -> Result<(), DatabaseError> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map_err(|e| DatabaseError::ConnectionFailed(e.to_string()))?;
        Ok(())
    }

    /// Get pool statistics / Obtener estadísticas del pool
    pub fn get_stats(&self) -> PoolStats {
        let size = self.pool.size() as usize;
        let available = self.pool.num_idle();
        PoolStats {
            max_size: self.config.max_connections as usize,
            size,
            available,
        }
    }
}

// ============================================================================
// Statistics / Estadísticas
// ============================================================================

/// Pool statistics / Estadísticas del pool
#[derive(Debug, Clone)]
pub struct PoolStats {
    /// Maximum pool size / Tamaño máximo del pool
    pub max_size: usize,
    /// Current pool size / Tamaño actual del pool
    pub size: usize,
    /// Available (idle) connections / Conexiones disponibles (inactivas)
    pub available: usize,
}

impl PoolStats {
    /// Check if pool is healthy / Verificar si el pool está saludable
    pub fn is_healthy(&self) -> bool {
        self.size > 0 && self.available > 0
    }

    /// Get usage percentage / Obtener porcentaje de uso
    pub fn usage_percentage(&self) -> f32 {
        if self.max_size == 0 {
            0.0
        } else {
            let in_use = self.size.saturating_sub(self.available);
            in_use as f32 / self.max_size as f32 * 100.0
        }
    }
}

// ============================================================================
// Health Check / Verificación de Salud
// ============================================================================

/// Database health status / Estado de salud de la base de datos
#[derive(Debug, Clone)]
pub struct DatabaseHealth {
    /// Connection status / Estado de conexión
    pub connected: bool,
    /// Pool statistics / Estadísticas del pool
    pub pool_stats: PoolStats,
    /// Last error (if any) / Último error (si hay)
    pub last_error: Option<String>,
    /// Response time in milliseconds / Tiempo de respuesta en milisegundos
    pub response_time_ms: u64,
}

impl DatabaseHealth {
    /// Check database health / Verificar salud de la base de datos
    pub async fn check(pool: &DatabasePool) -> Self {
        let start_time = std::time::Instant::now();

        match pool.check_connectivity().await {
            Ok(_) => Self {
                connected: true,
                pool_stats: pool.get_stats(),
                last_error: None,
                response_time_ms: start_time.elapsed().as_millis() as u64,
            },
            Err(e) => Self {
                connected: false,
                pool_stats: pool.get_stats(),
                last_error: Some(e.to_string()),
                response_time_ms: start_time.elapsed().as_millis() as u64,
            },
        }
    }
}

// ============================================================================
// Tests / Pruebas
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    #[tokio::test]
    #[serial]
    async fn test_database_config() {
        std::env::set_var("VALKRYN_DB_URL", "postgres://localhost/test_db");
        std::env::set_var("VALKRYN_DB_MAX_CONNECTIONS", "50");
        std::env::set_var("VALKRYN_DB_TIMEOUT", "15");

        let config = DatabaseConfig::from_env();

        assert_eq!(config.url, "postgres://localhost/test_db");
        assert_eq!(config.max_connections, 50);
        assert_eq!(config.connection_timeout, 15);

        std::env::remove_var("VALKRYN_DB_URL");
        std::env::remove_var("VALKRYN_DB_MAX_CONNECTIONS");
        std::env::remove_var("VALKRYN_DB_TIMEOUT");
    }

    #[test]
    fn test_pool_stats_healthy() {
        let stats = PoolStats {
            max_size: 20,
            size: 10,
            available: 5,
        };

        assert!(stats.is_healthy());
        assert_eq!(stats.usage_percentage(), 25.0);
    }

    #[test]
    fn test_pool_stats_unhealthy() {
        let stats = PoolStats {
            max_size: 20,
            size: 0,
            available: 0,
        };

        assert!(!stats.is_healthy());
        assert_eq!(stats.usage_percentage(), 0.0);
    }

    #[tokio::test]
    #[serial]
    async fn test_database_live_connectivity_when_reachable() {
        let config = DatabaseConfig::from_env();
        let host_port = config
            .url
            .split('@')
            .nth(1)
            .and_then(|s| s.split('/').next())
            .unwrap_or("localhost:5432");

        if tokio::net::TcpStream::connect(host_port).await.is_err() {
            // Skip live DB check if PostgreSQL is not running on this host
            return;
        }

        let pool = DatabasePool::new(config)
            .await
            .expect("should connect to Docker PostgreSQL");
        pool.check_connectivity()
            .await
            .expect("SELECT 1 should succeed");

        let health = DatabaseHealth::check(&pool).await;
        assert!(health.connected);
        assert!(health.last_error.is_none());
        assert!(health.pool_stats.size >= 1);
    }
}
