# Valkryn — Database & Docker Guide

[Español (ES)](../es/BASE_DE_DATOS_Y_DOCKER.md) | [Back to README](../../README.md)

## Docker Compose Setup (`docker-compose.yml`)

Valkryn ships with a ready-to-run PostgreSQL 16 service (`valkryn-postgres`) and an optional containerized server profile (`valkryn-server` via `server/Dockerfile`).

### Start PostgreSQL (Recommended for Local Development)

```bash
docker compose up -d postgres
docker compose ps
```

Default local connection string (`.env.example`):

```env
VALKRYN_DB_URL=postgres://valkryn:valkryn_dev@localhost:5432/valkryn
```

### Build & Run Full Stack in Docker (`app` Profile)

```bash
docker compose --profile app up -d --build
```

### Apply Database Migrations (`server/src/bin/run_migrations.rs`)

```bash
# Apply pending migrations
cargo run -p valkryn-server --bin run-migrations -- apply

# Inspect migration status
cargo run -p valkryn-server --bin run-migrations -- status

# Create a new SQL migration
cargo run -p valkryn-server --bin run-migrations -- create "add_feature"
```

## PostgreSQL Schema (`server/migrations/0001_initial_schema.sql`)

| Table | Purpose |
|---|---|
| `accounts` | Usernames, bcrypt hashes (cost 12), TOTP secrets, lockout & deletion timestamps |
| `characters` | Race, class, level, XP, 6 attributes, derived stats, 3D position, gold, online/dead flags |
| `inventory_slots` | 20-slot inventory (`slot_index 0..19`), quantities, durability, JSONB enchantments |
| `equipment_slots` | 10 named slots (`head`, `chest`, `legs`, `feet`, `hands`, `main_hand`, `off_hand`, `ring_left`, `ring_right`, `amulet`) |
| `quest_progress` | Accepted/completed/abandoned state and JSONB objective progress |
| `character_skills` | Learned skills, levels, and last-used cooldown timestamps |
| `friends` | Bidirectional/directed friend & block lists |
| `guilds`, `guild_members`, `guild_bank` | Guild metadata, rank constraints, and 100-slot guild bank |
| `chat_log`, `audit_log` | Filtered chat logs and security/compliance audit trails |

## Connection Pooling & Repositories
- `DatabasePool` (`server/src/database.rs`) wraps `sqlx::PgPool` with configurable max connections (`VALKRYN_DB_MAX_CONNECTIONS`, default `20`) and acquire timeouts (`VALKRYN_DB_TIMEOUT`, default `10s`).
- `DatabaseHealth::check(&pool)` reports connectivity, idle/active pool stats, and response latency.
- `CharacterRepository` (`server/src/character_repository.rs`) persists characters, inventory slots, and equipment atomically in SQL transactions on level-ups, trades, quest completions, and disconnects.
