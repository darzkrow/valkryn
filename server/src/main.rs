//! Valkryn - Server
//! ==========================
//! Game server for the Valkryn project.
//! Servidor de juego para el proyecto Valkryn.
//!
//! This module handles:
//! - Network connections (TCP/WebSocket)
//! - Game state management
//! - Player authentication
//! - Combat, quests, inventory, chat
//! - Database persistence
//!
//! # Architecture / Arquitectura
//! The server uses an async architecture with Tokio for handling
//! thousands of concurrent connections.
//!
//! # Running the Server / Ejecutar el Servidor
//! ```bash
//! # Development mode
//! cargo run --package valkryn-server
//!
//! # Release mode
//! cargo run --package valkryn-server --release
//! ```
//!
//! # Configuration / Configuración
//! Server can be configured via environment variables:
//! - `VALKRYN_PORT` - Server port (default: 8080)
//! - `VALKRYN_WS_PORT` - WebSocket port (default: 8081)
//! - `VALKRYN_DB_URL` - PostgreSQL connection URL
//! - `VALKRYN_LOG_LEVEL` - Logging level (default: info)

// ============================================================================
// Module Declarations / Declaraciones de Módulos
// ============================================================================

// Crate-level documentation imports
// Importaciones de documentación a nivel de crate
use valkryn_server::database;
use valkryn_server::network::NetworkServer;
use valkryn_shared::{utils, PROTOCOL_VERSION, VERSION};
use std::net::SocketAddr;

// ============================================================================
// Main Entry Point / Punto de Entrada Principal
// ============================================================================

/// Main server entry point
/// Punto de entrada principal del servidor
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize panic handler for graceful shutdown
    // Inicializar manejador de pánicos para cierre elegante
    valkryn_shared::panic_handler::init_panic_handler();

    // Setup graceful shutdown signal
    // Configurar señal de cierre elegante
    let shutdown_rx = valkryn_shared::panic_handler::setup_graceful_shutdown();

    // Load configuration / Cargar configuración
    let config = load_config();

    // Initialize logging / Inicializar logging
    init_logging(&config.log_level);

    // Display banner / Mostrar banner
    print_banner();

    // Initialize shared library / Inicializar librería compartida
    valkryn_shared::init();

    // Initialize database connection pool / Inicializar pool de conexiones a base de datos
    let db_pool = initialize_database(&config).await?;

    // Start server / Iniciar servidor
    start_server(config, db_pool, shutdown_rx).await?;

    Ok(())
}

// ============================================================================
// Logging Setup / Configuración de Logging
// ============================================================================

/// Initialize logging system / Inicializar sistema de logging
fn init_logging(log_level: &str) {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

    // Set up tracing subscriber with env filter
    // Configurar suscriptor de tracing con filtro de entorno
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(log_level));

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Logging initialized / Logging inicializado");
}

/// Load server configuration from environment
/// Cargar configuración del servidor desde entorno
fn load_config() -> ServerConfig {
    ServerConfig {
        port: std::env::var("VALKRYN_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(utils::config::DEFAULT_PORT),
        ws_port: std::env::var("VALKRYN_WS_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(utils::config::WEBSOCKET_PORT),
        db_url: std::env::var("VALKRYN_DB_URL")
            .unwrap_or_else(|_| "postgres://valkryn:valkryn_dev@localhost:5432/valkryn".to_string()),
        max_players: utils::config::MAX_CONNECTIONS,
        log_level: std::env::var("VALKRYN_LOG_LEVEL")
            .unwrap_or_else(|_| "info".to_string()),
        db_max_connections: std::env::var("VALKRYN_DB_MAX_CONNECTIONS")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(20),
    }
}

// ============================================================================
// Server Configuration / Configuración del Servidor
// ============================================================================

/// Server configuration / Configuración del servidor
#[derive(Debug, Clone)]
struct ServerConfig {
    /// TCP port for client connections / Puerto TCP para conexiones de clientes
    port: u16,
    /// WebSocket port for browser clients / Puerto WebSocket para clientes de navegador
    ws_port: u16,
    /// Database connection URL / URL de conexión a la base de datos
    db_url: String,
    /// Maximum concurrent players / Jugadores concurrentes máximos
    max_players: usize,
    /// Logging level / Nivel de logging
    log_level: String,
    /// Database max connections / Conexiones máximas a base de datos
    db_max_connections: u32,
}

// ============================================================================
// Database Initialization / Inicialización de Base de Datos
// ============================================================================

/// Initialize database connection pool
/// Inicializar pool de conexiones a base de datos
async fn initialize_database(config: &ServerConfig) -> anyhow::Result<database::DatabasePool> {
    use database::DatabaseConfig;
    
    let db_config = DatabaseConfig {
        url: config.db_url.clone(),
        max_connections: config.db_max_connections,
        connection_timeout: 10,
        statement_timeout: 30,
    };

    let pool = database::DatabasePool::new(db_config).await?;
    
    // Check database connectivity
    pool.check_connectivity().await?;
    
    // Log pool statistics
    let stats = pool.get_stats();
    tracing::info!(
        "Database pool initialized: {} connections (max: {}, available: {})",
        stats.size,
        stats.max_size,
        stats.available
    );

    Ok(pool)
}

// ============================================================================
// Server Startup / Inicio del Servidor
// ============================================================================

/// Start the game server / Iniciar el servidor de juego
async fn start_server(
    config: ServerConfig, 
    db_pool: database::DatabasePool,
    shutdown_rx: tokio::sync::oneshot::Receiver<()>
) -> anyhow::Result<()> {
    tracing::info!("Starting Valkryn Server v{}", VERSION);
    tracing::info!("Server configuration: {:?}", config);

    // Create and start TCP + WebSocket network server
    let (network_server, _incoming_rx) = NetworkServer::new(config.max_players);
    let tcp_addr: SocketAddr = format!("0.0.0.0:{}", config.port).parse()?;
    let ws_addr: SocketAddr = format!("0.0.0.0:{}", config.ws_port).parse()?;
    network_server.start_tcp(tcp_addr).await?;
    network_server.start_websocket(ws_addr).await?;

    // Start server loop with graceful shutdown
    // Iniciar bucle del servidor con cierre elegante
    server_loop(network_server, config, db_pool, shutdown_rx).await?;

    Ok(())
}

/// Server main loop
/// Bucle principal del servidor
async fn server_loop(
    server: NetworkServer,
    config: ServerConfig, 
    db_pool: database::DatabasePool,
    mut shutdown_rx: tokio::sync::oneshot::Receiver<()>
) -> anyhow::Result<()> {
    tracing::info!(
        "Server listening on TCP {} and WebSocket {}",
        config.port,
        config.ws_port
    );
    tracing::info!("Max players: {}", config.max_players);

    // Run server until shutdown signal
    // Ejecutar servidor hasta señal de apagado
    loop {
        tokio::select! {
            // Check for shutdown signal
            // Verificar señal de apagado
            _ = &mut shutdown_rx => {
                tracing::info!("Shutdown signal received, initiating graceful shutdown...");
                break;
            }
            
            // Periodic health and connection monitoring
            _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {
                let health = database::DatabaseHealth::check(&db_pool).await;
                if !health.connected {
                    tracing::error!("Database connection lost!");
                }
                tracing::debug!("Connected clients: {}/{}", server.connected_count(), config.max_players);
            }
        }
    }

    // Perform graceful shutdown
    // Realizar cierre elegante
    valkryn_shared::panic_handler::perform_graceful_shutdown(|| {
        Box::pin(async move {
            tracing::info!("Saving server state...");
            tracing::info!("Closing connections...");
            server.shutdown();
            tracing::info!("Shutdown complete");
        })
    }).await;

    Ok(())
}

// ============================================================================
// Banner / Banner
// ============================================================================

/// Print server banner / Imprimir banner del servidor
fn print_banner() {
    println!();
    println!("╔═══════════════════════════════════════════════════════════════╗");
    println!("║                                                               ║");
    println!("║   V A L K R Y N   M M O R P G   S E R V E R                   ║");
    println!("║                                                               ║");
    println!("║   Version: {}                                                  ║", VERSION);
    println!("║   Protocol: {}                                                  ║", PROTOCOL_VERSION);
    println!("║                                                               ║");
    println!("╚═══════════════════════════════════════════════════════════════╝");
    println!();
}

// ============================================================================
// Tests / Pruebas
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn test_load_default_config() {
        let _guard = ENV_LOCK.lock().unwrap();
        // Set environment variables to ensure test isolation
        std::env::remove_var("VALKRYN_PORT");
        std::env::remove_var("VALKRYN_WS_PORT");
        std::env::remove_var("VALKRYN_DB_URL");
        std::env::remove_var("VALKRYN_DB_MAX_CONNECTIONS");
        std::env::remove_var("VALKRYN_LOG_LEVEL");
        
        let config = load_config();
        
        assert_eq!(config.port, 8080);
        assert_eq!(config.ws_port, 8081);
        assert_eq!(config.max_players, 10_000);
        assert_eq!(config.log_level, "info");
        assert_eq!(config.db_max_connections, 20);
    }

    #[test]
    fn test_load_custom_config() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("VALKRYN_PORT", "9000");
        std::env::set_var("VALKRYN_WS_PORT", "9001");
        std::env::set_var("VALKRYN_LOG_LEVEL", "debug");
        std::env::set_var("VALKRYN_DB_MAX_CONNECTIONS", "50");
        
        let config = load_config();
        
        assert_eq!(config.port, 9000);
        assert_eq!(config.ws_port, 9001);
        assert_eq!(config.log_level, "debug");
        assert_eq!(config.db_max_connections, 50);
        
        // Clean up
        std::env::remove_var("VALKRYN_PORT");
        std::env::remove_var("VALKRYN_WS_PORT");
        std::env::remove_var("VALKRYN_LOG_LEVEL");
        std::env::remove_var("VALKRYN_DB_MAX_CONNECTIONS");
    }
}