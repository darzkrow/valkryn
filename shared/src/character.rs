//! Character & Equipment System / Sistema de Personaje y Equipamiento
//! ===================================================================
//! Races, classes, 6 attributes, derived stats, character creation validation,
//! level-up progression, and equipment slot stat bonuses.
//! See Requirements: 3.1–3.9, 5.3, 5.6

use crate::errors::{GameError, GameResult, ValidationError, ValidationResult};
use crate::inventory::Inventory;
use crate::items::{ItemDatabase, ItemInstance, ItemStats};
use crate::types::{
    AccountId, Attributes, CharacterId, CharacterState, Class, DerivedStats, EquipmentSlot,
    Position3D, Race, ZoneId,
};
use crate::utils::game::{
    LEVEL_UP_BONUS, MAX_ATTRIBUTE, MIN_ATTRIBUTE, STARTING_ATTRIBUTE_POINTS,
};
use crate::utils::validate_character_name;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

impl Attributes {
    /// Sum of all six attributes / Suma de los seis atributos
    pub fn total_points(&self) -> u32 {
        self.strength as u32
            + self.dexterity as u32
            + self.intelligence as u32
            + self.constitution as u32
            + self.wisdom as u32
            + self.charisma as u32
    }

    /// Validate starting character attribute distribution:
    /// - Each attribute must be in `[5, 50]`
    /// - Total points must equal `100`
    pub fn validate_starting_distribution(&self) -> ValidationResult<()> {
        let vals = [
            self.strength,
            self.dexterity,
            self.intelligence,
            self.constitution,
            self.wisdom,
            self.charisma,
        ];
        if vals
            .iter()
            .any(|&v| v < MIN_ATTRIBUTE || v > MAX_ATTRIBUTE)
        {
            return Err(ValidationError::AttributeOutOfRange);
        }
        if self.total_points() != STARTING_ATTRIBUTE_POINTS {
            return Err(ValidationError::AttributePointsNot100);
        }
        Ok(())
    }
}

impl DerivedStats {
    /// Apply item/enchantment stat bonuses directly onto derived stats.
    pub fn apply_item_bonuses(&mut self, bonus: &ItemStats) {
        self.max_health = self.max_health.saturating_add_signed(bonus.health_bonus);
        self.max_mana = self.max_mana.saturating_add_signed(bonus.mana_bonus);
        self.max_stamina = self.max_stamina.saturating_add_signed(bonus.stamina_bonus);
        self.attack_power = self.attack_power.saturating_add_signed(bonus.attack_power);
        self.defense = self.defense.saturating_add_signed(bonus.defense);
        self.crit_chance = (self.crit_chance + bonus.crit_chance).clamp(0.0, 1.0);
    }
}

/// Enforce race/class restrictions (Task 4.3).
/// Humans and Elves can choose any class; Dwarves and Orcs cannot be Mages.
pub fn is_race_class_allowed(race: Race, class: Class) -> bool {
    match race {
        Race::Human | Race::Elf => true,
        Race::Dwarf | Race::Orc => !matches!(class, Class::Mage),
    }
}

/// Equipped items mapped by `EquipmentSlot` / Ranuras de equipamiento
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Equipment {
    pub slots: HashMap<EquipmentSlot, ItemInstance>,
}

impl Equipment {
    pub fn new() -> Self {
        Self::default()
    }

    /// Equip an item into `slot`, validating slot compatibility and character level requirement.
    /// Returns the previously equipped item (if any).
    pub fn equip(
        &mut self,
        slot: EquipmentSlot,
        item: ItemInstance,
        character_level: u32,
        db: &ItemDatabase,
    ) -> GameResult<Option<ItemInstance>> {
        let def = db
            .get(&item.definition_id)
            .ok_or_else(|| GameError::ItemNotFound(format!("{:?}", item.definition_id)))?;

        if !def.accepts_slot(slot) {
            return Err(GameError::InvalidEquipmentSlot(format!(
                "{} cannot be equipped in {:?}",
                def.name, slot
            )));
        }

        if character_level < def.level_required {
            return Err(GameError::LevelRequirementNotMet(format!(
                "{} requires level {} (character is level {})",
                def.name, def.level_required, character_level
            )));
        }

        Ok(self.slots.insert(slot, item))
    }

    /// Unequip the item in `slot`, returning it if present.
    pub fn unequip(&mut self, slot: EquipmentSlot) -> Option<ItemInstance> {
        self.slots.remove(&slot)
    }

    /// Apply stat bonuses from all equipped items (and their enchantments) to `stats`.
    pub fn apply_bonuses(&self, stats: &mut DerivedStats, db: &ItemDatabase) {
        for item in self.slots.values() {
            if let Some(def) = db.get(&item.definition_id) {
                let total = item.total_stats(def);
                stats.apply_item_bonuses(&total);
            }
        }
    }
}

/// Complete player character state / Estado completo del personaje
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: CharacterId,
    pub account_id: AccountId,
    pub name: String,
    pub race: Race,
    pub class: Class,
    pub level: u32,
    pub experience: u64,
    pub experience_required: u64,
    pub unspent_attribute_points: u32,
    pub attributes: Attributes,
    pub derived: DerivedStats,
    pub current_health: u32,
    pub current_mana: u32,
    pub current_stamina: u32,
    pub position: Position3D,
    pub zone_id: Option<ZoneId>,
    pub state: CharacterState,
    pub inventory: Inventory,
    pub equipment: Equipment,
    pub skills: Vec<String>,
}

impl Character {
    /// Create a new level-1 character after validating name, race/class rules, and attributes.
    pub fn create(
        account_id: AccountId,
        name: impl Into<String>,
        race: Race,
        class: Class,
        attributes: Attributes,
    ) -> ValidationResult<Self> {
        let name = name.into();
        if !validate_character_name(&name) {
            return Err(ValidationError::InvalidCharacterName);
        }
        if !is_race_class_allowed(race, class) {
            return Err(ValidationError::InvalidInput(format!(
                "{} cannot be a {}",
                race.name(),
                class.name()
            )));
        }
        attributes.validate_starting_distribution()?;

        let derived = DerivedStats::calculate(&attributes);
        let max_health = derived.max_health;
        let max_mana = derived.max_mana;
        let max_stamina = derived.max_stamina;

        Ok(Self {
            id: CharacterId::new(),
            account_id,
            name,
            race,
            class,
            level: 1,
            experience: 0,
            experience_required: 1000,
            unspent_attribute_points: 0,
            attributes,
            derived,
            current_health: max_health,
            current_mana: max_mana,
            current_stamina: max_stamina,
            position: Position3D::zero(),
            zone_id: None,
            state: CharacterState::Alive,
            inventory: Inventory::new(),
            equipment: Equipment::new(),
            skills: Vec::new(),
        })
    }

    /// Recalculate `derived` from base attributes + equipped items immediately.
    pub fn recalculate_stats(&mut self, db: &ItemDatabase) {
        let mut stats = DerivedStats::calculate(&self.attributes);
        self.equipment.apply_bonuses(&mut stats, db);
        self.derived = stats;
        self.current_health = self.current_health.min(self.derived.max_health);
        self.current_mana = self.current_mana.min(self.derived.max_mana);
        self.current_stamina = self.current_stamina.min(self.derived.max_stamina);
    }

    /// Equip an item from `inv_slot` into `equip_slot`, updating derived stats immediately.
    /// Restores the item if equip validation fails (e.g., level requirement).
    pub fn equip_from_inventory(
        &mut self,
        inv_slot: usize,
        equip_slot: EquipmentSlot,
        db: &ItemDatabase,
    ) -> GameResult<()> {
        let item = self.inventory.remove_item(inv_slot, 1)?;
        match self.equipment.equip(equip_slot, item.clone(), self.level, db) {
            Ok(previous) => {
                if let Some(prev_item) = previous {
                    // Put previously equipped item back into the freed inventory slot
                    if self.inventory.slots[inv_slot].is_none() {
                        self.inventory.slots[inv_slot] = Some(prev_item);
                    } else if let Err(err) = self.inventory.add_item(prev_item.clone(), db) {
                        // Roll back equip if inventory cannot hold swapped item
                        self.equipment.slots.insert(equip_slot, prev_item);
                        let _ = self.inventory.add_item(item, db);
                        return Err(err);
                    }
                }
                self.recalculate_stats(db);
                Ok(())
            }
            Err(err) => {
                // Put item back cleanly in its original slot
                if self.inventory.slots[inv_slot].is_none() {
                    self.inventory.slots[inv_slot] = Some(item);
                } else {
                    let _ = self.inventory.add_item(item, db);
                }
                Err(err)
            }
        }
    }

    /// Unequip an item from `equip_slot` into inventory, updating derived stats immediately.
    pub fn unequip_to_inventory(
        &mut self,
        equip_slot: EquipmentSlot,
        db: &ItemDatabase,
    ) -> GameResult<()> {
        let Some(item) = self.equipment.unequip(equip_slot) else {
            return Err(GameError::ItemNotFound(format!(
                "No item equipped in {:?}",
                equip_slot
            )));
        };

        if let Err(err) = self.inventory.add_item(item.clone(), db) {
            self.equipment.slots.insert(equip_slot, item);
            return Err(err);
        }

        self.recalculate_stats(db);
        Ok(())
    }

    /// Grant experience points, handling one or more level-ups (+5 attribute points per level).
    /// Returns the number of levels gained.
    pub fn grant_experience(&mut self, xp: u64, db: &ItemDatabase) -> u32 {
        self.experience = self.experience.saturating_add(xp);
        let mut levels_gained = 0;

        while self.experience >= self.experience_required {
            self.experience -= self.experience_required;
            self.level += 1;
            levels_gained += 1;
            self.unspent_attribute_points += LEVEL_UP_BONUS as u32;
            self.experience_required = (self.level as u64) * 1000;
        }

        if levels_gained > 0 {
            self.recalculate_stats(db);
            self.current_health = self.derived.max_health;
            self.current_mana = self.derived.max_mana;
            self.current_stamina = self.derived.max_stamina;
        }

        levels_gained
    }

    /// Spend `points` from `unspent_attribute_points` onto a named attribute.
    pub fn spend_attribute_point(
        &mut self,
        attr: &str,
        points: u8,
        db: &ItemDatabase,
    ) -> ValidationResult<()> {
        if points == 0 || (points as u32) > self.unspent_attribute_points {
            return Err(ValidationError::InvalidAttributeDistribution(
                "Not enough unspent attribute points".to_string(),
            ));
        }

        let target = match attr.to_ascii_lowercase().as_str() {
            "strength" | "str" => &mut self.attributes.strength,
            "dexterity" | "dex" => &mut self.attributes.dexterity,
            "intelligence" | "int" => &mut self.attributes.intelligence,
            "constitution" | "con" => &mut self.attributes.constitution,
            "wisdom" | "wis" => &mut self.attributes.wisdom,
            "charisma" | "cha" => &mut self.attributes.charisma,
            _ => {
                return Err(ValidationError::InvalidInput(format!(
                    "Unknown attribute: {}",
                    attr
                )))
            }
        };

        *target = target.saturating_add(points);
        self.unspent_attribute_points -= points as u32;
        self.recalculate_stats(db);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::starter_ids;
    use proptest::prelude::*;

    fn valid_starting_attrs() -> Attributes {
        Attributes {
            strength: 25,
            dexterity: 15,
            intelligence: 15,
            constitution: 25,
            wisdom: 10,
            charisma: 10,
        }
    }

    #[test]
    fn test_character_creation_and_race_class_restrictions() {
        let acct = AccountId::new();
        assert!(Character::create(
            acct,
            "Aragorn",
            Race::Human,
            Class::Warrior,
            valid_starting_attrs()
        )
        .is_ok());

        // Orcs cannot be Mages
        assert!(Character::create(
            acct,
            "Thrall",
            Race::Orc,
            Class::Mage,
            valid_starting_attrs()
        )
        .is_err());

        // Invalid attribute sum
        let bad_attrs = Attributes::default(); // sums to 60
        assert!(matches!(
            Character::create(acct, "Weak", Race::Human, Class::Warrior, bad_attrs),
            Err(ValidationError::AttributePointsNot100)
        ));
    }

    #[test]
    fn test_level_up_grants_5_attribute_points_and_equip_level_check() {
        let db = ItemDatabase::with_starter_items();
        let mut ch = Character::create(
            AccountId::new(),
            "Hero",
            Race::Elf,
            Class::Rogue,
            valid_starting_attrs(),
        )
        .unwrap();

        // Add Dragon Ring (requires level 10) to inventory slot 0
        ch.inventory
            .add_item(ItemInstance::new(starter_ids::DRAGON_RING, 1), &db)
            .unwrap();
        let res = ch.equip_from_inventory(0, EquipmentSlot::RingLeft, &db);
        assert!(matches!(res, Err(GameError::LevelRequirementNotMet(_))));
        // Item remains safely in inventory
        assert_eq!(ch.inventory.total_quantity(&starter_ids::DRAGON_RING), 1);

        let gained = ch.grant_experience(1000, &db);
        assert_eq!(gained, 1);
        assert_eq!(ch.level, 2);
        assert_eq!(ch.unspent_attribute_points, 5);
    }

    // Property 3: Character Attribute Points
    // Validates: Requirements 3.5
    proptest! {
        #[test]
        fn proptest_attribute_distribution(
            str_v in 5u8..=50,
            dex_v in 5u8..=50,
            int_v in 5u8..=50,
            con_v in 5u8..=50,
            wis_v in 5u8..=50,
            cha_v in 5u8..=50,
        ) {
            let attrs = Attributes {
                strength: str_v,
                dexterity: dex_v,
                intelligence: int_v,
                constitution: con_v,
                wisdom: wis_v,
                charisma: cha_v,
            };
            let sum = attrs.total_points();
            if sum == 100 {
                prop_assert!(attrs.validate_starting_distribution().is_ok());
            } else {
                prop_assert!(matches!(
                    attrs.validate_starting_distribution(),
                    Err(ValidationError::AttributePointsNot100)
                ));
            }
        }

        // Property 4: Derived Stat Calculation
        // Validates: Requirements 3.4
        #[test]
        fn proptest_derived_stats(
            str_v in 5u8..=100,
            dex_v in 5u8..=100,
            int_v in 5u8..=100,
            con_v in 5u8..=100,
            wis_v in 5u8..=100,
            cha_v in 5u8..=100,
        ) {
            let attrs = Attributes {
                strength: str_v,
                dexterity: dex_v,
                intelligence: int_v,
                constitution: con_v,
                wisdom: wis_v,
                charisma: cha_v,
            };
            let derived = DerivedStats::calculate(&attrs);
            prop_assert_eq!(derived.max_health, (con_v as u32) * 10);
            prop_assert_eq!(derived.max_mana, (int_v as u32) * 10);
            prop_assert_eq!(derived.max_stamina, (dex_v as u32) * 10);
        }

        // Property 12: Equipment Stat Application
        // Validates: Requirements 3.9, 5.3
        #[test]
        fn proptest_equipment_stat_application(
            con_v in 10u8..=40,
            str_v in 10u8..=40,
        ) {
            let db = ItemDatabase::with_starter_items();
            let mut attrs = Attributes {
                strength: str_v,
                dexterity: 10,
                intelligence: 10,
                constitution: con_v,
                wisdom: 10,
                charisma: 10,
            };
            // Adjust wisdom/charisma so total == 100 within [5, 50]
            let used = attrs.strength as i32 + attrs.constitution as i32 + 20;
            let rem = 100 - used;
            prop_assume!(rem >= 10 && rem <= 100);
            let w = (rem / 2).clamp(5, 50) as u8;
            let c = (rem - w as i32) as u8;
            prop_assume!(c >= 5 && c <= 50);
            attrs.wisdom = w;
            attrs.charisma = c;

            let mut ch = Character::create(AccountId::new(), "Tester", Race::Human, Class::Warrior, attrs).unwrap();
            let base_hp = ch.derived.max_health;
            let base_atk = ch.derived.attack_power;
            let base_def = ch.derived.defense;

            ch.inventory.add_item(ItemInstance::new(starter_ids::IRON_SWORD, 1), &db).unwrap();
            ch.inventory.add_item(ItemInstance::new(starter_ids::LEATHER_CHEST, 1), &db).unwrap();

            ch.equip_from_inventory(0, EquipmentSlot::MainHand, &db).unwrap();
            prop_assert_eq!(ch.derived.attack_power, base_atk + 12);

            ch.equip_from_inventory(1, EquipmentSlot::Chest, &db).unwrap();
            prop_assert_eq!(ch.derived.max_health, base_hp + 30);
            prop_assert_eq!(ch.derived.defense, base_def + 8);

            ch.unequip_to_inventory(EquipmentSlot::MainHand, &db).unwrap();
            prop_assert_eq!(ch.derived.attack_power, base_atk);
        }
    }
}
