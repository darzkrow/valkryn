//! Quest System Module / Módulo del Sistema de Misiones
//! ======================================================
//! Quest definitions, prerequisites, objective tracking (kill, collect, talk, reach),
//! rewards, and quest abandonment cleanup.
//! See Requirements: 6.1–6.7

use crate::character::Character;
use crate::errors::{GameError, GameResult};
use crate::items::{ItemDatabase, ItemInstance};
use crate::types::{ItemDefinitionId, NpcId, Position2D, QuestId, ZoneId};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Quest objective variants / Variantes de objetivo de misión
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestObjective {
    KillMonsters {
        monster_id: Uuid,
        count: u32,
    },
    CollectItems {
        item_id: ItemDefinitionId,
        count: u32,
    },
    TalkToNpc {
        npc_id: NpcId,
    },
    ReachLocation {
        zone_id: ZoneId,
        x: i32,
        y: i32,
        radius: i32,
    },
}

impl QuestObjective {
    /// Required target count for completion (`1` for Talk/Reach objectives).
    pub fn required_count(&self) -> u32 {
        match self {
            QuestObjective::KillMonsters { count, .. } => (*count).max(1),
            QuestObjective::CollectItems { count, .. } => (*count).max(1),
            QuestObjective::TalkToNpc { .. } | QuestObjective::ReachLocation { .. } => 1,
        }
    }
}

/// Rewards granted upon completing a quest / Recompensas de misión
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestRewards {
    pub experience: u64,
    pub gold: u32,
    pub items: Vec<(ItemDefinitionId, u32)>,
}

/// Static quest definition / Definición estática de misión
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestDefinition {
    pub id: QuestId,
    pub name: String,
    pub description: String,
    pub giver_npc_id: NpcId,
    pub prerequisites: Vec<QuestId>,
    pub objectives: Vec<QuestObjective>,
    pub rewards: QuestRewards,
    pub level_required: u32,
    pub quest_item_ids: Vec<ItemDefinitionId>,
}

/// Active quest progress for a character / Progreso de misión activa
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveQuest {
    pub quest_id: QuestId,
    pub objective_progress: Vec<u32>,
    pub objectives_completed: Vec<bool>,
}

impl ActiveQuest {
    pub fn new(def: &QuestDefinition) -> Self {
        let len = def.objectives.len();
        Self {
            quest_id: def.id,
            objective_progress: vec![0; len],
            objectives_completed: vec![false; len],
        }
    }

    /// Update objective `idx` by `delta`, clamping strictly to `required`.
    pub fn advance_objective(&mut self, idx: usize, delta: u32, required: u32) {
        if let Some(progress) = self.objective_progress.get_mut(idx) {
            let cap = required.max(1);
            let next = progress.saturating_add(delta).min(cap);
            *progress = next;
            if let Some(done) = self.objectives_completed.get_mut(idx) {
                *done = next >= cap;
            }
        }
    }

    /// Returns `true` when every objective is completed.
    pub fn is_complete(&self) -> bool {
        !self.objectives_completed.is_empty()
            && self.objectives_completed.iter().all(|&done| done)
    }
}

/// Static registry of quest definitions / Base de datos de misiones
#[derive(Debug, Clone, Default)]
pub struct QuestDatabase {
    quests: HashMap<QuestId, QuestDefinition>,
}

impl QuestDatabase {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, quest: QuestDefinition) {
        self.quests.insert(quest.id, quest);
    }

    pub fn get(&self, id: &QuestId) -> Option<&QuestDefinition> {
        self.quests.get(id)
    }

    pub fn all(&self) -> impl Iterator<Item = &QuestDefinition> {
        self.quests.values()
    }
}

/// Character quest log tracking active and completed quests / Registro de misiones
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestLog {
    pub active: HashMap<QuestId, ActiveQuest>,
    pub completed: HashSet<QuestId>,
}

impl QuestLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if `quest` can be offered to a character of `character_level`.
    pub fn is_available(&self, quest: &QuestDefinition, character_level: u32) -> bool {
        if self.active.contains_key(&quest.id) || self.completed.contains(&quest.id) {
            return false;
        }
        if character_level < quest.level_required {
            return false;
        }
        quest
            .prerequisites
            .iter()
            .all(|prereq| self.completed.contains(prereq))
    }

    /// List quests offered by `npc_id` whose prerequisites and level requirements are met.
    pub fn available_quests_for_npc<'a>(
        &self,
        npc_id: NpcId,
        character_level: u32,
        quest_db: &'a QuestDatabase,
    ) -> Vec<&'a QuestDefinition> {
        quest_db
            .all()
            .filter(|q| q.giver_npc_id == npc_id && self.is_available(q, character_level))
            .collect()
    }

    /// Accept a quest after validating availability and prerequisites.
    pub fn accept_quest(
        &mut self,
        quest_id: QuestId,
        character_level: u32,
        quest_db: &QuestDatabase,
    ) -> GameResult<()> {
        let def = quest_db
            .get(&quest_id)
            .ok_or_else(|| GameError::QuestNotFound(format!("{:?}", quest_id)))?;

        if !self.is_available(def, character_level) {
            return Err(GameError::InsufficientPermissions(
                "Quest prerequisites or level not met".to_string(),
            ));
        }

        self.active.insert(quest_id, ActiveQuest::new(def));
        Ok(())
    }

    /// Record monster kill progress across all active quests.
    pub fn record_kill(&mut self, monster_id: Uuid, amount: u32, quest_db: &QuestDatabase) {
        for active in self.active.values_mut() {
            if let Some(def) = quest_db.get(&active.quest_id) {
                for (idx, obj) in def.objectives.iter().enumerate() {
                    if let QuestObjective::KillMonsters {
                        monster_id: target,
                        ..
                    } = obj
                    {
                        if *target == monster_id {
                            active.advance_objective(idx, amount, obj.required_count());
                        }
                    }
                }
            }
        }
    }

    /// Record item collection progress across all active quests.
    pub fn record_collect(
        &mut self,
        item_id: ItemDefinitionId,
        amount: u32,
        quest_db: &QuestDatabase,
    ) {
        for active in self.active.values_mut() {
            if let Some(def) = quest_db.get(&active.quest_id) {
                for (idx, obj) in def.objectives.iter().enumerate() {
                    if let QuestObjective::CollectItems {
                        item_id: target, ..
                    } = obj
                    {
                        if *target == item_id {
                            active.advance_objective(idx, amount, obj.required_count());
                        }
                    }
                }
            }
        }
    }

    /// Record NPC talk objective completion across all active quests.
    pub fn record_talk(&mut self, npc_id: NpcId, quest_db: &QuestDatabase) {
        for active in self.active.values_mut() {
            if let Some(def) = quest_db.get(&active.quest_id) {
                for (idx, obj) in def.objectives.iter().enumerate() {
                    if let QuestObjective::TalkToNpc { npc_id: target } = obj {
                        if *target == npc_id {
                            active.advance_objective(idx, 1, 1);
                        }
                    }
                }
            }
        }
    }

    /// Record location reached objective completion across all active quests.
    pub fn record_location(
        &mut self,
        zone_id: ZoneId,
        pos: &Position2D,
        quest_db: &QuestDatabase,
    ) {
        for active in self.active.values_mut() {
            if let Some(def) = quest_db.get(&active.quest_id) {
                for (idx, obj) in def.objectives.iter().enumerate() {
                    if let QuestObjective::ReachLocation {
                        zone_id: tz,
                        x,
                        y,
                        radius,
                    } = obj
                    {
                        if *tz == zone_id && pos.in_range(&Position2D::new(*x, *y), *radius) {
                            active.advance_objective(idx, 1, 1);
                        }
                    }
                }
            }
        }
    }

    /// Complete `quest_id`, granting XP, gold, and reward items to `character`.
    pub fn complete_quest(
        &mut self,
        quest_id: QuestId,
        character: &mut Character,
        quest_db: &QuestDatabase,
        item_db: &ItemDatabase,
    ) -> GameResult<()> {
        let def = quest_db
            .get(&quest_id)
            .ok_or_else(|| GameError::QuestNotFound(format!("{:?}", quest_id)))?;

        let active = self
            .active
            .get(&quest_id)
            .ok_or_else(|| GameError::QuestNotFound("Quest is not active".to_string()))?;

        if !active.is_complete() {
            return Err(GameError::QuestObjectiveNotComplete);
        }

        // Validate inventory space for reward items before mutating character
        let mut simulated_inv = character.inventory.clone();
        for &(item_def_id, qty) in &def.rewards.items {
            simulated_inv.add_item(ItemInstance::new(item_def_id, qty), item_db)?;
        }

        character.inventory = simulated_inv;
        character.inventory.add_gold(def.rewards.gold as u64);
        character.grant_experience(def.rewards.experience, item_db);

        self.active.remove(&quest_id);
        self.completed.insert(quest_id);
        Ok(())
    }

    /// Abandon `quest_id`, removing all associated quest items from `character.inventory`
    /// and resetting active quest state (Requirement 6.5).
    pub fn abandon_quest(
        &mut self,
        quest_id: QuestId,
        character: &mut Character,
        quest_db: &QuestDatabase,
    ) -> GameResult<()> {
        let def = quest_db
            .get(&quest_id)
            .ok_or_else(|| GameError::QuestNotFound(format!("{:?}", quest_id)))?;

        if self.active.remove(&quest_id).is_none() {
            return Err(GameError::QuestNotFound("Quest is not active".to_string()));
        }

        for slot in &mut character.inventory.slots {
            if let Some(item) = slot {
                if def.quest_item_ids.contains(&item.definition_id) {
                    *slot = None;
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{starter_ids, ItemDefinition};
    use crate::types::{AccountId, Attributes, Class, ItemQuality, ItemType, Race};
    use proptest::prelude::*;

    fn test_character() -> Character {
        let attrs = Attributes {
            strength: 25,
            dexterity: 15,
            intelligence: 15,
            constitution: 25,
            wisdom: 10,
            charisma: 10,
        };
        Character::create(AccountId::new(), "Quester", Race::Human, Class::Warrior, attrs)
            .unwrap()
    }

    #[test]
    fn test_quest_offer_prerequisites_completion_and_abandonment() {
        let mut item_db = ItemDatabase::with_starter_items();
        let quest_item_id = ItemDefinitionId::new();
        item_db.register(ItemDefinition {
            id: quest_item_id,
            name: "Goblin Ear".to_string(),
            description: "Quest trophy".to_string(),
            quality: ItemQuality::Common,
            item_type: ItemType::QuestItem,
            equipment_slot: None,
            stack_size: 20,
            level_required: 1,
            stats: Default::default(),
            sell_price: 0,
            icon: "icons/ear.png".to_string(),
        });

        let npc = NpcId::new();
        let wolf_id = Uuid::new_v4();
        let q1_id = QuestId::new();
        let q2_id = QuestId::new();

        let mut quest_db = QuestDatabase::new();
        quest_db.register(QuestDefinition {
            id: q1_id,
            name: "Wolf Hunt".to_string(),
            description: "Slay 3 wolves".to_string(),
            giver_npc_id: npc,
            prerequisites: vec![],
            objectives: vec![QuestObjective::KillMonsters {
                monster_id: wolf_id,
                count: 3,
            }],
            rewards: QuestRewards {
                experience: 500,
                gold: 100,
                items: vec![(starter_ids::HEALTH_POTION, 2)],
            },
            level_required: 1,
            quest_item_ids: vec![quest_item_id],
        });
        quest_db.register(QuestDefinition {
            id: q2_id,
            name: "Alpha Hunt".to_string(),
            description: "Requires Wolf Hunt".to_string(),
            giver_npc_id: npc,
            prerequisites: vec![q1_id],
            objectives: vec![QuestObjective::TalkToNpc { npc_id: npc }],
            rewards: QuestRewards::default(),
            level_required: 1,
            quest_item_ids: vec![],
        });

        let mut ch = test_character();
        let mut log = QuestLog::new();

        // Only q1 is available because q2 requires q1
        let avail = log.available_quests_for_npc(npc, ch.level, &quest_db);
        assert_eq!(avail.len(), 1);
        assert_eq!(avail[0].id, q1_id);

        // Accept and test abandonment removes quest items
        log.accept_quest(q1_id, ch.level, &quest_db).unwrap();
        ch.inventory
            .add_item(ItemInstance::new(quest_item_id, 4), &item_db)
            .unwrap();
        log.abandon_quest(q1_id, &mut ch, &quest_db).unwrap();
        assert!(!log.active.contains_key(&q1_id));
        assert_eq!(ch.inventory.total_quantity(&quest_item_id), 0);

        // Re-accept and complete q1
        log.accept_quest(q1_id, ch.level, &quest_db).unwrap();
        log.record_kill(wolf_id, 5, &quest_db);
        assert_eq!(log.active[&q1_id].objective_progress[0], 3); // Capped at 3
        log.complete_quest(q1_id, &mut ch, &quest_db, &item_db).unwrap();

        assert_eq!(ch.experience, 500);
        assert_eq!(ch.inventory.gold, 100);
        assert_eq!(ch.inventory.total_quantity(&starter_ids::HEALTH_POTION), 2);
        assert!(log.completed.contains(&q1_id));

        // Now q2 becomes available!
        let avail_after = log.available_quests_for_npc(npc, ch.level, &quest_db);
        assert_eq!(avail_after.len(), 1);
        assert_eq!(avail_after[0].id, q2_id);
    }

    // Property 8: Quest Objective Completion
    // Validates: Requirements 6.3
    proptest! {
        #[test]
        fn proptest_quest_objective_completion(
            required in 1u32..50,
            updates in proptest::collection::vec(0u32..30, 1..20),
        ) {
            let monster_id = Uuid::new_v4();
            let qid = QuestId::new();
            let mut db = QuestDatabase::new();
            db.register(QuestDefinition {
                id: qid,
                name: "Prop Quest".to_string(),
                description: "Test".to_string(),
                giver_npc_id: NpcId::new(),
                prerequisites: vec![],
                objectives: vec![QuestObjective::KillMonsters {
                    monster_id,
                    count: required,
                }],
                rewards: QuestRewards::default(),
                level_required: 1,
                quest_item_ids: vec![],
            });

            let mut log = QuestLog::new();
            log.accept_quest(qid, 1, &db).unwrap();

            for delta in updates {
                log.record_kill(monster_id, delta, &db);
                let active = &log.active[&qid];
                prop_assert!(active.objective_progress[0] <= required);
                prop_assert_eq!(
                    active.objectives_completed[0],
                    active.objective_progress[0] == required
                );
            }
        }
    }
}
