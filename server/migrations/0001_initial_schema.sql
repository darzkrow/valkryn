-- =============================================================================
-- Valkryn MMORPG - Initial Database Schema
-- =============================================================================
-- Version: 1.0
-- Created: Initial version
-- 
-- Schema for PostgreSQL 13+ with all required tables for game persistence.
-- See requirements 16.1, 16.2, 16.4
-- =============================================================================

BEGIN;

-- =============================================================================
-- Accounts Table (Requirement 9)
-- =============================================================================
CREATE TABLE accounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    username VARCHAR(16) UNIQUE NOT NULL,
    password_hash VARCHAR(60) NOT NULL, -- bcrypt with cost 12
    email VARCHAR(255) UNIQUE,
    totp_secret VARCHAR(32), -- For 2FA (Requirement 15.6)
    
    -- Account status
    is_active BOOLEAN DEFAULT TRUE,
    is_locked BOOLEAN DEFAULT FALSE,
    locked_until TIMESTAMP WITH TIME ZONE,
    
    -- Security tracking
    failed_login_attempts INTEGER DEFAULT 0,
    last_failed_attempt TIMESTAMP WITH TIME ZONE,
    last_login TIMESTAMP WITH TIME ZONE,
    
    -- Account limits
    max_characters INTEGER DEFAULT 8, -- Requirement 9.5
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    deleted_at TIMESTAMP WITH TIME ZONE
);

CREATE INDEX IF NOT EXISTS idx_accounts_username ON accounts (username);
CREATE INDEX IF NOT EXISTS idx_accounts_created_at ON accounts (created_at);

-- =============================================================================
-- Characters Table (Requirements 3, 16.1)
-- =============================================================================
CREATE TABLE characters (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    
    -- Basic info
    name VARCHAR(20) UNIQUE NOT NULL,
    race VARCHAR(10) NOT NULL, -- Human, Elf, Dwarf, Orc
    class VARCHAR(10) NOT NULL, -- Warrior, Mage, Rogue, Cleric
    
    -- Level and progression
    level INTEGER DEFAULT 1,
    experience BIGINT DEFAULT 0,
    experience_required BIGINT DEFAULT 1000,
    
    -- Attributes (Requirement 3.3)
    strength INTEGER DEFAULT 10,
    dexterity INTEGER DEFAULT 10,
    intelligence INTEGER DEFAULT 10,
    constitution INTEGER DEFAULT 10,
    wisdom INTEGER DEFAULT 10,
    charisma INTEGER DEFAULT 10,
    attribute_points INTEGER DEFAULT 0, -- Points to spend (Requirement 3.6)
    
    -- Derived stats (Requirement 3.4)
    max_health INTEGER DEFAULT 100,
    current_health INTEGER DEFAULT 100,
    max_mana INTEGER DEFAULT 100,
    current_mana INTEGER DEFAULT 100,
    max_stamina INTEGER DEFAULT 100,
    current_stamina INTEGER DEFAULT 100,
    
    -- Combat stats
    attack_power INTEGER DEFAULT 10,
    defense INTEGER DEFAULT 5,
    crit_chance DECIMAL(5,4) DEFAULT 0.05,
    
    -- Position (Requirement 10.7)
    zone_id UUID, -- References zone table (to be created)
    position_x INTEGER DEFAULT 0,
    position_y INTEGER DEFAULT 0,
    position_z DECIMAL(10,2) DEFAULT 0.0,
    
    -- Inventory
    gold INTEGER DEFAULT 0,
    inventory_slots INTEGER DEFAULT 20, -- Requirement 3.7
    
    -- Status
    is_online BOOLEAN DEFAULT FALSE,
    is_dead BOOLEAN DEFAULT FALSE,
    respawn_timer TIMESTAMP WITH TIME ZONE,
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    deleted_at TIMESTAMP WITH TIME ZONE,
    last_played TIMESTAMP WITH TIME ZONE
);

CREATE INDEX IF NOT EXISTS idx_characters_account_id ON characters (account_id);
CREATE INDEX IF NOT EXISTS idx_characters_name ON characters (name);
CREATE INDEX IF NOT EXISTS idx_characters_level ON characters (level);
CREATE INDEX IF NOT EXISTS idx_characters_created_at ON characters (created_at);
CREATE INDEX IF NOT EXISTS idx_characters_zone_position ON characters (zone_id, position_x, position_y);

-- =============================================================================
-- Inventory Slots Table (Requirement 5)
-- =============================================================================
CREATE TABLE inventory_slots (
    character_id UUID NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    slot_index INTEGER NOT NULL,
    
    -- Item information
    item_definition_id UUID, -- References item definitions (to be created)
    item_instance_id UUID, -- For unique items (e.g., with enchantments)
    quantity INTEGER DEFAULT 0,
    
    -- Item state
    durability INTEGER, -- For equipment
    enchantments JSONB DEFAULT '[]', -- JSON array of enchantments
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    
    -- Constraints
    PRIMARY KEY (character_id, slot_index),
    CHECK (slot_index >= 0 AND slot_index < 20), -- Requirement 3.7
    CHECK (quantity >= 0)
);

-- =============================================================================
-- Equipment Slots Table (Requirements 3.8, 5.3)
-- =============================================================================
CREATE TABLE equipment_slots (
    character_id UUID NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    slot_type VARCHAR(20) NOT NULL, -- head, chest, legs, etc.
    
    -- Equipped item
    item_definition_id UUID,
    item_instance_id UUID,
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    
    -- Constraints
    PRIMARY KEY (character_id, slot_type),
    CONSTRAINT valid_slot_type CHECK (slot_type IN (
        'head', 'chest', 'legs', 'feet', 'hands', 
        'main_hand', 'off_hand', 'ring_left', 'ring_right', 'amulet'
    ))
);

-- =============================================================================
-- Quest Progress Table (Requirement 6)
-- =============================================================================
CREATE TABLE quest_progress (
    character_id UUID NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    quest_id UUID NOT NULL,
    
    -- Quest state
    accepted_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    objectives JSONB DEFAULT '[]', -- JSON array of {type, current, required}
    completed BOOLEAN DEFAULT FALSE,
    completed_at TIMESTAMP WITH TIME ZONE,
    abandoned BOOLEAN DEFAULT FALSE,
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    
    -- Constraints
    PRIMARY KEY (character_id, quest_id)
);

-- =============================================================================
-- Skills Table (Requirement 4.5)
-- =============================================================================
CREATE TABLE character_skills (
    character_id UUID NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    skill_id VARCHAR(50) NOT NULL,
    
    -- Skill level
    skill_level INTEGER DEFAULT 1,
    experience INTEGER DEFAULT 0,
    
    -- Cooldowns
    last_used TIMESTAMP WITH TIME ZONE,
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    
    -- Constraints
    PRIMARY KEY (character_id, skill_id)
);

-- =============================================================================
-- Friends List Table (Requirement 8.6)
-- =============================================================================
CREATE TABLE friends (
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    friend_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    
    -- Friendship status
    is_blocked BOOLEAN DEFAULT FALSE,
    note VARCHAR(100),
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    
    -- Constraints
    PRIMARY KEY (account_id, friend_account_id),
    CHECK (account_id != friend_account_id)
);

-- =============================================================================
-- Guilds Table (Requirement 13)
-- =============================================================================
CREATE TABLE guilds (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    
    -- Guild info
    name VARCHAR(20) UNIQUE NOT NULL,
    tag VARCHAR(4) UNIQUE,
    description VARCHAR(255),
    
    -- Guild settings
    recruitment_open BOOLEAN DEFAULT TRUE,
    level_requirement INTEGER DEFAULT 1,
    
    -- Statistics
    member_count INTEGER DEFAULT 0,
    guild_level INTEGER DEFAULT 1,
    guild_experience BIGINT DEFAULT 0,
    
    -- Leader
    leader_account_id UUID REFERENCES accounts(id),
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    disbanded_at TIMESTAMP WITH TIME ZONE
);

CREATE INDEX IF NOT EXISTS idx_guilds_name ON guilds (name);
CREATE INDEX IF NOT EXISTS idx_guilds_leader ON guilds (leader_account_id);

-- =============================================================================
-- Guild Members Table (Requirement 13.2)
-- =============================================================================
CREATE TABLE guild_members (
    guild_id UUID NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    character_id UUID NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    
    -- Member info
    rank VARCHAR(20) DEFAULT 'member', -- leader, officer, member, recruit
    joined_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    note VARCHAR(100),
    
    -- Permissions (stored as bitmask or JSON)
    permissions INTEGER DEFAULT 0,
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    left_at TIMESTAMP WITH TIME ZONE,
    
    -- Constraints
    PRIMARY KEY (guild_id, character_id),
    UNIQUE (character_id), -- Character can only be in one guild
    CONSTRAINT valid_rank CHECK (rank IN ('leader', 'officer', 'member', 'recruit'))
);

-- =============================================================================
-- Guild Bank Table (Requirement 13.5)
-- =============================================================================
CREATE TABLE guild_bank (
    guild_id UUID NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    slot_index INTEGER NOT NULL,
    
    -- Item information
    item_definition_id UUID,
    item_instance_id UUID,
    quantity INTEGER DEFAULT 0,
    
    -- Transaction tracking
    deposited_by UUID REFERENCES accounts(id),
    deposited_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    
    -- Constraints
    PRIMARY KEY (guild_id, slot_index),
    CHECK (slot_index >= 0 AND slot_index < 100) -- 100 bank slots
);

-- =============================================================================
-- Chat Log Table (Requirement 8)
-- =============================================================================
CREATE TABLE chat_log (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    
    -- Message info
    channel VARCHAR(20) NOT NULL, -- say, shout, whisper, party, guild
    sender_account_id UUID REFERENCES accounts(id),
    sender_character_id UUID REFERENCES characters(id),
    recipient_account_id UUID REFERENCES accounts(id), -- For whispers
    
    -- Message content
    message TEXT NOT NULL,
    filtered_message TEXT, -- After profanity filter
    
    -- Location info
    zone_id UUID,
    position_x INTEGER,
    position_y INTEGER,
    
    -- Metadata
    is_filtered BOOLEAN DEFAULT FALSE,
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_chat_log_channel ON chat_log (channel);
CREATE INDEX IF NOT EXISTS idx_chat_log_sender ON chat_log (sender_account_id);
CREATE INDEX IF NOT EXISTS idx_chat_log_created ON chat_log (created_at);
CREATE INDEX IF NOT EXISTS idx_chat_log_zone ON chat_log (zone_id, created_at);

-- =============================================================================
-- Audit Log Table (Security & Compliance)
-- =============================================================================
CREATE TABLE audit_log (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    
    -- Action info
    action_type VARCHAR(50) NOT NULL,
    account_id UUID REFERENCES accounts(id),
    character_id UUID REFERENCES characters(id),
    
    -- Details
    details JSONB NOT NULL DEFAULT '{}',
    ip_address INET,
    user_agent TEXT,
    
    -- Timestamps
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_audit_log_action ON audit_log (action_type);
CREATE INDEX IF NOT EXISTS idx_audit_log_account ON audit_log (account_id);
CREATE INDEX IF NOT EXISTS idx_audit_log_created ON audit_log (created_at);

-- =============================================================================
-- Trigger Functions for Timestamps
-- =============================================================================

-- Update updated_at timestamp on row modification
CREATE OR REPLACE FUNCTION update_updated_at_column()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ language 'plpgsql';

-- Apply triggers to all tables that need updated_at
CREATE TRIGGER update_accounts_updated_at BEFORE UPDATE ON accounts
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_characters_updated_at BEFORE UPDATE ON characters
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_inventory_updated_at BEFORE UPDATE ON inventory_slots
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_equipment_updated_at BEFORE UPDATE ON equipment_slots
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_quests_updated_at BEFORE UPDATE ON quest_progress
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_skills_updated_at BEFORE UPDATE ON character_skills
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_friends_updated_at BEFORE UPDATE ON friends
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_guilds_updated_at BEFORE UPDATE ON guilds
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_guild_members_updated_at BEFORE UPDATE ON guild_members
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_guild_bank_updated_at BEFORE UPDATE ON guild_bank
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

-- =============================================================================
-- Functions for Common Operations
-- =============================================================================

-- Get character stats (equipment bonuses added when item definitions table is introduced)
CREATE OR REPLACE FUNCTION calculate_character_stats(character_uuid UUID)
RETURNS TABLE (
    max_health INTEGER,
    current_health INTEGER,
    max_mana INTEGER,
    current_mana INTEGER,
    attack_power INTEGER,
    defense INTEGER,
    crit_chance DECIMAL(5,4)
) AS $$
BEGIN
    RETURN QUERY
    SELECT 
        c.max_health,
        c.current_health,
        c.max_mana,
        c.current_mana,
        c.attack_power,
        c.defense,
        c.crit_chance
    FROM characters c
    WHERE c.id = character_uuid;
END;
$$ LANGUAGE plpgsql;

-- Check if character can level up
CREATE OR REPLACE FUNCTION can_level_up(character_uuid UUID)
RETURNS BOOLEAN AS $$
DECLARE
    char_level INTEGER;
    char_experience BIGINT;
    required_experience BIGINT;
BEGIN
    SELECT level, experience, experience_required 
    INTO char_level, char_experience, required_experience
    FROM characters WHERE id = character_uuid;
    
    RETURN char_experience >= required_experience;
END;
$$ LANGUAGE plpgsql;

-- =============================================================================
-- Views for Common Queries
-- =============================================================================

-- Online players view
CREATE VIEW online_players AS
SELECT 
    c.id,
    c.name,
    c.level,
    c.race,
    c.class,
    a.username as account_name,
    c.zone_id,
    c.position_x,
    c.position_y
FROM characters c
JOIN accounts a ON c.account_id = a.id
WHERE c.is_online = TRUE AND c.deleted_at IS NULL;

-- Character summary view
CREATE VIEW character_summary AS
SELECT 
    c.id,
    c.name,
    c.level,
    c.race,
    c.class,
    c.max_health,
    c.current_health,
    c.max_mana,
    c.current_mana,
    c.attack_power,
    c.defense,
    c.gold,
    (SELECT COUNT(*) FROM inventory_slots i WHERE i.character_id = c.id AND i.quantity > 0) as items_count
FROM characters c
WHERE c.deleted_at IS NULL;

-- =============================================================================
-- Comments for Documentation
-- =============================================================================

COMMENT ON TABLE accounts IS 'Stores user account information with authentication data';
COMMENT ON TABLE characters IS 'Character data including stats, position, and inventory';
COMMENT ON TABLE inventory_slots IS 'Character inventory slots with item instances';
COMMENT ON TABLE equipment_slots IS 'Equipped items by character and slot type';
COMMENT ON TABLE quest_progress IS 'Quest state and progress tracking for characters';
COMMENT ON TABLE guilds IS 'Guild information including name, settings, and statistics';

COMMENT ON COLUMN accounts.password_hash IS 'BCrypt hash with cost factor 12';
COMMENT ON COLUMN accounts.totp_secret IS 'TOTP secret for two-factor authentication';
COMMENT ON COLUMN accounts.max_characters IS 'Maximum characters per account (Requirement 9.5)';
COMMENT ON COLUMN characters.inventory_slots IS 'Inventory capacity (Requirement 3.7)';
COMMENT ON COLUMN inventory_slots.slot_index IS 'Slot number 0-19 (Requirement 3.7)';
COMMENT ON COLUMN inventory_slots.quantity IS 'Stack size (Requirement 5.2)';

COMMIT;

-- =============================================================================
-- Schema Complete
-- =============================================================================

-- To run migrations:
-- psql -d your_database -f 0001_initial_schema.sql
--
-- To verify:
-- \dt accounts
-- \dt characters
-- \dt inventory_slots
-- \dt equipment_slots
-- \dt quest_progress