# Valkryn — Isometric MMORPG

[English](#english) | [Español](#espa%C3%B1ol)

---

## English

### Overview

**Valkryn** is a classic 2.5D isometric MMORPG built in **Rust**. It features an authoritative async game server (**Tokio** + **PostgreSQL/SQLx**), a **Bevy 0.13** ECS client with a 2:1 isometric rendering pipeline, binary TCP & WebSocket networking, real-time combat, quests, NPC AI, guild management, spatial audio, and localized UI (English / Spanish).

### Documentation Index (English)

| Guide | Description |
|---|---|
| [Architecture](docs/en/ARCHITECTURE.md) | Three-crate workspace (`valkryn-shared`, `valkryn-server`, `valkryn-client`) and module map |
| [Gameplay Systems](docs/en/GAMEPLAY_SYSTEMS.md) | Isometric engine, characters, inventory, combat, quests, NPCs/AI, chat, guilds, world, audio & UI |
| [Network Protocol](docs/en/NETWORK_PROTOCOL.md) | TCP/WebSocket framing, opcodes `0x01`–`0xFF`, 20 Hz delta sync, prediction & anti-speed-hack |
| [Database & Docker](docs/en/DATABASE_AND_DOCKER.md) | Docker Compose (`valkryn-postgres`), PostgreSQL 16 schema, and `run-migrations` CLI |
| [Security](docs/en/SECURITY.md) | TLS 1.3, bcrypt cost 12, 24h sessions, lockout, TOTP 2FA, sanitization & rate limiting |
| [Development & Testing](docs/en/DEVELOPMENT_AND_TESTING.md) | Build/run instructions, all 14 property-based tests, E2E, and 10,000-entity load tests |
| [Changelog](CHANGELOG.md) | Release notes |

### Technology Stack

| Component | Technology |
|---|---|
| Language | Rust (Edition 2021, `rustc 1.76+`) |
| Client Engine | Bevy `0.13` (WGPU / Vulkan / DX12 / Metal) |
| Server Runtime | Tokio (TCP + `tokio-tungstenite` WebSocket) |
| Database | PostgreSQL 16 (Docker) + SQLx `0.8` |
| Serialization | `serde` + `bincode` `1.3` + `serde_json` |
| Audio | `rodio` `0.19` (OGG, WAV, MP3, spatial panning) |
| Security | `rustls` (TLS 1.3), `bcrypt` (cost 12), `totp-rs` (2FA) |

### Project Structure

```text
valkryn/
├── Cargo.toml                 # Workspace root (resolver = "2")
├── docker-compose.yml         # valkryn-postgres & valkryn-server services
├── .env.example               # VALKRYN_* environment template
├── docs/
│   ├── en/                    # Full English documentation
│   └── es/                    # Documentación completa en Español
├── shared/                    # valkryn-shared crate
│   └── src/                   # types, network, character, items, inventory, combat, quests, npc, chat, guild, world
├── server/                    # valkryn-server crate
│   ├── Dockerfile
│   ├── migrations/            # 0001_initial_schema.sql & migration guides
│   ├── src/                   # auth, character_repository, database, network, security, bin/run_migrations
│   └── tests/                 # load_test.rs (10,000-entity & concurrent TCP burst)
└── client/                    # valkryn-client crate
    ├── src/                   # isometric, network, combat, quest_ui, audio, ui, main.rs
    └── tests/                 # network_integration.rs, e2e_gameplay.rs
```

### Quick Start (Docker + Cargo)

```bash
# 1. Start PostgreSQL 16 in Docker
docker compose up -d postgres

# 2. Apply database migrations
cargo run -p valkryn-server --bin run-migrations -- apply

# 3. Run the entire test suite (unit, 14 properties, E2E, live DB, 10k load)
cargo test --workspace

# 4. Run the server and client
cargo run -p valkryn-server
cargo run -p valkryn-client
```

### Environment Variables

| Variable | Default | Description |
|---|---|---|
| `VALKRYN_DB_URL` | `postgres://valkryn:valkryn_dev@localhost:5432/valkryn` | PostgreSQL connection URL |
| `VALKRYN_DB_MAX_CONNECTIONS` | `20` | SQLx connection pool max size |
| `VALKRYN_DB_TIMEOUT` | `10` | Connection acquire timeout (seconds) |
| `VALKRYN_PORT` | `8080` | TCP server port |
| `VALKRYN_WS_PORT` | `8081` | WebSocket server port |
| `VALKRYN_LOG_LEVEL` | `info` | Tracing log filter |
| `VALKRYN_SERVER` | `localhost:8080` | Client target server address |
| `VALKRYN_RESOLUTION` | `1280x720` | Client window resolution |
| `VALKRYN_FULLSCREEN` | `false` | Borderless fullscreen mode |

---

## Español

### Descripción General

**Valkryn** es un MMORPG isométrico clásico 2.5D desarrollado en **Rust**. Cuenta con un servidor autoritativo asíncrono (**Tokio** + **PostgreSQL/SQLx**), un cliente ECS con **Bevy 0.13** y proyección isométrica 2:1, red binaria TCP y WebSocket, combate en tiempo real, misiones, IA de NPCs, sistema de clanes, audio espacial e interfaz localizada (Inglés / Español).

### Índice de Documentación (Español)

| Guía | Descripción |
|---|---|
| [Arquitectura](docs/es/ARQUITECTURA.md) | Workspace de tres crates (`valkryn-shared`, `valkryn-server`, `valkryn-client`) y mapa de módulos |
| [Sistemas de Juego](docs/es/SISTEMAS_DE_JUEGO.md) | Motor isométrico, personajes, inventario, combate, misiones, NPCs/IA, chat, clanes, mundo, audio y UI |
| [Protocolo de Red](docs/es/PROTOCOLO_DE_RED.md) | Entramado TCP/WebSocket, opcodes `0x01`–`0xFF`, delta sync 20 Hz, predicción y anti-speed-hack |
| [Base de Datos y Docker](docs/es/BASE_DE_DATOS_Y_DOCKER.md) | Docker Compose (`valkryn-postgres`), esquema PostgreSQL 16 y herramienta `run-migrations` |
| [Seguridad](docs/es/SEGURIDAD.md) | TLS 1.3, bcrypt costo 12, sesiones 24h, bloqueo, 2FA TOTP, sanitización y límite de tasa |
| [Desarrollo y Pruebas](docs/es/DESARROLLO_Y_PRUEBAS.md) | Compilación, ejecución, las 14 pruebas de propiedades, E2E y carga de 10,000 entidades |
| [Registro de Cambios](CHANGELOG.md) | Notas de versión |

### Stack Tecnológico

| Componente | Tecnología |
|---|---|
| Lenguaje | Rust (Edición 2021, `rustc 1.76+`) |
| Motor del Cliente | Bevy `0.13` (WGPU / Vulkan / DX12 / Metal) |
| Runtime del Servidor | Tokio (TCP + WebSocket con `tokio-tungstenite`) |
| Base de Datos | PostgreSQL 16 (Docker) + SQLx `0.8` |
| Serialización | `serde` + `bincode` `1.3` + `serde_json` |
| Audio | `rodio` `0.19` (OGG, WAV, MP3, paneo espacial) |
| Seguridad | `rustls` (TLS 1.3), `bcrypt` (costo 12), `totp-rs` (2FA) |

### Inicio Rápido (Docker + Cargo)

```bash
# 1. Levantar PostgreSQL 16 con Docker
docker compose up -d postgres

# 2. Aplicar las migraciones de base de datos
cargo run -p valkryn-server --bin run-migrations -- apply

# 3. Ejecutar toda la suite de pruebas (unitarias, 14 propiedades, E2E, BD en vivo y carga 10k)
cargo test --workspace

# 4. Ejecutar servidor y cliente
cargo run -p valkryn-server
cargo run -p valkryn-client
```

### Variables de Entorno

| Variable | Valor por Defecto | Descripción |
|---|---|---|
| `VALKRYN_DB_URL` | `postgres://valkryn:valkryn_dev@localhost:5432/valkryn` | URL de conexión PostgreSQL |
| `VALKRYN_DB_MAX_CONNECTIONS` | `20` | Tamaño máximo del pool SQLx |
| `VALKRYN_DB_TIMEOUT` | `10` | Tiempo límite de conexión (segundos) |
| `VALKRYN_PORT` | `8080` | Puerto TCP del servidor |
| `VALKRYN_WS_PORT` | `8081` | Puerto WebSocket del servidor |
| `VALKRYN_LOG_LEVEL` | `info` | Nivel de registro (`tracing`) |
| `VALKRYN_SERVER` | `localhost:8080` | Dirección del servidor para el cliente |
| `VALKRYN_RESOLUTION` | `1280x720` | Resolución de ventana del cliente |
| `VALKRYN_FULLSCREEN` | `false` | Modo pantalla completa sin bordes |

---

## License / Licencia

MIT License — See [LICENSE](LICENSE).
