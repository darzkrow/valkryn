//! Item System Module / Módulo del Sistema de Ítems
//! ===================================================
//! Defines item qualities, static item definitions, runtime item instances,
//! enchantments, and the item database.
//! See Requirements: 5.3, 5.5, 5.6

use crate::types::{ArmorType, EquipmentSlot, ItemDefinitionId, ItemInstanceId, ItemQuality, ItemType, WeaponType};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Stat bonuses granted by an item or enchantment / Bonificadores de estadísticas de un ítem
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ItemStats {
    pub health_bonus: i32,
    pub mana_bonus: i32,
    pub stamina_bonus: i32,
    pub attack_power: i32,
    pub defense: i32,
    pub crit_chance: f32,
    pub attack_speed_modifier: f32,
}

/// Enchantment attached to an item instance / Encantamiento en una instancia de ítem
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Enchantment {
    pub name: String,
    pub stats: ItemStats,
}

/// Static item definition / Definición estática de ítem
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemDefinition {
    pub id: ItemDefinitionId,
    pub name: String,
    pub description: String,
    pub quality: ItemQuality,
    pub item_type: ItemType,
    pub equipment_slot: Option<EquipmentSlot>,
    pub stack_size: u32,
    pub level_required: u32,
    pub stats: ItemStats,
    pub sell_price: u32,
    pub icon: String,
}

impl ItemDefinition {
    /// Returns `true` if this item can be equipped into `slot`.
    pub fn accepts_slot(&self, slot: EquipmentSlot) -> bool {
        match self.equipment_slot {
            Some(EquipmentSlot::RingLeft | EquipmentSlot::RingRight) => {
                matches!(slot, EquipmentSlot::RingLeft | EquipmentSlot::RingRight)
            }
            Some(expected) => expected == slot,
            None => false,
        }
    }

    /// Returns `true` if items of this definition can stack (> 1).
    pub fn is_stackable(&self) -> bool {
        self.stack_size > 1
    }
}

/// Runtime item instance stored in inventory, equipment, or bank
/// Instancia de ítem en tiempo de ejecución
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemInstance {
    pub instance_id: ItemInstanceId,
    pub definition_id: ItemDefinitionId,
    pub quantity: u32,
    pub durability: Option<u32>,
    pub enchantments: Vec<Enchantment>,
}

impl ItemInstance {
    /// Create a new item instance with a fresh `ItemInstanceId`.
    pub fn new(definition_id: ItemDefinitionId, quantity: u32) -> Self {
        Self {
            instance_id: ItemInstanceId::new(),
            definition_id,
            quantity,
            durability: None,
            enchantments: Vec::new(),
        }
    }

    /// Calculate combined stats from item definition and all enchantments.
    pub fn total_stats(&self, def: &ItemDefinition) -> ItemStats {
        let mut combined = def.stats.clone();
        for ench in &self.enchantments {
            combined.health_bonus += ench.stats.health_bonus;
            combined.mana_bonus += ench.stats.mana_bonus;
            combined.stamina_bonus += ench.stats.stamina_bonus;
            combined.attack_power += ench.stats.attack_power;
            combined.defense += ench.stats.defense;
            combined.crit_chance += ench.stats.crit_chance;
            combined.attack_speed_modifier += ench.stats.attack_speed_modifier;
        }
        combined
    }
}

/// Well-known deterministic starter item IDs for tests and starter loadouts
pub mod starter_ids {
    use super::*;

    pub const IRON_SWORD: ItemDefinitionId =
        ItemDefinitionId(Uuid::from_u128(0x0000_0001_0000_0000_0000_0000_0000_0001));
    pub const LEATHER_CHEST: ItemDefinitionId =
        ItemDefinitionId(Uuid::from_u128(0x0000_0001_0000_0000_0000_0000_0000_0002));
    pub const HEALTH_POTION: ItemDefinitionId =
        ItemDefinitionId(Uuid::from_u128(0x0000_0001_0000_0000_0000_0000_0000_0003));
    pub const WOLF_PELT: ItemDefinitionId =
        ItemDefinitionId(Uuid::from_u128(0x0000_0001_0000_0000_0000_0000_0000_0004));
    pub const DRAGON_RING: ItemDefinitionId =
        ItemDefinitionId(Uuid::from_u128(0x0000_0001_0000_0000_0000_0000_0000_0005));
}

/// In-memory registry of static `ItemDefinition` records
#[derive(Debug, Clone, Default)]
pub struct ItemDatabase {
    definitions: HashMap<ItemDefinitionId, ItemDefinition>,
}

impl ItemDatabase {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an `ItemDatabase` pre-populated with standard starter items.
    pub fn with_starter_items() -> Self {
        let mut db = Self::new();
        db.register(ItemDefinition {
            id: starter_ids::IRON_SWORD,
            name: "Iron Sword".to_string(),
            description: "A reliable iron blade.".to_string(),
            quality: ItemQuality::Common,
            item_type: ItemType::Weapon(WeaponType::Sword),
            equipment_slot: Some(EquipmentSlot::MainHand),
            stack_size: 1,
            level_required: 1,
            stats: ItemStats {
                attack_power: 12,
                crit_chance: 0.02,
                attack_speed_modifier: 1.1,
                ..Default::default()
            },
            sell_price: 25,
            icon: "icons/iron_sword.png".to_string(),
        });
        db.register(ItemDefinition {
            id: starter_ids::LEATHER_CHEST,
            name: "Leather Armor".to_string(),
            description: "Supple leather chestplate.".to_string(),
            quality: ItemQuality::Uncommon,
            item_type: ItemType::Armor(ArmorType::Chestplate),
            equipment_slot: Some(EquipmentSlot::Chest),
            stack_size: 1,
            level_required: 1,
            stats: ItemStats {
                health_bonus: 30,
                defense: 8,
                ..Default::default()
            },
            sell_price: 40,
            icon: "icons/leather_chest.png".to_string(),
        });
        db.register(ItemDefinition {
            id: starter_ids::HEALTH_POTION,
            name: "Health Potion".to_string(),
            description: "Restores 50 health.".to_string(),
            quality: ItemQuality::Common,
            item_type: ItemType::Consumable(crate::types::ConsumableType::HealthPotion),
            equipment_slot: None,
            stack_size: 20,
            level_required: 1,
            stats: ItemStats::default(),
            sell_price: 5,
            icon: "icons/health_potion.png".to_string(),
        });
        db.register(ItemDefinition {
            id: starter_ids::WOLF_PELT,
            name: "Wolf Pelt".to_string(),
            description: "Trophy material from a wild wolf.".to_string(),
            quality: ItemQuality::Common,
            item_type: ItemType::Material,
            equipment_slot: None,
            stack_size: 50,
            level_required: 1,
            stats: ItemStats::default(),
            sell_price: 3,
            icon: "icons/wolf_pelt.png".to_string(),
        });
        db.register(ItemDefinition {
            id: starter_ids::DRAGON_RING,
            name: "Dragon Band".to_string(),
            description: "A legendary ring imbued with ancient power.".to_string(),
            quality: ItemQuality::Legendary,
            item_type: ItemType::Armor(ArmorType::Shield),
            equipment_slot: Some(EquipmentSlot::RingLeft),
            stack_size: 1,
            level_required: 10,
            stats: ItemStats {
                health_bonus: 100,
                mana_bonus: 50,
                attack_power: 25,
                crit_chance: 0.08,
                ..Default::default()
            },
            sell_price: 500,
            icon: "icons/dragon_ring.png".to_string(),
        });
        db
    }

    pub fn register(&mut self, def: ItemDefinition) {
        self.definitions.insert(def.id, def);
    }

    pub fn get(&self, id: &ItemDefinitionId) -> Option<&ItemDefinition> {
        self.definitions.get(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ring_accepts_both_ring_slots() {
        let db = ItemDatabase::with_starter_items();
        let ring = db.get(&starter_ids::DRAGON_RING).unwrap();
        assert!(ring.accepts_slot(EquipmentSlot::RingLeft));
        assert!(ring.accepts_slot(EquipmentSlot::RingRight));
        assert!(!ring.accepts_slot(EquipmentSlot::Head));
    }

    #[test]
    fn test_enchantments_add_to_item_stats() {
        let db = ItemDatabase::with_starter_items();
        let sword_def = db.get(&starter_ids::IRON_SWORD).unwrap();
        let mut sword = ItemInstance::new(starter_ids::IRON_SWORD, 1);
        sword.enchantments.push(Enchantment {
            name: "Sharpness".to_string(),
            stats: ItemStats {
                attack_power: 5,
                ..Default::default()
            },
        });
        let total = sword.total_stats(sword_def);
        assert_eq!(total.attack_power, 17);
    }
}
