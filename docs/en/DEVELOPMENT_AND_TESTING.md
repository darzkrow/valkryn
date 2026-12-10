# Valkryn — Development & Testing Guide

[Español (ES)](../es/DESARROLLO_Y_PRUEBAS.md) | [Back to README](../../README.md)

## Prerequisites
- **Rust** 1.76+ (tested with `rustc 1.100.1` and `cargo 1.100.1`)
- **Docker & Docker Compose** (for PostgreSQL 16)
- **Windows / Linux / macOS** GPU drivers (Vulkan / DX12 / Metal / OpenGL for the Bevy 0.13 client)

## Common Commands

```bash
# Start PostgreSQL in Docker
docker compose up -d postgres

# Apply SQL migrations
cargo run -p valkryn-server --bin run-migrations -- apply

# Build entire workspace
cargo build --workspace

# Run server and client
cargo run -p valkryn-server
cargo run -p valkryn-client

# Run all unit, property, E2E, DB, and load tests
cargo test --workspace
```

> **Windows PowerShell note**: If `cargo` is not on your default shell `PATH`, add `$env:USERPROFILE\.cargo\bin`:
> ```powershell
> $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
> ```

## Test Suite Overview (104+ Tests)

### 1. Property-Based Tests (`proptest` — All 14 Correctness Properties)
| Property | Module | Description |
|---|---|---|
| Property 1 | `valkryn-client::isometric::coords` | 2:1 isometric grid ↔ screen round-trip across all 3 tile sizes |
| Property 2 | `valkryn-client::isometric::z_order` | Monotonic depth sorting (`y + z_offset`) |
| Property 3 | `valkryn-shared::character` | Starting attributes sum to 100, each within `[5, 50]` |
| Property 4 | `valkryn-shared::character` | Derived Health/Mana/Stamina = CON/INT/DEX × 10 |
| Property 5 | `valkryn-shared::combat` | Melee damage within `[1, attack * 1.1 * (2 if crit)]` |
| Property 6 | `valkryn-shared::inventory` | 20-slot capacity invariant on item additions |
| Property 7 | `valkryn-shared::inventory` | Stack merging capped at `stack_size` with overflow preserved |
| Property 8 | `valkryn-shared::quests` | Quest objective progress never exceeds required count |
| Property 9 | `valkryn-server::auth` | 24-hour session validity and non-reusability after expiry |
| Property 10 | `valkryn-shared::chat` | >5 messages in 10s triggers 30s mute and rejects spam |
| Property 11 | `valkryn-server::character_repository` | Immediate PostgreSQL persistence round-trip for character state |
| Property 12 | `valkryn-shared::character` | Immediate derived stat update on equip/unequip |
| Property 13 | `valkryn-shared::combat` | Death at 0 HP and 30s respawn at nearest safe location |
| Property 14 | `valkryn-shared::serialization` | Binary `Position2D`/`Position3D` serialization round-trip |

### 2. Integration & Load Tests
- `client/tests/network_integration.rs`: Live TCP & WebSocket client/server round-trips, Keep-Alive `0xF0`, zone broadcast, and server-initiated disconnect.
- `client/tests/e2e_gameplay.rs`: Full end-to-end gameplay pipeline across auth/character, prediction, combat, quests, merchant, guilds, chat, and world pathfinding.
- `server/tests/load_test.rs`: 10,000-entity simulation across `DeltaTracker`, `MovementValidator`, `NetworkRateLimiter`, and `SessionStore`, plus 64 concurrent live TCP echo connections.
- `server/src/auth.rs` & `server/src/character_repository.rs`: Live Docker PostgreSQL integration tests (automatically skipped if PostgreSQL is unreachable on `localhost:5432`).
