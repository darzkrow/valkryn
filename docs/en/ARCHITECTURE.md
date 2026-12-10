# Valkryn — System Architecture

[Español (ES)](../es/ARQUITECTURA.md) | [Back to README](../../README.md)

## Overview

**Valkryn** is structured as a three-crate Rust workspace separating authoritative server logic, Bevy-powered client presentation, and deterministic shared domain rules:

| Crate | Package Name | Purpose |
|---|---|---|
| `shared/` | `valkryn-shared` | Core IDs, coordinates, network protocol/framing, character/item/inventory/combat/quest/NPC/chat/guild/world systems |
| `server/` | `valkryn-server` | Authoritative Tokio TCP/WebSocket server, SQLx PostgreSQL pooling, repositories, bcrypt + TOTP 2FA auth, TLS 1.3 & anti-cheat security |
| `client/` | `valkryn-client` | Bevy 0.13 ECS game client, 2:1 isometric renderer, network client + prediction/interpolation, spatial audio (`rodio`), HUD & localized UI |

## High-Level Architecture

```mermaid
graph TB
    subgraph "Client Layer (valkryn-client)"
        UI[UI System & HUD]
        RENDER[Isometric Renderer]
        AUDIO[Audio Engine - rodio]
        INPUT[Input & Shortcuts]
        NETC[NetworkClient + Prediction]
    end

    subgraph "Server Layer (valkryn-server)"
        NETS[NetworkServer TCP / WS]
        SEC[Security: TLS 1.3 / Rate Limit / Anti-Cheat]
        AUTH[AuthService: bcrypt + TOTP 2FA]
        DELTA[DeltaTracker 20Hz & MovementValidator]
        REPO[CharacterRepository]
        DB[(PostgreSQL 16 - Docker)]
    end

    subgraph "Shared Core (valkryn-shared)"
        CHAR[Character & Equipment]
        INV[Inventory & Items]
        COMBAT[Combat & Respawn]
        QUEST[Quest System]
        NPC[NPC AI & Dialogue/Shop]
        CHAT[Chat & Friends]
        GUILD[Guilds & Guild Bank]
        WORLD[World, Chunks & A* Pathfinding]
        NET[Packet Protocol 0x01-0xFF & Framing]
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

## Module Map

### `valkryn-shared` (`shared/src/`)
- `types.rs`: Strong UUID newtypes (`EntityId`, `CharacterId`, `AccountId`, `ClientId`, `ZoneId`, `ItemDefinitionId`, `ItemInstanceId`, `QuestId`, `NpcId`, `GuildId`, `SessionToken`), `Position2D`, `Position3D`, `ScreenPosition`, `Race`, `Class`, `EquipmentSlot`, `ItemQuality`, `ItemType`, `TerrainType`, `ZoneType`, `NpcType`, `AIState`, `ChatChannel`, `CharacterState`, `Attributes`, `DerivedStats`.
- `errors.rs`: Typed `thiserror` enums (`NetworkError`, `GameError`, `DatabaseError`, `AuthError`, `CombatError`, `ValidationError`).
- `network.rs` & `serialization.rs`: Packet envelope (`Packet`, `opcode`, `PacketPayload`, `DisconnectReason`), `bincode` binary serialization, JSON helpers, and 4-byte length-prefixed framing (`encode_frame`, `decode_frame`, `read_packet`, `write_packet`).
- `character.rs`, `items.rs`, `inventory.rs`, `combat.rs`, `quests.rs`, `npc.rs`, `chat.rs`, `guild.rs`, `world.rs`.
- `utils.rs` & `panic_handler.rs`: Validation helpers, constants, custom panic hook, and graceful Ctrl+C shutdown utilities.

### `valkryn-server` (`server/src/`)
- `database.rs`: SQLx `PgPool` configuration, pool statistics, transaction helper, and `DatabaseHealth`.
- `character_repository.rs`: Transactional persistence of characters, 20-slot inventories, and 10-slot equipment.
- `auth.rs`: Account registration (`bcrypt` cost 12), 24h `SessionStore`, 5-failure/15m `LockoutTracker`, TOTP 2FA (`totp-rs`), and 8-character slot limits.
- `network/`: `NetworkServer` (TCP + WebSocket), `DeltaTracker` (20 Hz), `MovementValidator` (terrain-aware anti-speed-hack).
- `security.rs`: TLS 1.3 `rustls::ServerConfig` builder, SQL/command injection `InputSanitizer`, `AntiCheatSystem`, and 100 req/s `NetworkRateLimiter`.
- `bin/run_migrations.rs`: CLI migration runner with SHA-256 checksums.

### `valkryn-client` (`client/src/`)
- `isometric/`: 2:1 coordinate projection (`coords.rs`), Z-ordering (`z_order.rs`), 80×60 viewport culling & Bevy `IsometricRenderPlugin` (`pipeline.rs`), multi-layer `ParallaxBackground` (`parallax.rs`).
- `network/`: `NetworkClient` (TCP/WS + 30s Keep-Alive), `MovementPredictor`, `EntityInterpolator`.
- `combat.rs`: `FloatingDamageNumber` & `DamageVisualizationPlugin` (1.5s display + `CRIT` indicator).
- `quest_ui.rs`: `QuestJournalState` toggled via `J`.
- `audio.rs`: `AudioEngine` & `AudioSystemPlugin` (OGG/WAV/MP3, crossfades, 3D spatial panning, JSON volumes).
- `ui.rs`: `GameUiPlugin` (HUD bars, 10-slot skill bar `1`–`0`, inventory `B`, minimap `M`, character sheet `C`, notifications, targeting reticle, aspect-ratio viewport, EN/ES localization).
