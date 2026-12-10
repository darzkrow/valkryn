//! Isometric MMORPG - Client
//! ==========================
//! Game client for the Isometric MMORPG project.
//! Cliente de juego para el proyecto Isometric MMORPG.
//!
//! This module handles:
//! - Isometric rendering with Bevy 0.13
//! - User input handling
//! - Network communication
//! - Audio playback
//! - UI/HUD rendering
//!
//! # Architecture / Arquitectura
//! The client uses Bevy's ECS (Entity Component System) architecture
//! for rendering and game loop management.
//!
//! # Running the Client / Ejecutar el Cliente
//! ```bash
//! # Development mode
//! cargo run --package valkryn-client
//!
//! # Release mode
//! cargo run --package valkryn-client --release
//! ```
//!
//! # Configuration / Configuración
//! Client can be configured via environment variables:
//! - `VALKRYN_SERVER` - Server address (default: localhost:8080)
//! - `VALKRYN_RESOLUTION` - Window resolution (default: 1280x720)
//! - `VALKRYN_FULLSCREEN` - Fullscreen mode (default: false)

// ============================================================================
// Module Declarations / Declaraciones de Módulos
// ============================================================================

// Crate-level documentation / Documentación a nivel de crate
use bevy::prelude::*;
use valkryn_shared::VERSION;

// ============================================================================
// Main Entry Point / Punto de Entrada Principal
// ============================================================================

/// Main client entry point using Bevy
/// Punto de entrada principal del cliente usando Bevy
fn main() {
    // Initialize panic handler for graceful shutdown
    // Inicializar manejador de pánicos para cierre elegante
    valkryn_shared::panic_handler::init_panic_handler();

    // Initialize logging / Inicializar logging
    init_logging();

    // Display banner / Mostrar banner
    print_banner();

    // Load configuration / Cargar configuración
    let config = load_config();

    // Initialize shared library / Inicializar librería compartida
    valkryn_shared::init();

    // Start Bevy app / Iniciar aplicación Bevy
    run_bevy_app(config);
}

// ============================================================================
// Bevy App Setup / Configuración de la App Bevy
// ============================================================================

/// Run the Bevy application / Ejecutar la aplicación Bevy
fn run_bevy_app(config: ClientConfig) {
    // Create Bevy app / Crear app Bevy
    App::new()
        // Add default plugins / Agregar plugins por defecto
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Valkryn".into(),
                resolution: (config.width as f32, config.height as f32).into(),
                resizable: true,
                mode: if config.fullscreen {
                    bevy::window::WindowMode::BorderlessFullscreen
                } else {
                    bevy::window::WindowMode::Windowed
                },
                ..default()
            }),
            ..default()
        }))
        // Add game state resource / Agregar recurso de estado del juego
        .init_resource::<GameState>()
        // Add isometric rendering plugin / Agregar plugin de renderizado isométrico
        .add_plugins(valkryn_client::isometric::IsometricRenderPlugin)
        // Add floating damage number plugin / Plugin de visualización de daño
        .add_plugins(valkryn_client::combat::DamageVisualizationPlugin)
        // Add quest journal UI plugin / Plugin del diario de misiones
        .add_plugins(valkryn_client::quest_ui::QuestJournalPlugin)
        // Add audio and UI plugins / Plugins de audio e interfaz
        .add_plugins((
            valkryn_client::audio::AudioSystemPlugin,
            valkryn_client::ui::GameUiPlugin,
        ))
        // Add startup system / Agregar sistema de inicio
        .add_systems(Startup, setup)
        // Add update systems / Agregar sistemas de actualización
        .add_systems(Update, (
            handle_input,
            update_network,
            render_frame,
        ))
        // Run the app / Ejecutar la app
        .run();
}

// ============================================================================
// Game State / Estado del Juego
// ============================================================================

/// Client game state / Estado del juego del cliente
#[derive(Default, Debug, Clone, bevy::prelude::Resource)]
struct GameState {
    /// Connection status / Estado de conexión
    connection: ConnectionState,
    /// Current screen / Pantalla actual
    screen: Screen,
    /// Player entity if logged in / Entidad del jugador si ha iniciado sesión
    player_entity: Option<uuid::Uuid>,
    /// Elapsed seconds since last keep-alive / Segundos desde el último keep-alive
    last_keepalive: f32,
}

/// Connection state / Estado de conexión
#[derive(Default, Debug, Clone, PartialEq)]
enum ConnectionState {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Authenticated,
}

/// Screen states / Estados de pantalla
#[derive(Default, Debug, Clone, PartialEq)]
enum Screen {
    #[default]
    Login,
    CharacterSelect,
    Loading,
    Game,
}

// ============================================================================
// Setup Systems / Sistemas de Configuración
// ============================================================================

/// Setup Bevy resources and entities
/// Configurar recursos y entidades Bevy
fn setup(mut commands: Commands) {
    tracing::info!("Setting up client...");

    // Add camera / Agregar cámara
    commands.spawn(Camera2dBundle::default());

    // Add background color / Agregar color de fondo
    commands.insert_resource(ClearColor(Color::rgb(0.1, 0.1, 0.15)));
}

// ============================================================================
// Update Systems / Sistemas de Actualización
// ============================================================================

/// Handle user input / Manejar entrada del usuario
fn handle_input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut game_state: ResMut<GameState>,
) {
    // Handle escape to quit / Manejar escape para salir
    if keyboard_input.just_pressed(KeyCode::Escape) {
        tracing::info!("Exit requested by user");
        std::process::exit(0);
    }

    // Handle login screen input / Manejar entrada de pantalla de login
    match game_state.screen {
        Screen::Login => {
            // Login input handling would go here
            // El manejo de entrada de login iría aquí
        }
        Screen::CharacterSelect => {
            // Character selection input handling
            // Manejo de entrada de selección de personaje
        }
        Screen::Game => {
            // Game input handling
            // Manejo de entrada del juego
        }
        _ => {}
    }
}

/// Update network connections / Actualizar conexiones de red
fn update_network(
    mut game_state: ResMut<GameState>,
    time: Res<Time>,
) {
    // Network update logic would go here
    // La lógica de actualización de red iría aquí

    // Update keep-alive / Actualizar mantener vivo
    game_state.last_keepalive += time.delta_seconds();
    if game_state.last_keepalive > 30.0 {
        // Send keep-alive packet
        // Enviar paquete de mantener vivo
        game_state.last_keepalive = 0.0;
    }
}

/// Render frame / Renderizar cuadro
fn render_frame(
    mut game_state: ResMut<GameState>,
) {
    // Rendering logic is handled by Bevy
    // La lógica de renderizado es manejada por Bevy
}

// ============================================================================
// Configuration / Configuración
// ============================================================================

/// Client configuration / Configuración del cliente
#[derive(Debug, Clone)]
struct ClientConfig {
    /// Server address / Dirección del servidor
    server: String,
    /// Window width / Ancho de ventana
    width: u32,
    /// Window height / Alto de ventana
    height: u32,
    /// Fullscreen mode / Modo pantalla completa
    fullscreen: bool,
}

/// Load client configuration from environment
/// Cargar configuración del cliente desde entorno
fn load_config() -> ClientConfig {
    // Parse resolution safely / Parsear resolución de forma segura
    let resolution = std::env::var("VALKRYN_RESOLUTION")
        .unwrap_or_else(|_| "1280x720".to_string());

    let (width, height) = resolution
        .split_once('x')
        .and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?)))
        .unwrap_or((1280, 720));

    ClientConfig {
        server: std::env::var("VALKRYN_SERVER")
            .unwrap_or_else(|_| "localhost:8080".to_string()),
        width,
        height,
        fullscreen: std::env::var("VALKRYN_FULLSCREEN")
            .ok()
            .map(|s| s == "true" || s == "1")
            .unwrap_or(false),
    }
}

// ============================================================================
// Logging Setup / Configuración de Logging
// ============================================================================

/// Initialize logging system / Inicializar sistema de logging
fn init_logging() {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Client logging initialized / Logging del cliente inicializado");
}

// ============================================================================
// Banner / Banner
// ============================================================================

/// Print client banner / Imprimir banner del cliente
fn print_banner() {
    println!();
    println!("╔═══════════════════════════════════════════════════════════════╗");
    println!("║                                                               ║");
    println!("║   V A L K R Y N   M M O R P G   C L I E N T                   ║");
    println!("║                                                               ║");
    println!("║   Version: {}                                                  ║", VERSION);
    println!("║   Engine: Bevy 0.13                                          ║");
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
        std::env::remove_var("VALKRYN_SERVER");
        std::env::remove_var("VALKRYN_RESOLUTION");
        std::env::remove_var("VALKRYN_FULLSCREEN");

        let config = load_config();

        assert_eq!(config.server, "localhost:8080");
        assert_eq!(config.width, 1280);
        assert_eq!(config.height, 720);
        assert!(!config.fullscreen);
    }

    #[test]
    fn test_load_custom_config() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("VALKRYN_SERVER", "192.168.1.100:9000");
        std::env::set_var("VALKRYN_RESOLUTION", "1920x1080");
        std::env::set_var("VALKRYN_FULLSCREEN", "true");

        let config = load_config();

        assert_eq!(config.server, "192.168.1.100:9000");
        assert_eq!(config.width, 1920);
        assert_eq!(config.height, 1080);
        assert!(config.fullscreen);

        // Clean up
        std::env::remove_var("VALKRYN_SERVER");
        std::env::remove_var("VALKRYN_RESOLUTION");
        std::env::remove_var("VALKRYN_FULLSCREEN");
    }

    #[test]
    fn test_game_state_default() {
        let state = GameState::default();
        assert_eq!(state.connection, ConnectionState::Disconnected);
        assert_eq!(state.screen, Screen::Login);
        assert!(state.player_entity.is_none());
    }
}