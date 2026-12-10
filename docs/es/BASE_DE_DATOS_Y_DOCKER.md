# Valkryn — Base de Datos y Docker

[English (EN)](../en/DATABASE_AND_DOCKER.md) | [Volver al README](../../README.md)

## Configuración con Docker Compose (`docker-compose.yml`)

Valkryn incluye un servicio listo para usar de PostgreSQL 16 (`valkryn-postgres`) y un perfil opcional para ejecutar el servidor en contenedor (`valkryn-server` mediante `server/Dockerfile`).

### Iniciar PostgreSQL (Recomendado para Desarrollo Local)

```bash
docker compose up -d postgres
docker compose ps
```

Cadena de conexión local por defecto (`.env.example`):

```env
VALKRYN_DB_URL=postgres://valkryn:valkryn_dev@localhost:5432/valkryn
```

### Construir y Ejecutar Todo en Docker (Perfil `app`)

```bash
docker compose --profile app up -d --build
```

### Aplicar Migraciones de Base de Datos (`server/src/bin/run_migrations.rs`)

```bash
# Aplicar migraciones pendientes
cargo run -p valkryn-server --bin run-migrations -- apply

# Consultar estado de migraciones
cargo run -p valkryn-server --bin run-migrations -- status

# Crear una nueva migración SQL
cargo run -p valkryn-server --bin run-migrations -- create "add_feature"
```

## Esquema PostgreSQL (`server/migrations/0001_initial_schema.sql`)

| Tabla | Propósito |
|---|---|
| `accounts` | Usuarios, hashes bcrypt (costo 12), secretos TOTP, bloqueo y fechas de borrado |
| `characters` | Raza, clase, nivel, XP, 6 atributos, estadísticas derivadas, posición 3D, oro, estado online/muerto |
| `inventory_slots` | Inventario de 20 ranuras (`slot_index 0..19`), cantidades, durabilidad y encantamientos JSONB |
| `equipment_slots` | 10 ranuras de equipamiento (`head`, `chest`, `legs`, `feet`, `hands`, `main_hand`, `off_hand`, `ring_left`, `ring_right`, `amulet`) |
| `quest_progress` | Estado de misiones aceptadas/completadas/abandonadas y progreso de objetivos en JSONB |
| `character_skills` | Habilidades aprendidas, nivel y marcas temporales de enfriamiento |
| `friends` | Lista de amigos y usuarios bloqueados |
| `guilds`, `guild_members`, `guild_bank` | Información de clanes, rangos y banco de 100 ranuras |
| `chat_log`, `audit_log` | Historial de chat filtrado y registro de auditoría/seguridad |

## Pool de Conexiones y Repositorios
- `DatabasePool` (`server/src/database.rs`) encapsula `sqlx::PgPool` con máximo de conexiones configurable (`VALKRYN_DB_MAX_CONNECTIONS`, por defecto `20`) y timeouts (`VALKRYN_DB_TIMEOUT`, por defecto `10s`).
- `DatabaseHealth::check(&pool)` reporta conectividad, conexiones activas/disponibles y latencia de respuesta.
- `CharacterRepository` (`server/src/character_repository.rs`) guarda personajes, ranuras de inventario y equipamiento de forma atómica mediante transacciones SQL.
