//! Character Repository / Repositorio de Personajes
//! ==================================================
//! PostgreSQL persistence for characters, inventory slots, and equipment slots.
//! See Requirements: 16.1, 16.3, 9.6

use crate::database::DatabasePool;
use valkryn_shared::character::{Character, Equipment};
use valkryn_shared::errors::{DatabaseError, DatabaseResult};
use valkryn_shared::inventory::Inventory;
use valkryn_shared::items::{Enchantment, ItemDatabase, ItemInstance};
use valkryn_shared::network::CharacterInfo;
use valkryn_shared::types::{
    AccountId, Attributes, CharacterId, CharacterState, Class, DerivedStats, EquipmentSlot,
    ItemDefinitionId, ItemInstanceId, Position3D, Race, ZoneId,
};
use sqlx::Row;
use uuid::Uuid;

/// Repository handling transactional character persistence against PostgreSQL.
#[derive(Debug, Clone)]
pub struct CharacterRepository {
    pool: DatabasePool,
}

impl CharacterRepository {
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }

    /// Persist full character state (stats, position, inventory, equipment) in a single transaction.
    pub async fn save_character(&self, character: &Character) -> DatabaseResult<()> {
        let mut tx = self.pool.begin_transaction().await?;

        let is_dead = matches!(
            character.state,
            CharacterState::Dead | CharacterState::Respawning
        );
        let is_online = !matches!(character.state, CharacterState::Offline);

        sqlx::query(
            r#"
            INSERT INTO characters (
                id, account_id, name, race, class,
                level, experience, experience_required,
                strength, dexterity, intelligence, constitution, wisdom, charisma, attribute_points,
                max_health, current_health, max_mana, current_mana, max_stamina, current_stamina,
                attack_power, defense, crit_chance,
                zone_id, position_x, position_y, position_z,
                gold, inventory_slots, is_online, is_dead, last_played
            ) VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8,
                $9, $10, $11, $12, $13, $14, $15,
                $16, $17, $18, $19, $20, $21,
                $22, $23, ($24::FLOAT8)::NUMERIC(5,4),
                $25, $26, $27, ($28::FLOAT8)::NUMERIC(10,2),
                $29, $30, $31, $32, NOW()
            )
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                level = EXCLUDED.level,
                experience = EXCLUDED.experience,
                experience_required = EXCLUDED.experience_required,
                strength = EXCLUDED.strength,
                dexterity = EXCLUDED.dexterity,
                intelligence = EXCLUDED.intelligence,
                constitution = EXCLUDED.constitution,
                wisdom = EXCLUDED.wisdom,
                charisma = EXCLUDED.charisma,
                attribute_points = EXCLUDED.attribute_points,
                max_health = EXCLUDED.max_health,
                current_health = EXCLUDED.current_health,
                max_mana = EXCLUDED.max_mana,
                current_mana = EXCLUDED.current_mana,
                max_stamina = EXCLUDED.max_stamina,
                current_stamina = EXCLUDED.current_stamina,
                attack_power = EXCLUDED.attack_power,
                defense = EXCLUDED.defense,
                crit_chance = EXCLUDED.crit_chance,
                zone_id = EXCLUDED.zone_id,
                position_x = EXCLUDED.position_x,
                position_y = EXCLUDED.position_y,
                position_z = EXCLUDED.position_z,
                gold = EXCLUDED.gold,
                inventory_slots = EXCLUDED.inventory_slots,
                is_online = EXCLUDED.is_online,
                is_dead = EXCLUDED.is_dead,
                last_played = NOW()
            "#,
        )
        .bind(character.id.0)
        .bind(character.account_id.0)
        .bind(&character.name)
        .bind(character.race.name())
        .bind(character.class.name())
        .bind(character.level as i32)
        .bind(character.experience as i64)
        .bind(character.experience_required as i64)
        .bind(character.attributes.strength as i32)
        .bind(character.attributes.dexterity as i32)
        .bind(character.attributes.intelligence as i32)
        .bind(character.attributes.constitution as i32)
        .bind(character.attributes.wisdom as i32)
        .bind(character.attributes.charisma as i32)
        .bind(character.unspent_attribute_points as i32)
        .bind(character.derived.max_health as i32)
        .bind(character.current_health as i32)
        .bind(character.derived.max_mana as i32)
        .bind(character.current_mana as i32)
        .bind(character.derived.max_stamina as i32)
        .bind(character.current_stamina as i32)
        .bind(character.derived.attack_power as i32)
        .bind(character.derived.defense as i32)
        .bind(character.derived.crit_chance as f64)
        .bind(character.zone_id.map(|z| z.0))
        .bind(character.position.x)
        .bind(character.position.y)
        .bind(character.position.z as f64)
        .bind(character.inventory.gold.min(i32::MAX as u64) as i32)
        .bind(character.inventory.max_slots as i32)
        .bind(is_online)
        .bind(is_dead)
        .execute(&mut *tx)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        // Replace inventory slots cleanly
        sqlx::query("DELETE FROM inventory_slots WHERE character_id = $1")
            .bind(character.id.0)
            .execute(&mut *tx)
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        for (slot_idx, slot_item) in character.inventory.slots.iter().enumerate() {
            if let Some(item) = slot_item {
                let ench_json = serde_json::to_value(&item.enchantments)
                    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
                sqlx::query(
                    r#"
                    INSERT INTO inventory_slots (
                        character_id, slot_index, item_definition_id, item_instance_id,
                        quantity, durability, enchantments
                    ) VALUES ($1, $2, $3, $4, $5, $6, $7)
                    "#,
                )
                .bind(character.id.0)
                .bind(slot_idx as i32)
                .bind(item.definition_id.0)
                .bind(item.instance_id.0)
                .bind(item.quantity as i32)
                .bind(item.durability.map(|d| d as i32))
                .bind(ench_json)
                .execute(&mut *tx)
                .await
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
            }
        }

        // Replace equipment slots cleanly
        sqlx::query("DELETE FROM equipment_slots WHERE character_id = $1")
            .bind(character.id.0)
            .execute(&mut *tx)
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        for (&slot, item) in &character.equipment.slots {
            sqlx::query(
                r#"
                INSERT INTO equipment_slots (
                    character_id, slot_type, item_definition_id, item_instance_id
                ) VALUES ($1, $2, $3, $4)
                "#,
            )
            .bind(character.id.0)
            .bind(slot.as_str())
            .bind(item.definition_id.0)
            .bind(item.instance_id.0)
            .execute(&mut *tx)
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        Ok(())
    }

    /// Load a character (including inventory and equipment) from PostgreSQL.
    pub async fn load_character(
        &self,
        character_id: CharacterId,
        db: &ItemDatabase,
    ) -> DatabaseResult<Character> {
        let row = sqlx::query(
            r#"
            SELECT
                id, account_id, name, race, class,
                level, experience, experience_required,
                strength, dexterity, intelligence, constitution, wisdom, charisma, attribute_points,
                current_health, current_mana, current_stamina,
                zone_id, position_x, position_y, position_z::FLOAT8 as position_z_f64,
                gold, inventory_slots, is_online, is_dead
            FROM characters
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(character_id.0)
        .fetch_optional(self.pool.pool())
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?
        .ok_or_else(|| DatabaseError::DataNotFound(format!("Character {}", character_id.0)))?;

        let race_str: String = row.try_get("race").map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        let class_str: String = row.try_get("class").map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        let race = Race::from_name(&race_str)
            .ok_or_else(|| DatabaseError::QueryFailed(format!("Invalid race: {}", race_str)))?;
        let class = Class::from_name(&class_str)
            .ok_or_else(|| DatabaseError::QueryFailed(format!("Invalid class: {}", class_str)))?;

        let attributes = Attributes {
            strength: row.get::<i32, _>("strength") as u8,
            dexterity: row.get::<i32, _>("dexterity") as u8,
            intelligence: row.get::<i32, _>("intelligence") as u8,
            constitution: row.get::<i32, _>("constitution") as u8,
            wisdom: row.get::<i32, _>("wisdom") as u8,
            charisma: row.get::<i32, _>("charisma") as u8,
        };

        let inv_cap = (row.get::<i32, _>("inventory_slots")).max(20) as usize;
        let mut inventory = Inventory::with_capacity(inv_cap);
        inventory.gold = row.get::<i32, _>("gold").max(0) as u64;

        let inv_rows = sqlx::query(
            r#"
            SELECT slot_index, item_definition_id, item_instance_id, quantity, durability, enchantments
            FROM inventory_slots
            WHERE character_id = $1
            ORDER BY slot_index
            "#,
        )
        .bind(character_id.0)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        for inv_row in inv_rows {
            let slot_idx = inv_row.get::<i32, _>("slot_index") as usize;
            let def_id: Option<Uuid> = inv_row.get("item_definition_id");
            let inst_id: Option<Uuid> = inv_row.get("item_instance_id");
            let qty = inv_row.get::<i32, _>("quantity") as u32;
            if let (Some(def_uuid), Some(inst_uuid)) = (def_id, inst_id) {
                if slot_idx < inventory.max_slots && qty > 0 {
                    let durability: Option<i32> = inv_row.get("durability");
                    let ench_val: serde_json::Value = inv_row.get("enchantments");
                    let enchantments: Vec<Enchantment> =
                        serde_json::from_value(ench_val).unwrap_or_default();
                    inventory.slots[slot_idx] = Some(ItemInstance {
                        instance_id: ItemInstanceId(inst_uuid),
                        definition_id: ItemDefinitionId(def_uuid),
                        quantity: qty,
                        durability: durability.map(|d| d as u32),
                        enchantments,
                    });
                }
            }
        }

        let equip_rows = sqlx::query(
            r#"
            SELECT slot_type, item_definition_id, item_instance_id
            FROM equipment_slots
            WHERE character_id = $1
            "#,
        )
        .bind(character_id.0)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        let mut equipment = Equipment::new();
        for eq_row in equip_rows {
            let slot_type: String = eq_row.get("slot_type");
            let def_id: Option<Uuid> = eq_row.get("item_definition_id");
            let inst_id: Option<Uuid> = eq_row.get("item_instance_id");
            if let (Some(slot), Some(def_uuid), Some(inst_uuid)) =
                (EquipmentSlot::from_str(&slot_type), def_id, inst_id)
            {
                equipment.slots.insert(
                    slot,
                    ItemInstance {
                        instance_id: ItemInstanceId(inst_uuid),
                        definition_id: ItemDefinitionId(def_uuid),
                        quantity: 1,
                        durability: None,
                        enchantments: Vec::new(),
                    },
                );
            }
        }

        let is_online: bool = row.get("is_online");
        let is_dead: bool = row.get("is_dead");
        let state = if is_dead {
            CharacterState::Dead
        } else if is_online {
            CharacterState::Alive
        } else {
            CharacterState::Offline
        };

        let mut character = Character {
            id: CharacterId(row.get("id")),
            account_id: AccountId(row.get("account_id")),
            name: row.get("name"),
            race,
            class,
            level: row.get::<i32, _>("level") as u32,
            experience: row.get::<i64, _>("experience") as u64,
            experience_required: row.get::<i64, _>("experience_required") as u64,
            unspent_attribute_points: row.get::<i32, _>("attribute_points") as u32,
            derived: DerivedStats::calculate(&attributes),
            attributes,
            current_health: row.get::<i32, _>("current_health") as u32,
            current_mana: row.get::<i32, _>("current_mana") as u32,
            current_stamina: row.get::<i32, _>("current_stamina") as u32,
            position: Position3D::new(
                row.get("position_x"),
                row.get("position_y"),
                row.get::<f64, _>("position_z_f64") as f32,
            ),
            zone_id: row.get::<Option<Uuid>, _>("zone_id").map(ZoneId),
            state,
            inventory,
            equipment,
            skills: Vec::new(),
        };

        character.recalculate_stats(db);
        Ok(character)
    }

    /// List all non-deleted characters belonging to `account_id`.
    pub async fn list_account_characters(
        &self,
        account_id: AccountId,
    ) -> DatabaseResult<Vec<CharacterInfo>> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, level, race, class
            FROM characters
            WHERE account_id = $1 AND deleted_at IS NULL
            ORDER BY created_at ASC
            "#,
        )
        .bind(account_id.0)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        let mut result = Vec::with_capacity(rows.len());
        for row in rows {
            let race_str: String = row.get("race");
            let class_str: String = row.get("class");
            if let (Some(race), Some(class)) =
                (Race::from_name(&race_str), Class::from_name(&class_str))
            {
                result.push(CharacterInfo {
                    id: CharacterId(row.get("id")),
                    name: row.get("name"),
                    level: row.get::<i32, _>("level") as u32,
                    race,
                    class,
                });
            }
        }
        Ok(result)
    }

    /// Update character online session status (Requirements 9.6, 16.3).
    pub async fn set_online_status(
        &self,
        character_id: CharacterId,
        is_online: bool,
    ) -> DatabaseResult<()> {
        sqlx::query(
            "UPDATE characters SET is_online = $2, last_played = NOW() WHERE id = $1",
        )
        .bind(character_id.0)
        .bind(is_online)
        .execute(self.pool.pool())
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::DatabaseConfig;
    use valkryn_shared::items::starter_ids;
    use serial_test::serial;

    // Property 11: Character State Persistence
    // Validates: Requirements 16.3, 9.6
    #[tokio::test]
    #[serial]
    async fn test_character_persistence_roundtrip_property_11() {
        let config = DatabaseConfig::from_env();
        let host_port = config
            .url
            .split('@')
            .nth(1)
            .and_then(|s| s.split('/').next())
            .unwrap_or("localhost:5432");

        if tokio::net::TcpStream::connect(host_port).await.is_err() {
            return;
        }

        let pool = DatabasePool::new(config).await.expect("connect to Postgres");
        let repo = CharacterRepository::new(pool.clone());
        let db = ItemDatabase::with_starter_items();

        let account_id = AccountId::new();
        let suffix = &account_id.0.simple().to_string()[..8];
        let username = format!("u_{}", suffix);
        let char_name = format!("Hero_{}", suffix);

        // Create temporary test account
        sqlx::query(
            "INSERT INTO accounts (id, username, password_hash) VALUES ($1, $2, $3)",
        )
        .bind(account_id.0)
        .bind(&username)
        .bind("$2b$12$00000000000000000000000000000000000000000000000000000")
        .execute(pool.pool())
        .await
        .expect("insert test account");

        let attrs = Attributes {
            strength: 25,
            dexterity: 15,
            intelligence: 15,
            constitution: 25,
            wisdom: 10,
            charisma: 10,
        };
        let mut character =
            Character::create(account_id, &char_name, Race::Human, Class::Warrior, attrs)
                .expect("create character");

        // Save initial state, then mutate (level up, add gold, add potion, equip sword)
        repo.save_character(&character).await.expect("initial save");

        character.grant_experience(1250, &db);
        character.inventory.add_gold(250);
        character
            .inventory
            .add_item(ItemInstance::new(starter_ids::IRON_SWORD, 1), &db)
            .unwrap();
        character
            .inventory
            .add_item(ItemInstance::new(starter_ids::HEALTH_POTION, 5), &db)
            .unwrap();
        character
            .equip_from_inventory(0, EquipmentSlot::MainHand, &db)
            .unwrap();
        character.position = Position3D::new(42, 77, 1.5);

        repo.save_character(&character)
            .await
            .expect("save updated character");

        // Reload and verify immediate persistence
        let loaded = repo
            .load_character(character.id, &db)
            .await
            .expect("load character");

        assert_eq!(loaded.id, character.id);
        assert_eq!(loaded.name, char_name);
        assert_eq!(loaded.level, 2);
        assert_eq!(loaded.experience, 250);
        assert_eq!(loaded.unspent_attribute_points, 5);
        assert_eq!(loaded.inventory.gold, 250);
        assert_eq!(loaded.inventory.total_quantity(&starter_ids::HEALTH_POTION), 5);
        assert!(loaded.equipment.slots.contains_key(&EquipmentSlot::MainHand));
        assert_eq!(loaded.derived.attack_power, character.derived.attack_power);
        assert_eq!(loaded.position, Position3D::new(42, 77, 1.5));

        let list = repo.list_account_characters(account_id).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, char_name);

        repo.set_online_status(character.id, false).await.unwrap();
        let offline_loaded = repo.load_character(character.id, &db).await.unwrap();
        assert_eq!(offline_loaded.state, CharacterState::Offline);

        // Cleanup temporary account (ON DELETE CASCADE removes character, inventory, equipment)
        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id.0)
            .execute(pool.pool())
            .await
            .expect("cleanup test account");
    }
}
