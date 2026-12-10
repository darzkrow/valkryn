//! Database Migration Runner
//! ==========================
//! Command-line tool for applying database migrations.
//! Herramienta de línea de comandos para aplicar migraciones de base de datos.

use anyhow::Result;
use clap::{Parser, Subcommand};
use sha2::{Digest, Sha256};
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "run-migrations")]
#[command(about = "Valkryn MMORPG Database Migration Tool")]
struct Cli {
    /// Database connection URL
    #[arg(
        short,
        long,
        env = "VALKRYN_DB_URL",
        default_value = "postgres://valkryn:valkryn_dev@localhost:5432/valkryn"
    )]
    database_url: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Apply all pending migrations
    Apply {
        /// Force apply even if already applied
        #[arg(short, long)]
        force: bool,
    },
    /// Rollback last migration
    Rollback,
    /// Show migration status
    Status,
    /// Create new migration file
    Create {
        /// Migration name
        name: String,
    },
    /// Reset database (DANGEROUS!)
    Reset {
        /// Confirm reset
        #[arg(short, long)]
        confirm: bool,
    },
}

/// Main entry point
#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Create database pool
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&cli.database_url)
        .await?;

    // Ensure migrations table exists
    ensure_migrations_table(&pool).await?;

    match &cli.command {
        Commands::Apply { force } => run_migrations(&pool, *force).await,
        Commands::Rollback => rollback_migration(&pool).await,
        Commands::Status => show_status(&pool).await,
        Commands::Create { name } => create_migration(name),
        Commands::Reset { confirm } => reset_database(&pool, *confirm).await,
    }
}

/// Ensure migrations tracking table exists
async fn ensure_migrations_table(pool: &PgPool) -> Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS migrations (
            id SERIAL PRIMARY KEY,
            version VARCHAR(50) UNIQUE NOT NULL,
            filename VARCHAR(255) NOT NULL,
            applied_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
            checksum VARCHAR(64)
        )
        "#,
    )
    .execute(pool)
    .await?;

    Ok(())
}

/// Resolve migrations directory whether run from workspace root or server crate
fn resolve_migrations_dir() -> PathBuf {
    let local = Path::new("migrations");
    if local.exists() {
        return local.to_path_buf();
    }
    let from_root = Path::new("server/migrations");
    if from_root.exists() {
        return from_root.to_path_buf();
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations")
}

/// Run all pending migrations
async fn run_migrations(pool: &PgPool, force: bool) -> Result<()> {
    println!("Running migrations on: {}", pool.connect_options().get_database().unwrap_or("unknown"));

    // Get list of migration files
    let migration_dir = resolve_migrations_dir();
    if !migration_dir.exists() {
        anyhow::bail!("Migrations directory not found: {}", migration_dir.display());
    }

    let mut migration_files: Vec<_> = fs::read_dir(migration_dir)?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if path.extension()?.to_str()? == "sql" {
                Some(path)
            } else {
                None
            }
        })
        .collect();

    // Sort by filename (numerical order)
    migration_files.sort_by_key(|p| p.file_name().unwrap().to_string_lossy().to_string());

    if migration_files.is_empty() {
        println!("No migration files found.");
        return Ok(());
    }

    println!("Found {} migration file(s).", migration_files.len());

    // Get already applied migrations
    let applied: Vec<String> = sqlx::query_scalar("SELECT version FROM migrations ORDER BY id")
        .fetch_all(pool)
        .await?;

    for file_path in &migration_files {
        let filename = file_path.file_name().unwrap().to_string_lossy();
        let version = filename.split('_').next().unwrap();

        if applied.contains(&version.to_string()) && !force {
            println!("  ✓ {} (already applied)", filename);
            continue;
        }

        println!("  → Applying {}...", filename);

        // Read migration SQL
        let sql = fs::read_to_string(file_path)?;

        // Calculate SHA-256 checksum
        let mut hasher = Sha256::new();
        hasher.update(sql.as_bytes());
        let checksum = format!("{:x}", hasher.finalize());

        // Execute migration in transaction
        let mut transaction = pool.begin().await?;

        // Apply migration (supports multi-statement SQL scripts)
        let result = sqlx::raw_sql(&sql).execute(&mut *transaction).await;
        
        match result {
            Ok(_) => {
                // Record migration
                sqlx::query(
                    "INSERT INTO migrations (version, filename, checksum) VALUES ($1, $2, $3)",
                )
                .bind(version)
                .bind(filename.to_string())
                .bind(checksum)
                .execute(&mut *transaction)
                .await?;

                transaction.commit().await?;
                println!("  ✓ {} applied successfully", filename);
            }
            Err(e) => {
                transaction.rollback().await?;
                println!("  ✗ ERROR applying {}: {}", filename, e);
                anyhow::bail!("Migration failed: {}", e);
            }
        }
    }

    println!("\nMigration complete!");
    show_status(pool).await
}

/// Rollback last migration
async fn rollback_migration(pool: &PgPool) -> Result<()> {
    // Get last applied migration
    let last: Option<(String, String)> = sqlx::query_as(
        "SELECT version, filename FROM migrations ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;

    match last {
        Some((version, filename)) => {
            println!("Rolling back: {} ({})", filename, version);
            
            // TODO: Implement actual rollback logic
            // For now, just remove from migrations table
            sqlx::query("DELETE FROM migrations WHERE version = $1")
                .bind(version)
                .execute(pool)
                .await?;
            
            println!("Rollback complete (migration record removed)");
            println!("WARNING: Actual database changes not rolled back. Manual intervention required.");
            Ok(())
        }
        None => {
            println!("No migrations to roll back.");
            Ok(())
        }
    }
}

/// Show migration status
async fn show_status(pool: &PgPool) -> Result<()> {
    println!("Migration Status:");
    println!("=================");

    // Get applied migrations
    let applied: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT version, filename, applied_at::text FROM migrations ORDER BY id",
    )
    .fetch_all(pool)
    .await?;

    if applied.is_empty() {
        println!("No migrations applied.");
    } else {
        println!("Applied migrations:");
        for (version, filename, applied_at) in &applied {
            println!("  {}: {} (applied: {})", version, filename, applied_at);
        }
    }

    // Check for pending migrations
    let migration_dir = resolve_migrations_dir();
    if migration_dir.exists() {
        let files: Vec<_> = fs::read_dir(migration_dir)?
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let path = entry.path();
                if path.extension()?.to_str()? == "sql" {
                    let filename = path.file_name().unwrap().to_string_lossy().to_string();
                    let version = filename.split('_').next().unwrap().to_string();
                    Some((version, filename))
                } else {
                    None
                }
            })
            .collect();

        let applied_versions: Vec<String> = applied.iter().map(|(v, _, _)| v.clone()).collect();
        let pending: Vec<_> = files
            .into_iter()
            .filter(|(version, _)| !applied_versions.contains(version))
            .collect();

        if !pending.is_empty() {
            println!("\nPending migrations:");
            for (version, filename) in pending {
                println!("  {}: {}", version, filename);
            }
        } else {
            println!("\nNo pending migrations.");
        }
    }

    Ok(())
}

/// Create new migration file
fn create_migration(name: &str) -> Result<()> {
    let migration_dir = resolve_migrations_dir();
    if !migration_dir.exists() {
        fs::create_dir_all(&migration_dir)?;
    }

    // Generate timestamp-based version
    let timestamp = chrono::Utc::now().format("%Y%m%d%H%M%S");
    let filename = format!("{}_{}.sql", timestamp, name.replace(' ', "_"));
    let filepath = migration_dir.join(&filename);

    // Create migration template
    let template = format!(
        "-- =============================================================================
-- Isometric MMORPG - Migration: {}
-- =============================================================================
-- Created: {}
-- 
-- Description: {}
-- =============================================================================

BEGIN;

-- Your SQL statements here

-- Example:
-- CREATE TABLE example (
--     id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
--     name VARCHAR(50) NOT NULL,
--     created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
-- );

COMMIT;
",
        name,
        chrono::Utc::now().to_rfc3339(),
        name
    );

    fs::write(&filepath, template)?;
    println!("Created migration: {}", filepath.display());
    
    Ok(())
}

/// Reset database (DANGEROUS!)
async fn reset_database(pool: &PgPool, confirm: bool) -> Result<()> {
    if !confirm {
        println!("DANGER: This will drop ALL tables and data!");
        println!("Run with --confirm to proceed.");
        anyhow::bail!("Reset not confirmed.");
    }

    println!("DROPPING ALL TABLES...");
    
    // Get all tables
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename FROM pg_tables WHERE schemaname = 'public'",
    )
    .fetch_all(pool)
    .await?;

    let mut transaction = pool.begin().await?;

    // Drop all tables (cascade will handle foreign keys)
    for table in tables {
        if table == "migrations" {
            continue; // Keep migrations table for now
        }
        println!("  Dropping table: {}", table);
        let query = format!("DROP TABLE IF EXISTS {} CASCADE", table);
        sqlx::query(&query).execute(&mut *transaction).await?;
    }

    // Also drop the migrations table
    println!("  Dropping table: migrations");
    sqlx::query("DROP TABLE IF EXISTS migrations CASCADE")
        .execute(&mut *transaction)
        .await?;

    transaction.commit().await?;

    println!("Database reset complete.");
    println!("WARNING: All data has been permanently deleted!");

    Ok(())
}