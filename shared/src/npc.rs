//! NPC & AI System Module / Módulo de NPC e Inteligencia Artificial
//! ==================================================================
//! NPC definitions, AI state machine (patrol, aggro, chase, return, respawn),
//! branching dialogue trees, and merchant shop buying/selling.
//! See Requirements: 7.1–7.7

use crate::character::Character;
use crate::errors::{GameError, GameResult};
use crate::items::{ItemDatabase, ItemInstance};
use crate::types::{AIState, EntityId, ItemDefinitionId, NpcId, NpcType, Position3D, QuestId};
use crate::utils::game::{AGGRO_RANGE, CHASE_RANGE, NPC_RESPAWN_TIME};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Runtime NPC entity in the game world / Instancia de NPC en el mundo
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NpcInstance {
    pub id: EntityId,
    pub npc_id: NpcId,
    pub name: String,
    pub npc_type: NpcType,
    pub position: Position3D,
    pub spawn_point: Position3D,
    pub max_health: u32,
    pub current_health: u32,
    pub attack_power: u32,
    pub defense: u32,
    pub move_speed: f32,
}

impl NpcInstance {
    pub fn is_hostile(&self) -> bool {
        matches!(self.npc_type, NpcType::Monster | NpcType::Boss)
    }
}

/// AI controller driving patrol, aggro/chase/leash, attack, and respawn behavior.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AIController {
    pub npc_id: EntityId,
    pub state: AIState,
    pub patrol_path: Vec<Position3D>,
    pub current_patrol_index: usize,
    pub aggro_range: f32,
    /// Chase/leash range (aggro_range + 5 tiles per Requirement 7.4)
    pub chase_range: f32,
    pub attack_range: f32,
    pub target_entity: Option<EntityId>,
    /// Configurable respawn timer in seconds (default 60s per Requirement 7.7)
    pub respawn_duration_secs: f32,
    pub respawn_timer_secs: Option<f32>,
}

impl AIController {
    pub fn new(npc_id: EntityId, patrol_path: Vec<Position3D>) -> Self {
        let initial_state = if patrol_path.is_empty() {
            AIState::Idle
        } else {
            AIState::Patrolling
        };
        Self {
            npc_id,
            state: initial_state,
            patrol_path,
            current_patrol_index: 0,
            aggro_range: AGGRO_RANGE,
            chase_range: CHASE_RANGE,
            attack_range: 2.0,
            target_entity: None,
            respawn_duration_secs: NPC_RESPAWN_TIME as f32,
            respawn_timer_secs: None,
        }
    }

    /// Transition NPC into Dead state and start respawn countdown.
    pub fn on_death(&mut self, npc: &mut NpcInstance) {
        npc.current_health = 0;
        self.state = AIState::Dead;
        self.target_entity = None;
        self.respawn_timer_secs = Some(self.respawn_duration_secs.max(0.0));
    }

    /// Step AI state machine forward by `dt_secs`.
    pub fn update(
        &mut self,
        npc: &mut NpcInstance,
        dt_secs: f32,
        players: &[(EntityId, Position3D)],
    ) {
        match self.state {
            AIState::Dead => {
                if let Some(rem) = &mut self.respawn_timer_secs {
                    *rem -= dt_secs;
                    if *rem <= 0.0 {
                        self.respawn_timer_secs = None;
                        npc.current_health = npc.max_health;
                        npc.position = npc.spawn_point;
                        self.current_patrol_index = 0;
                        self.state = if self.patrol_path.is_empty() {
                            AIState::Idle
                        } else {
                            AIState::Patrolling
                        };
                    }
                }
            }
            AIState::Idle => {
                if npc.is_hostile() {
                    if let Some((pid, ppos)) = self.find_nearest_player_in_aggro(npc, players) {
                        self.target_entity = Some(pid);
                        self.state = if npc.position.distance_to(&ppos) <= self.attack_range {
                            AIState::Attacking
                        } else {
                            AIState::Chasing
                        };
                        return;
                    }
                }
                if !self.patrol_path.is_empty() {
                    self.state = AIState::Patrolling;
                }
            }
            AIState::Patrolling => {
                if npc.is_hostile() {
                    if let Some((pid, ppos)) = self.find_nearest_player_in_aggro(npc, players) {
                        self.target_entity = Some(pid);
                        self.state = if npc.position.distance_to(&ppos) <= self.attack_range {
                            AIState::Attacking
                        } else {
                            AIState::Chasing
                        };
                        return;
                    }
                }
                if let Some(&waypoint) = self.patrol_path.get(self.current_patrol_index) {
                    if step_towards(&mut npc.position, waypoint, npc.move_speed * dt_secs) {
                        self.current_patrol_index =
                            (self.current_patrol_index + 1) % self.patrol_path.len();
                    }
                } else {
                    self.state = AIState::Idle;
                }
            }
            AIState::Chasing | AIState::Attacking => {
                let target_pos = self
                    .target_entity
                    .and_then(|tid| players.iter().find(|(id, _)| *id == tid).map(|(_, p)| *p));

                let Some(tpos) = target_pos else {
                    self.target_entity = None;
                    self.state = AIState::Returning;
                    return;
                };

                // Requirement 7.4: return if target moves beyond aggro range + 5 tiles (from spawn or NPC)
                if npc.spawn_point.distance_to(&tpos) > self.chase_range
                    && npc.position.distance_to(&tpos) > self.chase_range
                {
                    self.target_entity = None;
                    self.state = AIState::Returning;
                    return;
                }

                let dist = npc.position.distance_to(&tpos);
                if dist <= self.attack_range {
                    self.state = AIState::Attacking;
                } else {
                    self.state = AIState::Chasing;
                    step_towards(&mut npc.position, tpos, npc.move_speed * dt_secs);
                }
            }
            AIState::Returning => {
                let home = self
                    .patrol_path
                    .get(self.current_patrol_index)
                    .copied()
                    .unwrap_or(npc.spawn_point);
                if step_towards(&mut npc.position, home, npc.move_speed * dt_secs) {
                    self.state = if self.patrol_path.is_empty() {
                        AIState::Idle
                    } else {
                        AIState::Patrolling
                    };
                }
            }
        }
    }

    fn find_nearest_player_in_aggro(
        &self,
        npc: &NpcInstance,
        players: &[(EntityId, Position3D)],
    ) -> Option<(EntityId, Position3D)> {
        players
            .iter()
            .filter(|(_, pos)| npc.position.distance_to(pos) <= self.aggro_range)
            .min_by(|(_, a), (_, b)| {
                npc.position
                    .distance_to(a)
                    .total_cmp(&npc.position.distance_to(b))
            })
            .copied()
    }
}

fn step_towards(current: &mut Position3D, target: Position3D, max_step: f32) -> bool {
    let dist = current.distance_to(&target);
    if dist <= 0.5 || max_step >= dist {
        *current = target;
        return true;
    }
    let ratio = (max_step / dist).clamp(0.0, 1.0);
    let dx = (target.x - current.x) as f32 * ratio;
    let dy = (target.y - current.y) as f32 * ratio;
    let dz = (target.z - current.z) * ratio;
    current.x += dx.round() as i32;
    current.y += dy.round() as i32;
    current.z += dz;
    current.x == target.x && current.y == target.y
}

/// Single branching option in an NPC dialogue node
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueOption {
    pub label: String,
    pub next_node_id: Option<String>,
    pub offer_quest: Option<QuestId>,
}

/// Dialogue node with NPC text and player response branches
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueNode {
    pub id: String,
    pub text: String,
    pub options: Vec<DialogueOption>,
}

/// Branching dialogue tree (Requirement 7.5)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueTree {
    pub root_node_id: String,
    pub nodes: HashMap<String, DialogueNode>,
}

impl DialogueTree {
    pub fn get_node(&self, id: &str) -> Option<&DialogueNode> {
        self.nodes.get(id)
    }

    /// Advance from `current_node_id` using `option_index`, returning the next node (or `None` if dialogue ends).
    pub fn choose_option(
        &self,
        current_node_id: &str,
        option_index: usize,
    ) -> Option<(&DialogueOption, Option<&DialogueNode>)> {
        let node = self.nodes.get(current_node_id)?;
        let opt = node.options.get(option_index)?;
        let next = opt
            .next_node_id
            .as_deref()
            .and_then(|nid| self.nodes.get(nid));
        Some((opt, next))
    }
}

/// Merchant shop inventory and buy/sell operations (Requirement 7.6)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MerchantShop {
    pub npc_id: NpcId,
    /// `(ItemDefinitionId, buy_price)` pairs sold by the merchant
    pub items_for_sale: Vec<(ItemDefinitionId, u32)>,
}

impl MerchantShop {
    pub fn new(npc_id: NpcId, items_for_sale: Vec<(ItemDefinitionId, u32)>) -> Self {
        Self {
            npc_id,
            items_for_sale,
        }
    }

    /// Purchase `quantity` of `item_id`, deducting gold and adding items to `character.inventory`.
    /// Returns total gold spent.
    pub fn buy_item(
        &self,
        character: &mut Character,
        item_id: ItemDefinitionId,
        quantity: u32,
        db: &ItemDatabase,
    ) -> GameResult<u64> {
        if quantity == 0 {
            return Ok(0);
        }
        let &(_, unit_price) = self
            .items_for_sale
            .iter()
            .find(|(id, _)| *id == item_id)
            .ok_or_else(|| GameError::ItemNotFound("Item not sold by merchant".to_string()))?;

        let total_cost = (unit_price as u64).saturating_mul(quantity as u64);
        if character.inventory.gold < total_cost {
            return Err(GameError::InsufficientPermissions(
                "Insufficient gold".to_string(),
            ));
        }

        // Add item first so InventoryFull rolls back cleanly without taking gold
        character
            .inventory
            .add_item(ItemInstance::new(item_id, quantity), db)?;
        character.inventory.spend_gold(total_cost)?;
        Ok(total_cost)
    }

    /// Sell `quantity` from `inv_slot`, granting `sell_price * quantity` gold.
    /// Returns gold earned.
    pub fn sell_item(
        &self,
        character: &mut Character,
        inv_slot: usize,
        quantity: u32,
        db: &ItemDatabase,
    ) -> GameResult<u64> {
        let removed = character.inventory.remove_item(inv_slot, quantity)?;
        let unit_sell = db
            .get(&removed.definition_id)
            .map(|d| d.sell_price)
            .unwrap_or(1);
        let gold_earned = (unit_sell as u64).saturating_mul(removed.quantity as u64);
        character.inventory.add_gold(gold_earned);
        Ok(gold_earned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::starter_ids;
    use crate::types::{AccountId, Attributes, Class, Race};

    fn test_monster(spawn: Position3D) -> NpcInstance {
        NpcInstance {
            id: EntityId::new(),
            npc_id: NpcId::new(),
            name: "Goblin".to_string(),
            npc_type: NpcType::Monster,
            position: spawn,
            spawn_point: spawn,
            max_health: 100,
            current_health: 100,
            attack_power: 12,
            defense: 4,
            move_speed: 5.0,
        }
    }

    #[test]
    fn test_ai_patrol_aggro_leash_and_respawn() {
        let spawn = Position3D::new(0, 0, 0.0);
        let mut npc = test_monster(spawn);
        let mut ai = AIController::new(
            npc.id,
            vec![Position3D::new(5, 0, 0.0), Position3D::new(0, 0, 0.0)],
        );

        // Patrols toward waypoint when no players nearby
        ai.update(&mut npc, 1.0, &[]);
        assert_eq!(ai.state, AIState::Patrolling);
        assert!(npc.position.x > 0);

        // Player enters aggro range (<= 10 tiles) -> Chasing
        let player = EntityId::new();
        ai.update(&mut npc, 0.5, &[(player, Position3D::new(8, 0, 0.0))]);
        assert_eq!(ai.state, AIState::Chasing);

        // Player moves beyond aggro_range + 5 (15 tiles) -> Returning
        ai.update(&mut npc, 0.5, &[(player, Position3D::new(30, 0, 0.0))]);
        assert_eq!(ai.state, AIState::Returning);

        // Kill NPC -> Dead, respawns after 60 seconds at spawn_point with full HP
        ai.on_death(&mut npc);
        assert_eq!(ai.state, AIState::Dead);
        ai.update(&mut npc, 30.0, &[]);
        assert_eq!(ai.state, AIState::Dead);
        ai.update(&mut npc, 31.0, &[]);
        assert_eq!(ai.state, AIState::Patrolling);
        assert_eq!(npc.current_health, 100);
        assert_eq!(npc.position, spawn);
    }

    #[test]
    fn test_dialogue_tree_and_merchant_shop() {
        let qid = QuestId::new();
        let mut nodes = HashMap::new();
        nodes.insert(
            "root".to_string(),
            DialogueNode {
                id: "root".to_string(),
                text: "Hello traveler!".to_string(),
                options: vec![
                    DialogueOption {
                        label: "Need any help?".to_string(),
                        next_node_id: Some("quest".to_string()),
                        offer_quest: Some(qid),
                    },
                    DialogueOption {
                        label: "Goodbye".to_string(),
                        next_node_id: None,
                        offer_quest: None,
                    },
                ],
            },
        );
        nodes.insert(
            "quest".to_string(),
            DialogueNode {
                id: "quest".to_string(),
                text: "Clear the cave!".to_string(),
                options: vec![],
            },
        );
        let tree = DialogueTree {
            root_node_id: "root".to_string(),
            nodes,
        };
        let (opt, next) = tree.choose_option("root", 0).unwrap();
        assert_eq!(opt.offer_quest, Some(qid));
        assert_eq!(next.unwrap().id, "quest");

        let db = ItemDatabase::with_starter_items();
        let attrs = Attributes {
            strength: 25,
            dexterity: 15,
            intelligence: 15,
            constitution: 25,
            wisdom: 10,
            charisma: 10,
        };
        let mut ch =
            Character::create(AccountId::new(), "Buyer", Race::Human, Class::Warrior, attrs)
                .unwrap();
        ch.inventory.add_gold(100);

        let shop = MerchantShop::new(NpcId::new(), vec![(starter_ids::HEALTH_POTION, 10)]);
        let spent = shop
            .buy_item(&mut ch, starter_ids::HEALTH_POTION, 3, &db)
            .unwrap();
        assert_eq!(spent, 30);
        assert_eq!(ch.inventory.gold, 70);
        assert_eq!(ch.inventory.total_quantity(&starter_ids::HEALTH_POTION), 3);

        let earned = shop.sell_item(&mut ch, 0, 2, &db).unwrap();
        assert_eq!(earned, 10); // sell_price 5 * 2
        assert_eq!(ch.inventory.gold, 80);
    }
}
