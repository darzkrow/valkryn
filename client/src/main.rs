//! Valkryn - Client
//! ==========================
//! Game client for the Valkryn project.
//! Cliente de juego para el proyecto Valkryn.
//!
//! This module handles:
//! - Valkryn rendering with Bevy 0.13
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
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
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
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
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
                })
                .disable::<bevy::log::LogPlugin>(),
        )
        // Add game state & login form resources / Agregar recursos de estado del juego y login
        .insert_resource(GameState {
            server_addr: config.server.clone(),
            ..default()
        })
        .init_resource::<LoginFormState>()
        // Add Valkryn rendering plugin / Agregar plugin de renderizado de Valkryn
        .add_plugins(valkryn_client::valkryn::ValkrynRenderPlugin)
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
            handle_login_typing,
            handle_ui_buttons,
            handle_input,
            update_network,
            sync_ui_state,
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
    /// Target server address / Dirección del servidor objetivo
    server_addr: String,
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

/// Active input field on login form / Campo activo en el formulario de login
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ActiveField {
    #[default]
    Username,
    Password,
}

/// Login form UI state / Estado del formulario de login
#[derive(Debug, Clone, Resource)]
struct LoginFormState {
    username: String,
    password: String,
    active_field: ActiveField,
    status_message: String,
    submit_requested: bool,
}

impl Default for LoginFormState {
    fn default() -> Self {
        Self {
            username: String::new(),
            password: String::new(),
            active_field: ActiveField::Username,
            status_message: "Enter your username and press Login (or Enter)".to_string(),
            submit_requested: false,
        }
    }
}

/// Root container marker for each client screen / Marcador de pantalla raíz
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum ScreenRoot {
    Login,
    Loading,
    CharacterSelect,
    Game,
}

/// Marker for dynamic UI text nodes / Marcador para textos dinámicos de la UI
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum UiTextRole {
    Username,
    Password,
    LoginStatus,
    CharSelectWelcome,
    GameHudInfo,
}

/// Marker for interactive UI buttons / Marcador para botones interactivos
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum UiButtonRole {
    UsernameField,
    PasswordField,
    LoginSubmit,
    EnterWorld,
}

// ============================================================================
// Setup Systems / Sistemas de Configuración
// ============================================================================

/// Helper to spawn a dark RPG card panel / Crea una tarjeta RPG oscura
fn spawn_card(
    parent: &mut ChildBuilder,
    screen: ScreenRoot,
    width: Val,
    visible: bool,
    children_fn: impl FnOnce(&mut ChildBuilder),
) {
    parent
        .spawn((
            ScreenRoot::clone(&screen),
            NodeBundle {
                style: Style {
                    display: if visible { Display::Flex } else { Display::None },
                    width,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    padding: UiRect::all(Val::Px(28.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                border_color: BorderColor(Color::rgb(0.78, 0.63, 0.29)),
                background_color: BackgroundColor(Color::rgb(0.11, 0.13, 0.19)),
                ..default()
            },
        ))
        .with_children(children_fn);
}

/// Helper to spawn a labeled text input button / Crea un campo de entrada de texto clickable
fn spawn_input_field(
    parent: &mut ChildBuilder,
    label: &str,
    placeholder: &str,
    button_role: UiButtonRole,
    text_role: UiTextRole,
    focused: bool,
) {
    parent.spawn(TextBundle::from_section(
        label,
        TextStyle {
            font_size: 14.0,
            color: Color::rgb(0.82, 0.85, 0.92),
            ..default()
        },
    ));

    let border = if focused {
        Color::rgb(0.92, 0.78, 0.42)
    } else {
        Color::rgb(0.32, 0.36, 0.46)
    };

    parent
        .spawn((
            button_role,
            ButtonBundle {
                style: Style {
                    width: Val::Percent(100.0),
                    height: Val::Px(42.0),
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                border_color: BorderColor(border),
                background_color: BackgroundColor(Color::rgb(0.07, 0.08, 0.12)),
                ..default()
            },
        ))
        .with_children(|field| {
            field.spawn((
                text_role,
                TextBundle::from_section(
                    placeholder,
                    TextStyle {
                        font_size: 16.0,
                        color: Color::rgb(0.95, 0.96, 0.98),
                        ..default()
                    },
                ),
            ));
        });
}

/// Setup Bevy resources and UI entities
/// Configurar recursos y entidades UI en Bevy
fn setup(mut commands: Commands, game_state: Res<GameState>) {
    tracing::info!("Setting up client for server {}...", game_state.server_addr);

    // Add camera / Agregar cámara
    commands.spawn(Camera2dBundle::default());

    // Add background color / Agregar color de fondo
    commands.insert_resource(ClearColor(Color::rgb(0.08, 0.09, 0.14)));

    let server_subtitle = format!("MMORPG Client v{} | Server: {}", VERSION, game_state.server_addr);
    let connecting_label = format!("Connecting to Valkryn Server ({})...", game_state.server_addr);

    commands
        .spawn(NodeBundle {
            style: Style {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            ..default()
        })
        .with_children(|root| {
            // 1. Login screen / Pantalla de login
            spawn_card(root, ScreenRoot::Login, Val::Px(440.0), true, |card| {
                card.spawn(TextBundle::from_section(
                    "VALKRYN",
                    TextStyle {
                        font_size: 36.0,
                        color: Color::rgb(0.92, 0.78, 0.42),
                        ..default()
                    },
                ));
                card.spawn(TextBundle::from_section(
                    server_subtitle,
                    TextStyle {
                        font_size: 14.0,
                        color: Color::rgb(0.62, 0.67, 0.76),
                        ..default()
                    },
                ));

                spawn_input_field(
                    card,
                    "Username / Usuario",
                    "_",
                    UiButtonRole::UsernameField,
                    UiTextRole::Username,
                    true,
                );
                spawn_input_field(
                    card,
                    "Password / Contrasena",
                    "Type password...",
                    UiButtonRole::PasswordField,
                    UiTextRole::Password,
                    false,
                );

                card.spawn((
                    UiTextRole::LoginStatus,
                    TextBundle::from_section(
                        "Enter your username and press Login (or Enter)",
                        TextStyle {
                            font_size: 14.0,
                            color: Color::rgb(0.95, 0.76, 0.35),
                            ..default()
                        },
                    ),
                ));

                card.spawn((
                    UiButtonRole::LoginSubmit,
                    ButtonBundle {
                        style: Style {
                            width: Val::Percent(100.0),
                            height: Val::Px(46.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            margin: UiRect::top(Val::Px(4.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            ..default()
                        },
                        border_color: BorderColor(Color::rgb(0.95, 0.82, 0.45)),
                        background_color: BackgroundColor(Color::rgb(0.64, 0.46, 0.14)),
                        ..default()
                    },
                ))
                .with_children(|btn| {
                    btn.spawn(TextBundle::from_section(
                        "Login / Iniciar Sesion",
                        TextStyle {
                            font_size: 18.0,
                            color: Color::rgb(0.98, 0.98, 0.96),
                            ..default()
                        },
                    ));
                });

                card.spawn(TextBundle::from_section(
                    "Tab: switch field | Enter: login | Esc: exit",
                    TextStyle {
                        font_size: 13.0,
                        color: Color::rgb(0.56, 0.61, 0.70),
                        ..default()
                    },
                ));
            });

            // 2. Loading screen / Pantalla de carga
            spawn_card(root, ScreenRoot::Loading, Val::Px(420.0), false, |card| {
                card.spawn(TextBundle::from_section(
                    connecting_label,
                    TextStyle {
                        font_size: 18.0,
                        color: Color::rgb(0.92, 0.78, 0.42),
                        ..default()
                    },
                ));
            });

            // 3. Character select screen / Pantalla de selección de personaje
            spawn_card(root, ScreenRoot::CharacterSelect, Val::Px(460.0), false, |card| {
                card.spawn(TextBundle::from_section(
                    "Character Selection / Seleccion de Personaje",
                    TextStyle {
                        font_size: 22.0,
                        color: Color::rgb(0.92, 0.78, 0.42),
                        ..default()
                    },
                ));
                card.spawn((
                    UiTextRole::CharSelectWelcome,
                    TextBundle::from_section(
                        "Welcome! Select your character:",
                        TextStyle {
                            font_size: 15.0,
                            color: Color::rgb(0.84, 0.87, 0.92),
                            ..default()
                        },
                    ),
                ));
                card.spawn(NodeBundle {
                    style: Style {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    border_color: BorderColor(Color::rgb(0.45, 0.52, 0.65)),
                    background_color: BackgroundColor(Color::rgb(0.08, 0.10, 0.15)),
                    ..default()
                })
                .with_children(|slot| {
                    slot.spawn(TextBundle::from_section(
                        "Aldric - Lv.1 Human Warrior",
                        TextStyle {
                            font_size: 17.0,
                            color: Color::rgb(0.95, 0.96, 0.98),
                            ..default()
                        },
                    ));
                });

                card.spawn((
                    UiButtonRole::EnterWorld,
                    ButtonBundle {
                        style: Style {
                            width: Val::Percent(100.0),
                            height: Val::Px(46.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            ..default()
                        },
                        border_color: BorderColor(Color::rgb(0.95, 0.82, 0.45)),
                        background_color: BackgroundColor(Color::rgb(0.22, 0.52, 0.34)),
                        ..default()
                    },
                ))
                .with_children(|btn| {
                    btn.spawn(TextBundle::from_section(
                        "Enter World / Entrar al Mundo",
                        TextStyle {
                            font_size: 18.0,
                            color: Color::rgb(0.98, 0.98, 0.96),
                            ..default()
                        },
                    ));
                });
            });

            // 4. In-game HUD overlay / Interfaz HUD en juego
            root.spawn((
                ScreenRoot::Game,
                NodeBundle {
                    style: Style {
                        display: Display::None,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::all(Val::Px(16.0)),
                        ..default()
                    },
                    ..default()
                },
            ))
            .with_children(|hud| {
                hud.spawn(NodeBundle {
                    style: Style {
                        padding: UiRect::all(Val::Px(14.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        align_self: AlignSelf::FlexStart,
                        ..default()
                    },
                    border_color: BorderColor(Color::rgb(0.78, 0.63, 0.29)),
                    background_color: BackgroundColor(Color::rgba(0.08, 0.10, 0.16, 0.90)),
                    ..default()
                })
                .with_children(|top_left| {
                    top_left.spawn((
                        UiTextRole::GameHudInfo,
                        TextBundle::from_section(
                            "Player HUD",
                            TextStyle {
                                font_size: 15.0,
                                color: Color::rgb(0.94, 0.95, 0.98),
                                ..default()
                            },
                        ),
                    ));
                });

                hud.spawn(NodeBundle {
                    style: Style {
                        padding: UiRect::all(Val::Px(10.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        align_self: AlignSelf::Center,
                        ..default()
                    },
                    border_color: BorderColor(Color::rgb(0.45, 0.50, 0.62)),
                    background_color: BackgroundColor(Color::rgba(0.08, 0.10, 0.16, 0.90)),
                    ..default()
                })
                .with_children(|bottom| {
                    bottom.spawn(TextBundle::from_section(
                        "[1-0] Skills  |  [B] Inventory  |  [J] Quests  |  [C] Character  |  [M] Minimap  |  [Esc] Exit",
                        TextStyle {
                            font_size: 14.0,
                            color: Color::rgb(0.84, 0.87, 0.92),
                            ..default()
                        },
                    ));
                });
            });
        });
}

// ============================================================================
// Update Systems / Sistemas de Actualización
// ============================================================================

/// Handle keyboard typing into active login field / Manejar escritura en formulario de login
fn handle_login_typing(
    mut char_events: EventReader<bevy::window::ReceivedCharacter>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut login_form: ResMut<LoginFormState>,
    game_state: Res<GameState>,
) {
    if game_state.screen != Screen::Login {
        char_events.clear();
        return;
    }

    if keyboard_input.just_pressed(KeyCode::Tab) {
        login_form.active_field = match login_form.active_field {
            ActiveField::Username => ActiveField::Password,
            ActiveField::Password => ActiveField::Username,
        };
    }

    if keyboard_input.just_pressed(KeyCode::Backspace) {
        match login_form.active_field {
            ActiveField::Username => {
                login_form.username.pop();
            }
            ActiveField::Password => {
                login_form.password.pop();
            }
        }
    }

    for ev in char_events.read() {
        for ch in ev.char.chars() {
            if ch.is_control() {
                continue;
            }
            match login_form.active_field {
                ActiveField::Username if login_form.username.chars().count() < 24 => {
                    login_form.username.push(ch);
                }
                ActiveField::Password if login_form.password.chars().count() < 32 => {
                    login_form.password.push(ch);
                }
                _ => {}
            }
        }
    }
}

/// Handle mouse clicks and hover states for UI buttons / Manejar botones interactivos de la UI
fn handle_ui_buttons(
    mut buttons: Query<(&Interaction, &UiButtonRole, &mut BackgroundColor, &mut BorderColor)>,
    mut login_form: ResMut<LoginFormState>,
    mut game_state: ResMut<GameState>,
) {
    for (interaction, role, mut bg, mut border) in &mut buttons {
        if *interaction == Interaction::Pressed {
            match role {
                UiButtonRole::UsernameField => login_form.active_field = ActiveField::Username,
                UiButtonRole::PasswordField => login_form.active_field = ActiveField::Password,
                UiButtonRole::LoginSubmit => login_form.submit_requested = true,
                UiButtonRole::EnterWorld => {
                    if game_state.screen == Screen::CharacterSelect {
                        game_state.connection = ConnectionState::Authenticated;
                        game_state.player_entity = Some(uuid::Uuid::new_v4());
                        game_state.screen = Screen::Game;
                    }
                }
            }
        }

        match role {
            UiButtonRole::UsernameField | UiButtonRole::PasswordField => {
                let is_focused = (*role == UiButtonRole::UsernameField
                    && login_form.active_field == ActiveField::Username)
                    || (*role == UiButtonRole::PasswordField
                        && login_form.active_field == ActiveField::Password);
                *bg = BackgroundColor(if *interaction == Interaction::Hovered {
                    Color::rgb(0.10, 0.12, 0.18)
                } else {
                    Color::rgb(0.07, 0.08, 0.12)
                });
                *border = BorderColor(if is_focused {
                    Color::rgb(0.92, 0.78, 0.42)
                } else {
                    Color::rgb(0.32, 0.36, 0.46)
                });
            }
            UiButtonRole::LoginSubmit => {
                *bg = BackgroundColor(match interaction {
                    Interaction::Pressed => Color::rgb(0.52, 0.36, 0.10),
                    Interaction::Hovered => Color::rgb(0.76, 0.56, 0.18),
                    Interaction::None => Color::rgb(0.64, 0.46, 0.14),
                });
            }
            UiButtonRole::EnterWorld => {
                *bg = BackgroundColor(match interaction {
                    Interaction::Pressed => Color::rgb(0.16, 0.40, 0.26),
                    Interaction::Hovered => Color::rgb(0.28, 0.64, 0.42),
                    Interaction::None => Color::rgb(0.22, 0.52, 0.34),
                });
            }
        }
    }
}

/// Handle user input / Manejar entrada del usuario
fn handle_input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut game_state: ResMut<GameState>,
    mut login_form: ResMut<LoginFormState>,
) {
    // Handle escape to quit / Manejar escape para salir
    if keyboard_input.just_pressed(KeyCode::Escape) {
        tracing::info!("Exit requested by user");
        std::process::exit(0);
    }

    // Handle screen transitions / Manejar transiciones de pantalla
    match game_state.screen {
        Screen::Login => {
            if keyboard_input.just_pressed(KeyCode::Enter) || login_form.submit_requested {
                login_form.submit_requested = false;
                let trimmed = login_form.username.trim().to_string();
                if trimmed.is_empty() {
                    login_form.status_message =
                        "Please enter a username / Ingresa un usuario".to_string();
                } else {
                    login_form.status_message = format!("Connecting as {}...", trimmed);
                    game_state.connection = ConnectionState::Connecting;
                    game_state.screen = Screen::Loading;
                }
            }
        }
        Screen::Loading => {
            if game_state.connection == ConnectionState::Connected {
                game_state.screen = Screen::CharacterSelect;
            }
        }
        Screen::CharacterSelect => {
            if keyboard_input.just_pressed(KeyCode::Enter) {
                game_state.connection = ConnectionState::Authenticated;
                game_state.player_entity = Some(uuid::Uuid::new_v4());
                game_state.screen = Screen::Game;
            }
        }
        Screen::Game => {
            if keyboard_input.just_pressed(KeyCode::Space) {
                if let Some(entity_id) = game_state.player_entity {
                    tracing::debug!("Active player entity: {}", entity_id);
                }
            }
        }
    }
}

/// Attempt a brief TCP handshake against the configured server address
fn try_tcp_connect(server_addr: &str) -> bool {
    let Ok(addrs) = server_addr.to_socket_addrs() else {
        return false;
    };
    let timeout = Duration::from_millis(500);
    for addr in addrs {
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return true;
        }
    }
    false
}

/// Update network connections / Actualizar conexiones de red
fn update_network(
    mut game_state: ResMut<GameState>,
    mut login_form: ResMut<LoginFormState>,
    time: Res<Time>,
) {
    if game_state.connection == ConnectionState::Connecting {
        tracing::info!("Connecting to server {}...", game_state.server_addr);
        if try_tcp_connect(&game_state.server_addr) {
            tracing::info!("Connected to Valkryn server at {}", game_state.server_addr);
            game_state.connection = ConnectionState::Connected;
            login_form.status_message = "Connected to server!".to_string();
        } else {
            tracing::warn!("Server unreachable at {}", game_state.server_addr);
            game_state.connection = ConnectionState::Disconnected;
            game_state.screen = Screen::Login;
            login_form.status_message =
                format!("Server unreachable at {}", game_state.server_addr);
        }
    }

    // Update keep-alive / Actualizar mantener vivo
    if matches!(
        game_state.connection,
        ConnectionState::Connected | ConnectionState::Authenticated
    ) {
        game_state.last_keepalive += time.delta_seconds();
        if game_state.last_keepalive > 30.0 {
            // Send keep-alive packet
            // Enviar paquete de mantener vivo
            game_state.last_keepalive = 0.0;
        }
    }
}

/// Synchronize UI screen visibility and dynamic texts / Sincronizar pantallas y textos de UI
fn sync_ui_state(
    game_state: Res<GameState>,
    login_form: Res<LoginFormState>,
    mut panels: Query<(&ScreenRoot, &mut Style)>,
    mut texts: Query<(&UiTextRole, &mut Text)>,
) {
    for (root, mut style) in &mut panels {
        let active = match (root, &game_state.screen) {
            (ScreenRoot::Login, Screen::Login)
            | (ScreenRoot::Loading, Screen::Loading)
            | (ScreenRoot::CharacterSelect, Screen::CharacterSelect)
            | (ScreenRoot::Game, Screen::Game) => true,
            _ => false,
        };
        style.display = if active { Display::Flex } else { Display::None };
    }

    for (role, mut text) in &mut texts {
        let Some(section) = text.sections.first_mut() else {
            continue;
        };
        section.value = match role {
            UiTextRole::Username => {
                let focused = login_form.active_field == ActiveField::Username;
                if login_form.username.is_empty() && !focused {
                    "Type username...".to_string()
                } else if focused {
                    format!("{}_", login_form.username)
                } else {
                    login_form.username.clone()
                }
            }
            UiTextRole::Password => {
                let focused = login_form.active_field == ActiveField::Password;
                let masked = "*".repeat(login_form.password.chars().count());
                if masked.is_empty() && !focused {
                    "Type password...".to_string()
                } else if focused {
                    format!("{}_", masked)
                } else {
                    masked
                }
            }
            UiTextRole::LoginStatus => login_form.status_message.clone(),
            UiTextRole::CharSelectWelcome => {
                format!("Welcome, {}! Select your character:", login_form.username.trim())
            }
            UiTextRole::GameHudInfo => {
                let name = if login_form.username.trim().is_empty() {
                    "Adventurer"
                } else {
                    login_form.username.trim()
                };
                let entity = game_state
                    .player_entity
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "none".to_string());
                format!(
                    "Player: {}  |  HP: 100/100  |  MP: 100/100\nServer: {} ({:?})\nEntity: {}",
                    name, game_state.server_addr, game_state.connection, entity
                )
            }
        };
    }
}

/// Render frame / Renderizar cuadro
fn render_frame(game_state: Res<GameState>) {
    tracing::trace!(
        screen = ?game_state.screen,
        connection = ?game_state.connection,
        player = ?game_state.player_entity,
        "Rendering frame"
    );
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

    #[test]
    fn test_login_ui_spawns_and_validates() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<GameState>()
            .init_resource::<LoginFormState>()
            .add_systems(Startup, setup);

        app.update();

        let mut query = app.world.query::<(&ScreenRoot, &Style)>();
        let panels: Vec<(ScreenRoot, Display)> =
            query.iter(&app.world).map(|(r, s)| (*r, s.display)).collect();
        assert_eq!(panels.len(), 4);
        assert!(panels.contains(&(ScreenRoot::Login, Display::Flex)));
        assert!(panels.contains(&(ScreenRoot::Loading, Display::None)));
        assert!(panels.contains(&(ScreenRoot::CharacterSelect, Display::None)));
        assert!(panels.contains(&(ScreenRoot::Game, Display::None)));
    }
}