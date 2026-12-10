//! Combat System Module / Módulo del Sistema de Combate
//! ======================================================
//! Melee damage calculation, critical hits, attack speed & weapon cooldowns,
//! skill activation, death & 30s respawn timer, and PvP/safe-zone checks.
//! See Requirements: 4.1–4.8

use crate::errors::{CombatError, CombatResult};
use crate::types::{CharacterState, DerivedStats, Position3D, ZoneType};
use crate::utils::damage_variance;
use crate::utils::game::RESPAWN_TIME;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Respawn delay in seconds / Demora de reaparición en segundos
pub const RESPAWN_DURATION_SECS: i64 = RESPAWN_TIME;

/// Damage classification / Clasificación de daño
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageType {
    Physical,
    Magical,
    True,
}

/// Outcome of a single damage calculation / Resultado de un cálculo de daño
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamageResult {
    pub amount: u32,
    pub is_critical: bool,
    pub damage_type: DamageType,
}

/// Deterministic melee damage calculation given explicit random rolls.
/// - `variance_roll` is clamped to `[0.9, 1.1]`
/// - `crit_roll` in `[0.0, 1.0)` triggers a 2.0x critical hit when `< attacker_stats.crit_chance`
/// - Minimum damage is always `1`
pub fn calculate_melee_damage_with_rolls(
    attacker_stats: &DerivedStats,
    defender_stats: &DerivedStats,
    weapon_bonus: u32,
    variance_roll: f32,
    crit_roll: f32,
) -> DamageResult {
    let total_attack = attacker_stats.attack_power.saturating_add(weapon_bonus);
    let base = total_attack.saturating_sub(defender_stats.defense);
    let variance = variance_roll.clamp(0.9, 1.1);

    let mut damage = ((base as f32) * variance) as u32;
    let is_critical = crit_roll < attacker_stats.crit_chance.clamp(0.0, 1.0);
    if is_critical {
        damage = damage.saturating_mul(2);
    }

    DamageResult {
        amount: damage.max(1),
        is_critical,
        damage_type: DamageType::Physical,
    }
}

/// Calculate melee damage with live RNG rolls (Requirements 4.2, 4.4).
pub fn calculate_melee_damage(
    attacker_stats: &DerivedStats,
    defender_stats: &DerivedStats,
    weapon_bonus: u32,
) -> DamageResult {
    calculate_melee_damage_with_rolls(
        attacker_stats,
        defender_stats,
        weapon_bonus,
        damage_variance(),
        rand::random::<f32>(),
    )
}

/// Attack speed and cooldown tracker (Requirement 4.3).
/// Base attack speed is 1.0 attack/second, modified by weapon speed multiplier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttackSpeedTracker {
    pub base_attacks_per_sec: f32,
    pub weapon_speed_modifier: f32,
    pub last_attack_ms: Option<i64>,
}

impl Default for AttackSpeedTracker {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl AttackSpeedTracker {
    pub fn new(weapon_speed_modifier: f32) -> Self {
        Self {
            base_attacks_per_sec: 1.0,
            weapon_speed_modifier: weapon_speed_modifier.max(0.1),
            last_attack_ms: None,
        }
    }

    /// Effective attacks per second.
    pub fn attacks_per_second(&self) -> f32 {
        (self.base_attacks_per_sec * self.weapon_speed_modifier).max(0.1)
    }

    /// Cooldown duration between attacks in milliseconds.
    pub fn effective_cooldown_ms(&self) -> i64 {
        (1000.0 / self.attacks_per_second()).round() as i64
    }

    /// Returns `true` if enough time has elapsed since the previous attack.
    pub fn can_attack(&self, now_ms: i64) -> bool {
        match self.last_attack_ms {
            None => true,
            Some(prev) => now_ms.saturating_sub(prev) >= self.effective_cooldown_ms(),
        }
    }

    /// Attempt to perform an attack at `now_ms`, updating cooldown state on success.
    pub fn record_attack(&mut self, now_ms: i64) -> CombatResult<()> {
        if !self.can_attack(now_ms) {
            let remaining = self.effective_cooldown_ms()
                - now_ms.saturating_sub(self.last_attack_ms.unwrap_or(now_ms));
            return Err(CombatError::SkillOnCooldown(format!(
                "Attack cooldown: {}ms remaining",
                remaining.max(0)
            )));
        }
        self.last_attack_ms = Some(now_ms);
        Ok(())
    }
}

/// Effect produced when a skill is activated / Efecto de una habilidad
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SkillEffect {
    DirectDamage { power: u32, damage_type: DamageType },
    Heal { amount: u32 },
    Buff { attack_bonus: i32, duration_secs: f32 },
}

/// Active combat skill with mana cost and cooldown in seconds (Requirement 4.5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub mana_cost: u32,
    pub cooldown_secs: f32,
    pub effect: SkillEffect,
    pub last_used_ms: Option<i64>,
}

impl Skill {
    pub fn is_ready(&self, now_ms: i64) -> bool {
        match self.last_used_ms {
            None => true,
            Some(prev) => {
                let cd_ms = (self.cooldown_secs.max(0.0) * 1000.0).round() as i64;
                now_ms.saturating_sub(prev) >= cd_ms
            }
        }
    }
}

/// Collection of learned skills supporting cooldown & mana validation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SkillBook {
    pub skills: HashMap<String, Skill>,
}

impl SkillBook {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_skill(&mut self, skill: Skill) {
        self.skills.insert(skill.id.clone(), skill);
    }

    /// Activate `skill_id` if ready and `current_mana` is sufficient.
    pub fn activate_skill(
        &mut self,
        skill_id: &str,
        current_mana: &mut u32,
        now_ms: i64,
    ) -> CombatResult<&Skill> {
        let skill = self
            .skills
            .get_mut(skill_id)
            .ok_or_else(|| CombatError::TargetNotFound(format!("Skill '{}' not found", skill_id)))?;

        if !skill.is_ready(now_ms) {
            return Err(CombatError::SkillOnCooldown(skill.name.clone()));
        }

        if *current_mana < skill.mana_cost {
            return Err(CombatError::NotEnoughMana(format!(
                "Need {} mana, have {}",
                skill.mana_cost, *current_mana
            )));
        }

        *current_mana -= skill.mana_cost;
        skill.last_used_ms = Some(now_ms);
        Ok(skill)
    }
}

/// Death & 30-second respawn state tracker (Requirement 4.6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeathRespawnState {
    pub state: CharacterState,
    pub died_at_secs: Option<i64>,
}

impl Default for DeathRespawnState {
    fn default() -> Self {
        Self {
            state: CharacterState::Alive,
            died_at_secs: None,
        }
    }
}

impl DeathRespawnState {
    /// Apply `damage` to `current_health`. Transitions to `CharacterState::Dead` at 0 health.
    /// Returns `true` if the entity died from this hit.
    pub fn apply_damage_and_check_death(
        &mut self,
        current_health: &mut u32,
        damage: u32,
        now_secs: i64,
    ) -> bool {
        *current_health = current_health.saturating_sub(damage);
        if *current_health == 0 && self.state != CharacterState::Dead {
            self.state = CharacterState::Dead;
            self.died_at_secs = Some(now_secs);
            true
        } else {
            false
        }
    }

    /// Respawn at the nearest safe location once `RESPAWN_DURATION_SECS` (30s) have elapsed.
    pub fn try_respawn(
        &mut self,
        current_pos: &Position3D,
        safe_locations: &[Position3D],
        now_secs: i64,
        current_health: &mut u32,
        max_health: u32,
    ) -> Option<Position3D> {
        if self.state != CharacterState::Dead {
            return None;
        }
        let died_at = self.died_at_secs?;
        if now_secs.saturating_sub(died_at) < RESPAWN_DURATION_SECS {
            return None;
        }

        let spawn = safe_locations
            .iter()
            .min_by(|a, b| {
                current_pos
                    .distance_to(a)
                    .total_cmp(&current_pos.distance_to(b))
            })
            .copied()
            .unwrap_or_else(Position3D::zero);

        self.state = CharacterState::Alive;
        self.died_at_secs = None;
        *current_health = max_health.max(1);
        Some(spawn)
    }
}

/// Validate PvP rules for a zone (Requirements 4.7, 4.8).
/// Prevents player-vs-player damage in `Safe` (and `PvE`) zones with a clear warning message.
pub fn check_pvp_allowed(
    zone_type: ZoneType,
    attacker_is_player: bool,
    target_is_player: bool,
) -> Result<(), (CombatError, String)> {
    if attacker_is_player && target_is_player && !matches!(zone_type, ZoneType::PvP) {
        return Err((
            CombatError::SafeZoneAttack,
            "You cannot attack other players in a safe zone.".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn stats(atk: u32, def: u32, crit: f32) -> DerivedStats {
        DerivedStats {
            max_health: 100,
            max_mana: 100,
            max_stamina: 100,
            attack_power: atk,
            defense: def,
            crit_chance: crit,
        }
    }

    #[test]
    fn test_attack_speed_and_skills() {
        let mut tracker = AttackSpeedTracker::new(2.0); // 2 attacks/sec => 500ms cooldown
        assert_eq!(tracker.effective_cooldown_ms(), 500);
        assert!(tracker.record_attack(1000).is_ok());
        assert!(matches!(
            tracker.record_attack(1200),
            Err(CombatError::SkillOnCooldown(_))
        ));
        assert!(tracker.record_attack(1500).is_ok());

        let mut book = SkillBook::new();
        book.add_skill(Skill {
            id: "slash".to_string(),
            name: "Power Slash".to_string(),
            mana_cost: 20,
            cooldown_secs: 5.0,
            effect: SkillEffect::DirectDamage {
                power: 40,
                damage_type: DamageType::Physical,
            },
            last_used_ms: None,
        });
        let mut mana = 25;
        assert!(book.activate_skill("slash", &mut mana, 1000).is_ok());
        assert_eq!(mana, 5);
        assert!(matches!(
            book.activate_skill("slash", &mut mana, 2000),
            Err(CombatError::SkillOnCooldown(_))
        ));
        assert!(matches!(
            book.activate_skill("slash", &mut mana, 7000),
            Err(CombatError::NotEnoughMana(_))
        ));
    }

    #[test]
    fn test_pvp_safe_zone_blocks_damage_with_warning() {
        assert!(check_pvp_allowed(ZoneType::PvP, true, true).is_ok());
        assert!(check_pvp_allowed(ZoneType::Safe, true, false).is_ok());
        let err = check_pvp_allowed(ZoneType::Safe, true, true).unwrap_err();
        assert!(matches!(err.0, CombatError::SafeZoneAttack));
        assert!(err.1.contains("safe zone"));
    }

    // Property 5: Combat Damage Bounds
    // Validates: Requirements 4.2, 4.4
    proptest! {
        #[test]
        fn proptest_combat_damage_bounds(
            attack in 0u32..500,
            defense in 0u32..500,
            variance in 0.9f32..=1.1f32,
            crit_roll in 0.0f32..1.0f32,
            crit_chance in 0.0f32..=1.0f32,
        ) {
            let atk = stats(attack, 0, crit_chance);
            let def = stats(0, defense, 0.0);
            let result = calculate_melee_damage_with_rolls(&atk, &def, 0, variance, crit_roll);

            prop_assert!(result.amount >= 1);
            let max_non_crit = ((attack as f32) * 1.1).max(1.0);
            let max_crit = ((attack as f32) * 1.1 * 2.0).max(1.0);
            if result.is_critical {
                prop_assert!((result.amount as f32) <= max_crit + 0.001);
            } else {
                prop_assert!((result.amount as f32) <= max_non_crit + 0.001);
            }
        }

        // Property 13: Death and Respawn
        // Validates: Requirements 4.6
        #[test]
        fn proptest_death_and_respawn(
            max_hp in 10u32..1000,
            overkill in 0u32..500,
            death_time in 0i64..1_000_000,
            elapsed_before in 0i64..30,
        ) {
            let mut respawn = DeathRespawnState::default();
            let mut hp = max_hp;
            let dmg = max_hp + overkill;
            let died = respawn.apply_damage_and_check_death(&mut hp, dmg, death_time);
            prop_assert!(died);
            prop_assert_eq!(hp, 0);
            prop_assert_eq!(respawn.state, CharacterState::Dead);

            let pos = Position3D::new(50, 50, 0.0);
            let safes = vec![
                Position3D::new(200, 200, 0.0),
                Position3D::new(45, 48, 0.0),
            ];

            // Must NOT respawn before 30 seconds
            prop_assert!(respawn.try_respawn(&pos, &safes, death_time + elapsed_before, &mut hp, max_hp).is_none());
            prop_assert_eq!(respawn.state, CharacterState::Dead);

            // Must respawn at nearest safe location at/after 30 seconds
            let spawn = respawn.try_respawn(&pos, &safes, death_time + RESPAWN_DURATION_SECS, &mut hp, max_hp);
            prop_assert_eq!(spawn, Some(Position3D::new(45, 48, 0.0)));
            prop_assert_eq!(respawn.state, CharacterState::Alive);
            prop_assert_eq!(hp, max_hp);
        }
    }
}
