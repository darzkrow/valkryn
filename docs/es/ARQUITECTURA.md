# Valkryn — Arquitectura del Sistema

[English (EN)](../en/ARCHITECTURE.md) | [Volver al README](../../README.md)

## Descripción General

**Valkryn** está organizado como un workspace Rust de tres crates que separa la lógica autoritativa del servidor, la presentación del cliente con Bevy y las reglas deterministas compartidas del juego:

| Crate | Paquete | Propósito |
|---|---|---|
| `shared/` | `valkryn-shared` | IDs centrales, coordenadas, protocolo de red/framing y sistemas de personaje, ítems, inventario, combate, misiones, NPCs, chat, clanes y mundo |
| `server/` | `valkryn-server` | Servidor autoritativo Tokio TCP/WebSocket, pool PostgreSQL con SQLx, repositorios, autenticación bcrypt + 2FA TOTP, seguridad TLS 1.3 y anti-cheat |
| `client/` | `valkryn-client` | Cliente ECS con Bevy 0.13, renderizador isométrico 2:1, cliente de red con predicción/interpolación, audio espacial (`rodio`), HUD e interfaz localizada |

## Arquitectura de Alto Nivel

```mermaid
graph TB
    subgraph "Capa Cliente (valkryn-client)"
        UI[Sistema UI y HUD]
        RENDER[Renderizador Isométrico]
        AUDIO[Motor de Audio - rodio]
        INPUT[Entrada y Atajos]
        NETC[NetworkClient + Predicción]
    end

    subgraph "Capa Servidor (valkryn-server)"
        NETS[NetworkServer TCP / WS]
        SEC[Seguridad: TLS 1.3 / Rate Limit / Anti-Cheat]
        AUTH[AuthService: bcrypt + 2FA TOTP]
        DELTA[DeltaTracker 20Hz y MovementValidator]
        REPO[CharacterRepository]
        DB[(PostgreSQL 16 - Docker)]
    end

    subgraph "Núcleo Compartido (valkryn-shared)"
        CHAR[Personaje y Equipamiento]
        INV[Inventario e Ítems]
        COMBAT[Combate y Respawn]
        QUEST[Sistema de Misiones]
        NPC[IA de NPCs, Diálogos y Tiendas]
        CHAT[Chat y Amigos]
        GUILD[Clanes y Banco de Clan]
        WORLD[Mundo, Chunks y Pathfinding A*]
        NET[Protocolo 0x01-0xFF y Framing]
    end

    UI --> RENDER
    INPUT --> NETC
    NETC <--> NETS
    NETS --> SEC
    NETS --> DELTA
    AUTH --> DB
    REPO --> DB
    NETC --> NET
    NETS --> NET
    DELTA --> WORLD
    REPO --> CHAR
    CHAR --> INV
    COMBAT --> CHAR
    QUEST --> INV
    NPC --> QUEST
    CHAT --> NET
    GUILD --> INV
```

## Mapa de Módulos

### `valkryn-shared` (`shared/src/`)
- `types.rs`: Identificadores UUID (`EntityId`, `CharacterId`, `AccountId`, `ClientId`, `ZoneId`, `ItemDefinitionId`, `ItemInstanceId`, `QuestId`, `NpcId`, `GuildId`, `SessionToken`), posiciones (`Position2D`, `Position3D`, `ScreenPosition`), enums de juego y estadísticas (`Attributes`, `DerivedStats`).
- `errors.rs`: Tipos de error con `thiserror` (`NetworkError`, `GameError`, `DatabaseError`, `AuthError`, `CombatError`, `ValidationError`).
- `network.rs` y `serialization.rs`: Sobres `Packet`, opcodes `0x01`–`0xFF`, `DisconnectReason`, serialización binaria `bincode`, JSON y framing de 4 bytes (`encode_frame`, `decode_frame`, `read_packet`, `write_packet`).
- `character.rs`, `items.rs`, `inventory.rs`, `combat.rs`, `quests.rs`, `npc.rs`, `chat.rs`, `guild.rs`, `world.rs`.
- `utils.rs` y `panic_handler.rs`: Validación de entradas, constantes de balanceo, manejador de pánicos y cierre elegante ante Ctrl+C.

### `valkryn-server` (`server/src/`)
- `database.rs`: Pool `sqlx::PgPool`, estadísticas del pool, helper transaccional y `DatabaseHealth`.
- `character_repository.rs`: Persistencia transaccional de personajes, 20 ranuras de inventario y 10 ranuras de equipamiento.
- `auth.rs`: Registro de cuentas (`bcrypt` costo 12), sesiones de 24h (`SessionStore`), bloqueo por 5 fallos/15m (`LockoutTracker`), 2FA TOTP (`totp-rs`) y límite de 8 personajes por cuenta.
- `network/`: `NetworkServer` (TCP + WebSocket), `DeltaTracker` (20 Hz) y `MovementValidator` (detección de speed-hack por tipo de terreno).
- `security.rs`: Configuración TLS 1.3 (`rustls`), sanitizador de inyección SQL/comandos (`InputSanitizer`), `AntiCheatSystem` y limitador de tasa de 100 req/s (`NetworkRateLimiter`).
- `bin/run_migrations.rs`: Herramienta CLI de migraciones con checksums SHA-256.

### `valkryn-client` (`client/src/`)
- `isometric/`: Proyección 2:1 (`coords.rs`), ordenamiento Z (`z_order.rs`), viewport culling 80×60 e `IsometricRenderPlugin` (`pipeline.rs`), capas parallax (`parallax.rs`).
- `network/`: `NetworkClient` (TCP/WS + Keep-Alive 30s), `MovementPredictor`, `EntityInterpolator`.
- `combat.rs`: `FloatingDamageNumber` y `DamageVisualizationPlugin` (1.5s + indicador `CRIT`).
- `quest_ui.rs`: `QuestJournalState` activado con la tecla `J`.
- `audio.rs`: `AudioEngine` y `AudioSystemPlugin` (OGG/WAV/MP3, crossfade, paneo espacial 3D, volúmenes en JSON).
- `ui.rs`: `GameUiPlugin` (barras HUD, barra de 10 habilidades `1`–`0`, inventario `B`, minimapa `M`, hoja de personaje `C`, notificaciones 5s, retícula de objetivo, escalado de aspecto y localización EN/ES).
