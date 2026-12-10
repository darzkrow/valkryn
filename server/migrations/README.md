# Database Migrations

This directory contains database migration scripts for the Valkryn MMORPG server.

## Overview

The migrations follow a timestamp-based versioning system (YYYYMMDDHHMMSS_name.sql) and are applied in numerical order.

## Database Schema

The schema supports all game features including:
- User accounts with authentication
- Character data and progression
- Inventory and equipment
- Quests and skills
- Guilds and social features
- Chat logs and audit trails

## Quick Start

### 1. Install PostgreSQL

```bash
# Ubuntu/Debian
sudo apt-get install postgresql postgresql-contrib

# macOS
brew install postgresql

# Windows
# Download from https://www.postgresql.org/download/windows/
```

### 2. Create Database

```bash
# Create user and database
sudo -u postgres psql -c "CREATE USER valkryn WITH PASSWORD 'valkryn_dev';"
sudo -u postgres psql -c "CREATE DATABASE valkryn OWNER valkryn;"
sudo -u postgres psql -c "CREATE DATABASE valkryn_test OWNER valkryn;"
```

### 3. Apply Migrations

#### Using Shell Script (Recommended for development):

```bash
cd server/migrations

# Development database
chmod +x run_migrations.sh
./run_migrations.sh dev

# Test database
./run_migrations.sh test

# Production database (requires VALKRYN_DB_URL env variable)
VALKRYN_DB_URL=postgres://user:pass@host:port/database ./run_migrations.sh prod
```

#### Using Rust Tool:

```bash
cd server

# Apply migrations to dev database
cargo run --bin run-migrations apply

# Show migration status
cargo run --bin run-migrations status

# Create new migration
cargo run --bin run-migrations create "add_new_feature"

# Reset database (DANGEROUS - use with caution)
cargo run --bin run-migrations reset --confirm
```

## Migration Structure

Each migration file contains:

1. **BEGIN transaction** - All changes are atomic
2. **Table definitions** - CREATE TABLE statements
3. **Indexes and constraints** - Performance and data integrity
4. **Functions and triggers** - Business logic
5. **Comments** - Documentation
6. **COMMIT transaction** - Apply changes

## Environment Variables

Configure the database connection using environment variables:

```bash
# Database connection
export VALKRYN_DB_URL="postgres://valkryn:valkryn_dev@localhost:5432/valkryn"

# Connection pool settings
export VALKRYN_DB_MAX_CONNECTIONS="20"
export VALKRYN_DB_TIMEOUT="10"

# Server settings
export VALKRYN_PORT="8080"
export VALKRYN_WS_PORT="8081"
```

## Development Workflow

1. Create a new migration:
   ```bash
   cargo run --bin run-migrations create "add_player_stats"
   ```

2. Edit the generated migration file in `migrations/`.

3. Apply the migration:
   ```bash
   cargo run --bin run-migrations apply
   ```

4. Test the changes:
   ```bash
   # Run server tests
   cargo test --package valkryn-server

   # Test database connectivity
   cargo run --package valkryn-server
   ```

## Production Considerations

1. **Backups**: Always backup before applying migrations in production.
2. **Rollbacks**: Migration rollbacks are not automatically supported. Create down-migration scripts if needed.
3. **Monitoring**: Monitor database health and connection pool usage.
4. **Security**: Use SSL/TLS for production database connections.
5. **Performance**: Test migrations on a staging environment first.

## Schema Documentation

### Core Tables

- **accounts**: User authentication and account management
- **characters**: Player character data and progression
- **inventory_slots**: Character inventory with stackable items
- **equipment_slots**: Equipped items by slot type
- **quest_progress**: Quest state tracking
- **guilds**: Guild information and settings
- **guild_members**: Guild membership and ranks
- **friends**: Social connections between players
- **chat_log**: Chat message history
- **audit_log**: Security and compliance logging

### Performance Optimizations

- Indexes on frequently queried columns (account_id, character_id, zone_id)
- Composite indexes for spatial queries (zone_id + position)
- Proper data types (UUID for IDs, INTEGER for counts, JSONB for complex data)
- Foreign key constraints with ON DELETE CASCADE
- Triggers for automatic timestamp updates

## Troubleshooting

### Connection Issues

```bash
# Test PostgreSQL connection
psql "postgres://valkryn:valkryn_dev@localhost:5432/valkryn"

# Check PostgreSQL service status
sudo systemctl status postgresql

# View PostgreSQL logs
sudo tail -f /var/log/postgresql/postgresql-*.log
```

### Migration Issues

```bash
# Check migration status
cargo run --bin run-migrations status

# Force reapply migrations (careful!)
cargo run --bin run-migrations apply --force

# Reset and start fresh (DANGEROUS)
cargo run --bin run-migrations reset --confirm
cargo run --bin run-migrations apply
```

### Database Maintenance

```bash
# Analyze tables for query optimization
psql "postgres://valkryn:valkryn_dev@localhost:5432/valkryn" -c "ANALYZE;"

# Vacuum to reclaim space
psql "postgres://valkryn:valkryn_dev@localhost:5432/valkryn" -c "VACUUM ANALYZE;"

# Check table sizes
psql "postgres://valkryn:valkryn_dev@localhost:5432/valkryn" -c "
SELECT 
    schemaname,
    tablename,
    pg_size_pretty(pg_total_relation_size(schemaname || '.' || tablename)) as size
FROM pg_tables
WHERE schemaname = 'public'
ORDER BY pg_total_relation_size(schemaname || '.' || tablename) DESC;
"
```

## References

- [PostgreSQL Documentation](https://www.postgresql.org/docs/)
- [SQLx Documentation](https://docs.rs/sqlx)
- [Deadpool Documentation](https://docs.rs/deadpool)
- [Database Design Best Practices](https://www.postgresql.org/docs/current/ddl.html)