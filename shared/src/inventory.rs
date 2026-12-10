//! Inventory System Module / Módulo del Sistema de Inventario
//! ============================================================
//! 20-slot character inventory with stacking, slot movement, adjacent stack combining,
//! gold storage, pickup range checks, and context menus.
//! See Requirements: 3.7, 5.1, 5.2, 5.4, 5.7, 5.8

use crate::errors::{GameError, GameResult};
use crate::items::{ItemDatabase, ItemInstance};
use crate::types::{ItemDefinitionId, ItemType, Position2D};
use crate::utils::game::INTERACTION_RANGE;
use serde::{Deserialize, Serialize};

/// Default minimum inventory capacity (20 slots) / Capacidad mínima por defecto
pub const DEFAULT_INVENTORY_SLOTS: usize = 20;

/// Context menu actions available for an inventory item / Opciones de menú contextual
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemContextAction {
    Use,
    Equip,
    Drop,
    Trade,
}

/// Determine available right-click context menu actions for an item.
pub fn available_context_actions(
    item: &ItemInstance,
    db: &ItemDatabase,
) -> Vec<ItemContextAction> {
    let mut actions = Vec::new();
    if let Some(def) = db.get(&item.definition_id) {
        match def.item_type {
            ItemType::Consumable(_) => actions.push(ItemContextAction::Use),
            ItemType::Weapon(_) | ItemType::Armor(_) => actions.push(ItemContextAction::Equip),
            ItemType::QuestItem | ItemType::Material => {}
        }
        if !matches!(def.item_type, ItemType::QuestItem) {
            actions.push(ItemContextAction::Drop);
            actions.push(ItemContextAction::Trade);
        }
    } else {
        actions.push(ItemContextAction::Drop);
    }
    actions
}

/// Check if a character at `character_pos` is within pickup range (3 tiles) of `item_pos`.
pub fn can_pick_up(character_pos: &Position2D, item_pos: &Position2D) -> bool {
    character_pos.in_range(item_pos, INTERACTION_RANGE)
}

/// 20-slot character inventory with gold storage / Inventario de 20 ranuras con oro
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    pub slots: Vec<Option<ItemInstance>>,
    pub max_slots: usize,
    pub gold: u64,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new()
    }
}

impl Inventory {
    /// Create a new 20-slot inventory with 0 gold.
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_INVENTORY_SLOTS)
    }

    /// Create an inventory enforcing at least `DEFAULT_INVENTORY_SLOTS` (20) slots.
    pub fn with_capacity(slots: usize) -> Self {
        let cap = slots.max(DEFAULT_INVENTORY_SLOTS);
        Self {
            slots: vec![None; cap],
            max_slots: cap,
            gold: 0,
        }
    }

    /// Count currently occupied slots.
    pub fn used_slots(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// Count total quantity of `def_id` across all slots.
    pub fn total_quantity(&self, def_id: &ItemDefinitionId) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|item| &item.definition_id == def_id)
            .map(|item| item.quantity)
            .sum()
    }

    /// Add an item atomically, stacking onto partial stacks up to `stack_size` and
    /// allocating empty slots for any overflow. Returns `InventoryFull` without mutating
    /// if there is insufficient capacity.
    pub fn add_item(&mut self, item: ItemInstance, db: &ItemDatabase) -> GameResult<()> {
        if item.quantity == 0 {
            return Ok(());
        }

        let def = db
            .get(&item.definition_id)
            .ok_or_else(|| GameError::ItemNotFound(format!("{:?}", item.definition_id)))?;
        let stack_size = def.stack_size.max(1);

        // Dry-run capacity calculation before mutating state
        let mut remaining = item.quantity;
        if stack_size > 1 {
            for existing in self.slots.iter().flatten() {
                if existing.definition_id == item.definition_id && existing.quantity < stack_size {
                    let space = stack_size - existing.quantity;
                    remaining = remaining.saturating_sub(space);
                    if remaining == 0 {
                        break;
                    }
                }
            }
        }

        if remaining > 0 {
            let empty_slots = self.slots.iter().filter(|s| s.is_none()).count();
            let slots_needed = remaining.div_ceil(stack_size) as usize;
            if slots_needed > empty_slots {
                return Err(GameError::InventoryFull);
            }
        }

        // Apply mutations now that we know everything fits
        let mut to_add = item.quantity;
        if stack_size > 1 {
            for slot in &mut self.slots {
                if to_add == 0 {
                    break;
                }
                if let Some(existing) = slot {
                    if existing.definition_id == item.definition_id
                        && existing.quantity < stack_size
                    {
                        let add_here = (stack_size - existing.quantity).min(to_add);
                        existing.quantity += add_here;
                        to_add -= add_here;
                    }
                }
            }
        }

        let mut first_new = true;
        for slot in &mut self.slots {
            if to_add == 0 {
                break;
            }
            if slot.is_none() {
                let chunk = to_add.min(stack_size);
                let new_instance = if first_new {
                    first_new = false;
                    ItemInstance {
                        instance_id: item.instance_id,
                        definition_id: item.definition_id,
                        quantity: chunk,
                        durability: item.durability,
                        enchantments: item.enchantments.clone(),
                    }
                } else {
                    ItemInstance {
                        instance_id: crate::types::ItemInstanceId::new(),
                        definition_id: item.definition_id,
                        quantity: chunk,
                        durability: item.durability,
                        enchantments: item.enchantments.clone(),
                    }
                };
                *slot = Some(new_instance);
                to_add -= chunk;
            }
        }

        Ok(())
    }

    /// Remove up to `quantity` from `slot_idx` and return the removed `ItemInstance`.
    pub fn remove_item(&mut self, slot_idx: usize, quantity: u32) -> GameResult<ItemInstance> {
        let slot = self
            .slots
            .get_mut(slot_idx)
            .ok_or_else(|| GameError::ItemNotFound(format!("Invalid slot {}", slot_idx)))?;
        let existing = slot
            .as_mut()
            .ok_or_else(|| GameError::ItemNotFound(format!("Empty slot {}", slot_idx)))?;

        if quantity == 0 || quantity > existing.quantity {
            return Err(GameError::ItemNotFound(format!(
                "Requested quantity {} unavailable (has {})",
                quantity, existing.quantity
            )));
        }

        if quantity == existing.quantity {
            Ok(slot.take().unwrap())
        } else {
            existing.quantity -= quantity;
            Ok(ItemInstance {
                instance_id: crate::types::ItemInstanceId::new(),
                definition_id: existing.definition_id,
                quantity,
                durability: existing.durability,
                enchantments: existing.enchantments.clone(),
            })
        }
    }

    /// Drag/move an item from `from_slot` to `to_slot`, stacking when compatible or swapping.
    pub fn move_item(
        &mut self,
        from_slot: usize,
        to_slot: usize,
        db: &ItemDatabase,
    ) -> GameResult<()> {
        if from_slot >= self.max_slots || to_slot >= self.max_slots {
            return Err(GameError::ItemNotFound("Slot index out of bounds".to_string()));
        }
        if from_slot == to_slot {
            return Ok(());
        }

        let Some(from_item) = self.slots[from_slot].take() else {
            return Err(GameError::ItemNotFound(format!("Empty source slot {}", from_slot)));
        };

        match self.slots[to_slot].as_mut() {
            None => {
                self.slots[to_slot] = Some(from_item);
            }
            Some(dest_item) => {
                let stack_size = db
                    .get(&from_item.definition_id)
                    .map(|d| d.stack_size.max(1))
                    .unwrap_or(1);

                if dest_item.definition_id == from_item.definition_id
                    && stack_size > 1
                    && dest_item.quantity < stack_size
                {
                    let transfer = (stack_size - dest_item.quantity).min(from_item.quantity);
                    dest_item.quantity += transfer;
                    let leftover = from_item.quantity - transfer;
                    if leftover > 0 {
                        let mut remaining_item = from_item;
                        remaining_item.quantity = leftover;
                        self.slots[from_slot] = Some(remaining_item);
                    }
                } else {
                    let prev_dest = self.slots[to_slot].replace(from_item);
                    self.slots[from_slot] = prev_dest;
                }
            }
        }

        Ok(())
    }

    /// Combine two adjacent inventory slots (`slot_a` and `slot_b`) if they hold the same
    /// stackable item type (Requirement 5.4). Returns `true` if any quantity was combined.
    pub fn combine_adjacent_stacks(
        &mut self,
        slot_a: usize,
        slot_b: usize,
        db: &ItemDatabase,
    ) -> GameResult<bool> {
        if slot_a.abs_diff(slot_b) != 1 || slot_a >= self.max_slots || slot_b >= self.max_slots {
            return Err(GameError::ItemNotFound("Slots are not adjacent".to_string()));
        }

        let (Some(a), Some(b)) = (&self.slots[slot_a], &self.slots[slot_b]) else {
            return Ok(false);
        };
        if a.definition_id != b.definition_id {
            return Ok(false);
        }
        let stack_size = db
            .get(&a.definition_id)
            .map(|d| d.stack_size)
            .unwrap_or(1);
        if stack_size <= 1 || a.quantity >= stack_size {
            return Ok(false);
        }

        let space = stack_size - a.quantity;
        let move_amt = space.min(b.quantity);
        self.slots[slot_a].as_mut().unwrap().quantity += move_amt;
        let new_b_qty = self.slots[slot_b].as_ref().unwrap().quantity - move_amt;
        if new_b_qty == 0 {
            self.slots[slot_b] = None;
        } else {
            self.slots[slot_b].as_mut().unwrap().quantity = new_b_qty;
        }
        Ok(move_amt > 0)
    }

    /// Add gold safely (saturating on u64 overflow).
    pub fn add_gold(&mut self, amount: u64) {
        self.gold = self.gold.saturating_add(amount);
    }

    /// Spend gold, returning an error if insufficient funds.
    pub fn spend_gold(&mut self, amount: u64) -> GameResult<()> {
        if self.gold < amount {
            return Err(GameError::InsufficientPermissions(
                "Insufficient gold".to_string(),
            ));
        }
        self.gold -= amount;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::starter_ids;
    use proptest::prelude::*;

    #[test]
    fn test_pickup_range_and_context_menu() {
        assert!(can_pick_up(&Position2D::new(10, 10), &Position2D::new(12, 11)));
        assert!(!can_pick_up(&Position2D::new(10, 10), &Position2D::new(14, 10)));

        let db = ItemDatabase::with_starter_items();
        let potion = ItemInstance::new(starter_ids::HEALTH_POTION, 2);
        let actions = available_context_actions(&potion, &db);
        assert!(actions.contains(&ItemContextAction::Use));
        assert!(actions.contains(&ItemContextAction::Drop));
        assert!(actions.contains(&ItemContextAction::Trade));

        let sword = ItemInstance::new(starter_ids::IRON_SWORD, 1);
        assert!(available_context_actions(&sword, &db).contains(&ItemContextAction::Equip));
    }

    #[test]
    fn test_combine_adjacent_stacks_and_gold() {
        let db = ItemDatabase::with_starter_items();
        let mut inv = Inventory::new();
        inv.slots[0] = Some(ItemInstance::new(starter_ids::HEALTH_POTION, 12));
        inv.slots[1] = Some(ItemInstance::new(starter_ids::HEALTH_POTION, 10));

        assert!(inv.combine_adjacent_stacks(0, 1, &db).unwrap());
        assert_eq!(inv.slots[0].as_ref().unwrap().quantity, 20);
        assert_eq!(inv.slots[1].as_ref().unwrap().quantity, 2);

        inv.add_gold(150);
        assert!(inv.spend_gold(100).is_ok());
        assert_eq!(inv.gold, 50);
        assert!(inv.spend_gold(100).is_err());
    }

    // Property 6: Inventory Capacity
    // Validates: Requirements 3.7, 5.1
    proptest! {
        #[test]
        fn proptest_inventory_capacity(item_count in 1usize..30) {
            let db = ItemDatabase::with_starter_items();
            let mut inv = Inventory::new();
            let mut expected_swords = 0u32;

            for _ in 0..item_count {
                let res = inv.add_item(ItemInstance::new(starter_ids::IRON_SWORD, 1), &db);
                if expected_swords < DEFAULT_INVENTORY_SLOTS as u32 {
                    prop_assert!(res.is_ok());
                    expected_swords += 1;
                } else {
                    prop_assert!(matches!(res, Err(GameError::InventoryFull)));
                }
            }

            prop_assert!(inv.slots.len() == DEFAULT_INVENTORY_SLOTS);
            prop_assert!(inv.used_slots() <= DEFAULT_INVENTORY_SLOTS);
            prop_assert_eq!(inv.total_quantity(&starter_ids::IRON_SWORD), expected_swords);
        }

        // Property 7: Item Stacking
        // Validates: Requirements 5.2
        #[test]
        fn proptest_item_stacking(qty_a in 1u32..=20, qty_b in 1u32..=20) {
            let db = ItemDatabase::with_starter_items();
            let stack_size = db.get(&starter_ids::HEALTH_POTION).unwrap().stack_size;
            let mut inv = Inventory::new();

            inv.add_item(ItemInstance::new(starter_ids::HEALTH_POTION, qty_a), &db).unwrap();
            inv.add_item(ItemInstance::new(starter_ids::HEALTH_POTION, qty_b), &db).unwrap();

            let total = qty_a + qty_b;
            prop_assert_eq!(inv.total_quantity(&starter_ids::HEALTH_POTION), total);
            prop_assert_eq!(inv.slots[0].as_ref().unwrap().quantity, total.min(stack_size));
            if total <= stack_size {
                prop_assert_eq!(inv.used_slots(), 1);
            } else {
                prop_assert_eq!(inv.used_slots(), 2);
                prop_assert_eq!(inv.slots[1].as_ref().unwrap().quantity, total - stack_size);
            }
        }
    }
}
