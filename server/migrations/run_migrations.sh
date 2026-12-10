#!/bin/bash
# =============================================================================
# Valkryn MMORPG - Database Migration Runner
# =============================================================================
# Usage: ./run_migrations.sh [environment]
# Environment: dev, test, prod (default: dev)
#
# This script runs all pending database migrations in order.
# =============================================================================

set -e

# Configuration
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENVIRONMENT=${1:-dev}

echo "Running database migrations for $ENVIRONMENT environment..."

# Load environment-specific configuration
case $ENVIRONMENT in
    dev)
        DATABASE_URL="postgres://valkryn:valkryn_dev@localhost:5432/valkryn"
        ;;
    test)
        DATABASE_URL="postgres://valkryn:valkryn_dev@localhost:5432/valkryn_test"
        ;;
    prod)
        # Production URL should come from environment variable
        if [ -z "$VALKRYN_DB_URL" ]; then
            echo "Error: VALKRYN_DB_URL environment variable not set for production"
            exit 1
        fi
        DATABASE_URL="$VALKRYN_DB_URL"
        ;;
    *)
        echo "Error: Unknown environment '$ENVIRONMENT'. Use: dev, test, prod"
        exit 1
        ;;
esac

echo "Using database: $DATABASE_URL"

# Create database if it doesn't exist (dev/test only)
if [[ "$ENVIRONMENT" =~ ^(dev|test)$ ]]; then
    DB_NAME=$(echo $DATABASE_URL | sed -n 's/.*\/\([^/]*\)$/\1/p')
    DB_HOST=$(echo $DATABASE_URL | sed -n 's/.*\/\/\([^/]*\)\/.*/\1/p' | cut -d: -f1)
    DB_PORT=$(echo $DATABASE_URL | sed -n 's/.*\/\/\([^/]*\)\/.*/\1/p' | cut -d: -f2)
    DB_PORT=${DB_PORT:-5432}
    
    echo "Checking if database '$DB_NAME' exists on '$DB_HOST:$DB_PORT'..."
    
    # Try to connect and create if needed
    if ! psql "$DATABASE_URL" -c '\q' 2>/dev/null; then
        echo "Database '$DB_NAME' does not exist. Creating..."
        
        # Get base connection string without database name
        BASE_URL=$(echo $DATABASE_URL | sed 's/\/[^/]*$//')
        if [[ "$BASE_URL" == *"@"* ]]; then
            # Has authentication
            HOST_PART=$(echo $BASE_URL | sed 's/.*@//')
            DB_USER_PASS=$(echo $BASE_URL | sed 's/\/\/\(.*\)@.*/\1/')
            DB_USER=$(echo $DB_USER_PASS | cut -d: -f1)
            
            # Connect to postgres database and create
            CONNECTION_URL="postgres://$DB_USER_PASS@$HOST_PART/postgres"
        else
            # No authentication (local dev)
            CONNECTION_URL="postgres://$HOST_PART/postgres"
        fi
        
        psql "$CONNECTION_URL" -c "CREATE DATABASE $DB_NAME;"
        echo "Database '$DB_NAME' created successfully."
    else
        echo "Database '$DB_NAME' already exists."
    fi
fi

# Run migrations in order
echo "Applying migrations..."

MIGRATION_FILES=($(ls -v "$SCRIPT_DIR"/[0-9]*.sql))
MIGRATION_COUNT=${#MIGRATION_FILES[@]}

if [ $MIGRATION_COUNT -eq 0 ]; then
    echo "No migration files found."
    exit 0
fi

echo "Found $MIGRATION_COUNT migration file(s)."

# Create migration tracking table if it doesn't exist
psql "$DATABASE_URL" <<'EOF'
CREATE TABLE IF NOT EXISTS migrations (
    id SERIAL PRIMARY KEY,
    version VARCHAR(50) UNIQUE NOT NULL,
    filename VARCHAR(255) NOT NULL,
    applied_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    checksum VARCHAR(64)
);
EOF

for MIGRATION_FILE in "${MIGRATION_FILES[@]}"; do
    FILENAME=$(basename "$MIGRATION_FILE")
    VERSION=$(echo "$FILENAME" | cut -d'_' -f1)
    
    echo "Checking migration $VERSION ($FILENAME)..."
    
    # Check if migration has already been applied
    if psql "$DATABASE_URL" -t -c "SELECT 1 FROM migrations WHERE version = '$VERSION'" | grep -q 1; then
        echo "  ✓ Migration $VERSION already applied."
    else
        echo "  → Applying migration $VERSION..."
        
        # Calculate checksum before applying
        CHECKSUM=$(sha256sum "$MIGRATION_FILE" | awk '{print $1}')
        
        # Apply migration
        if psql "$DATABASE_URL" -f "$MIGRATION_FILE" 2>&1; then
            # Record migration
            psql "$DATABASE_URL" -c "
                INSERT INTO migrations (version, filename, checksum) 
                VALUES ('$VERSION', '$FILENAME', '$CHECKSUM');
            "
            echo "  ✓ Migration $VERSION applied successfully."
        else
            echo "  ✗ ERROR: Failed to apply migration $VERSION!"
            exit 1
        fi
    fi
done

echo ""
echo "Migration complete!"
echo "Applied migrations:"
psql "$DATABASE_URL" -c "SELECT version, filename, applied_at FROM migrations ORDER BY id;"

# Run verification queries
echo ""
echo "Verifying schema..."
psql "$DATABASE_URL" -c "
    SELECT 
        table_name,
        (SELECT COUNT(*) FROM information_schema.columns WHERE table_name = t.table_name) as columns,
        (SELECT COUNT(*) FROM information_schema.constraints WHERE table_name = t.table_name) as constraints
    FROM information_schema.tables t
    WHERE table_schema = 'public'
    ORDER BY table_name;
"

echo ""
echo "Database setup complete for $ENVIRONMENT environment."