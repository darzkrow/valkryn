//! User Interface System / Sistema de Interfaz de Usuario
//! =========================================================
//! HUD bars, 10-slot skill bar (1-0), 20-slot inventory UI with drag-drop & tooltips,
//! character sheet, chat box tabs, 5s auto-dismiss notifications, targeting reticle,
//! window aspect ratio handling, and externalized localization tables.
//! See Requirements: 12.1â€“12.7, 5.7, 5.8

use bevy::prelude::*;
use valkryn_shared::items::{ItemDatabase, ItemInstance};
use valkryn_shared::types::{Attributes, ChatChannel, DerivedStats, Position2D};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Auto-dismiss notification lifetime (Requirement 12.5)
pub const NOTIFICATION_DURATION_SECS: f32 = 5.0;

/// HUD resource displaying Health, Mana, Experience, Mini-map, and Quest Tracker
#[derive(Debug, Clone, Resource)]
pub struct HudState {
    pub health: u32,
    pub max_health: u32,
    pub mana: u32,
    pub max_mana: u32,
    pub experience: u64,
    pub experience_required: u64,
    pub minimap_visible: bool,
    pub quest_tracker_visible: bool,
}

impl Default for HudState {
    fn default() -> Self {
        Self {
            health: 100,
            max_health: 100,
            mana: 100,
            max_mana: 100,
            experience: 0,
            experience_required: 1000,
            minimap_visible: true,
            quest_tracker_visible: true,
        }
    }
}

impl HudState {
    pub fn health_ratio(&self) -> f32 {
        if self.max_health == 0 {
            0.0
        } else {
            (self.health as f32 / self.max_health as f32).clamp(0.0, 1.0)
        }
    }

    pub fn mana_ratio(&self) -> f32 {
        if self.max_mana == 0 {
            0.0
        } else {
            (self.mana as f32 / self.max_mana as f32).clamp(0.0, 1.0)
        }
    }

    pub fn xp_ratio(&self) -> f32 {
        if self.experience_required == 0 {
            0.0
        } else {
            (self.experience as f32 / self.experience_required as f32).clamp(0.0, 1.0)
        }
    }
}

/// Single skill bar slot / Ranura de barra de habilidades
#[derive(Debug, Clone, Default)]
pub struct SkillSlot {
    pub skill_id: Option<String>,
    pub cooldown_total: f32,
    pub cooldown_remaining: f32,
}

/// 10-slot skill bar mapped to keys 1â€“9 and 0 (Requirement 12.3)
#[derive(Debug, Clone, Resource)]
pub struct SkillBarState {
    pub slots: Vec<SkillSlot>,
    pub last_activated_slot: Option<usize>,
}

impl Default for SkillBarState {
    fn default() -> Self {
        Self {
            slots: vec![SkillSlot::default(); 10],
            last_activated_slot: None,
        }
    }
}

impl SkillBarState {
    pub fn assign(&mut self, slot: usize, skill_id: impl Into<String>, cooldown_total: f32) {
        if let Some(entry) = self.slots.get_mut(slot) {
            entry.skill_id = Some(skill_id.into());
            entry.cooldown_total = cooldown_total.max(0.0);
            entry.cooldown_remaining = 0.0;
        }
    }

    pub fn activate_slot(&mut self, slot: usize) -> bool {
        if let Some(entry) = self.slots.get_mut(slot) {
            if entry.skill_id.is_some() && entry.cooldown_remaining <= 0.0 {
                entry.cooldown_remaining = entry.cooldown_total;
                self.last_activated_slot = Some(slot);
                return true;
            }
        }
        false
    }

    pub fn tick(&mut self, dt_secs: f32) {
        for slot in &mut self.slots {
            if slot.cooldown_remaining > 0.0 {
                slot.cooldown_remaining = (slot.cooldown_remaining - dt_secs).max(0.0);
            }
        }
    }
}

/// Inventory UI state supporting 20-slot display, drag-and-drop, and tooltips
#[derive(Debug, Clone, Resource, Default)]
pub struct InventoryUiState {
    pub is_open: bool,
    pub dragging_slot: Option<usize>,
    pub hovered_slot: Option<usize>,
    pub tooltip_text: Option<String>,
}

impl InventoryUiState {
    pub fn begin_drag(&mut self, slot: usize) {
        if slot < 20 {
            self.dragging_slot = Some(slot);
        }
    }

    pub fn end_drag(&mut self) -> Option<usize> {
        self.dragging_slot.take()
    }

    pub fn set_hover_tooltip(&mut self, slot: Option<usize>, item: Option<&ItemInstance>, db: &ItemDatabase) {
        self.hovered_slot = slot;
        self.tooltip_text = item.and_then(|inst| {
            db.get(&inst.definition_id).map(|def| {
                format!(
                    "{} [{}] (Lv.{}) - ATK:+{} DEF:+{} HP:+{}",
                    def.name,
                    def.quality.name(),
                    def.level_required,
                    def.stats.attack_power,
                    def.stats.defense,
                    def.stats.health_bonus
                )
            })
        });
    }
}

/// Character sheet UI state showing attributes and derived stats
#[derive(Debug, Clone, Resource, Default)]
pub struct CharacterSheetUiState {
    pub is_open: bool,
    pub attributes: Attributes,
    pub derived: Option<DerivedStats>,
}

/// Chat box UI state with multiple channel tabs
#[derive(Debug, Clone, Resource)]
pub struct ChatBoxUiState {
    pub active_tab: ChatChannel,
    pub tabs: Vec<ChatChannel>,
    pub messages: Vec<String>,
    pub input_buffer: String,
}

impl Default for ChatBoxUiState {
    fn default() -> Self {
        Self {
            active_tab: ChatChannel::Say,
            tabs: vec![
                ChatChannel::Say,
                ChatChannel::Shout,
                ChatChannel::Whisper,
                ChatChannel::Party,
                ChatChannel::Guild,
            ],
            messages: Vec::new(),
            input_buffer: String::new(),
        }
    }
}

/// Single toast notification in the top-right corner
#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub id: u64,
    pub message: String,
    pub remaining_secs: f32,
}

/// Manages top-right notifications with 5-second auto-dismiss (Requirement 12.5)
#[derive(Debug, Clone, Resource, Default)]
pub struct NotificationManager {
    next_id: u64,
    pub active: Vec<Notification>,
}

impl NotificationManager {
    pub fn push(&mut self, message: impl Into<String>) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.active.push(Notification {
            id,
            message: message.into(),
            remaining_secs: NOTIFICATION_DURATION_SECS,
        });
        id
    }

    pub fn tick(&mut self, dt_secs: f32) {
        for n in &mut self.active {
            n.remaining_secs -= dt_secs;
        }
        self.active.retain(|n| n.remaining_secs > 0.0);
    }
}

/// Targeting reticle displayed when activating a targeted skill (Requirement 12.7)
#[derive(Debug, Clone, Resource, Default)]
pub struct TargetingReticleState {
    pub active: bool,
    pub target_pos: Option<Position2D>,
    pub is_valid_target: bool,
}

/// Window scaling mode (Requirement 12.4)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowAspectMode {
    MaintainAspectRatio,
    Stretch,
}

/// Window resize & aspect ratio helper resource
#[derive(Debug, Clone, Resource)]
pub struct WindowSettings {
    pub target_aspect: f32,
    pub mode: WindowAspectMode,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            target_aspect: 16.0 / 9.0,
            mode: WindowAspectMode::MaintainAspectRatio,
        }
    }
}

impl WindowSettings {
    /// Compute `(x, y, width, height)` viewport rectangle for any resized window dimensions.
    pub fn compute_viewport_rect(&self, window_w: f32, window_h: f32) -> (f32, f32, f32, f32) {
        if self.mode == WindowAspectMode::Stretch || window_h <= 0.0 {
            return (0.0, 0.0, window_w, window_h);
        }
        let current_aspect = window_w / window_h;
        if current_aspect > self.target_aspect {
            let vp_w = window_h * self.target_aspect;
            let offset_x = (window_w - vp_w) * 0.5;
            (offset_x, 0.0, vp_w, window_h)
        } else {
            let vp_h = window_w / self.target_aspect;
            let offset_y = (window_h - vp_h) * 0.5;
            (0.0, offset_y, window_w, vp_h)
        }
    }
}

/// Externalized multi-language localization string table (Requirement 12.6)
#[derive(Debug, Clone, Resource)]
pub struct LocalizationTable {
    pub current_locale: String,
    pub tables: HashMap<String, HashMap<String, String>>,
}

impl Default for LocalizationTable {
    fn default() -> Self {
        Self::with_default_locales()
    }
}

impl LocalizationTable {
    pub fn with_default_locales() -> Self {
        let mut table = Self {
            current_locale: "en".to_string(),
            tables: HashMap::new(),
        };
        let _ = table.load_json_table(
            "en",
            r#"{"ui.inventory":"Inventory","ui.quests":"Quest Journal","ui.safe_zone_warn":"Cannot attack in a safe zone."}"#,
        );
        let _ = table.load_json_table(
            "es",
            r#"{"ui.inventory":"Inventario","ui.quests":"Diario de Misiones","ui.safe_zone_warn":"No puedes atacar en zona segura."}"#,
        );
        table
    }

    pub fn load_json_table(&mut self, locale: &str, json_str: &str) -> Result<(), serde_json::Error> {
        let map: HashMap<String, String> = serde_json::from_str(json_str)?;
        self.tables.insert(locale.to_string(), map);
        Ok(())
    }

    pub fn set_locale(&mut self, locale: &str) {
        self.current_locale = locale.to_string();
    }

    pub fn translate<'a>(&'a self, key: &'a str) -> &'a str {
        self.tables
            .get(&self.current_locale)
            .and_then(|m| m.get(key))
            .or_else(|| self.tables.get("en").and_then(|m| m.get(key)))
            .map(String::as_str)
            .unwrap_or(key)
    }
}

/// Bevy system handling UI keyboard shortcuts (B, M, C, 1-0) and timers.
pub fn handle_ui_shortcuts_and_timers(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut hud: ResMut<HudState>,
    mut inv_ui: ResMut<InventoryUiState>,
    mut char_ui: ResMut<CharacterSheetUiState>,
    mut skill_bar: ResMut<SkillBarState>,
    mut notifications: ResMut<NotificationManager>,
) {
    let dt = time.delta_seconds();
    skill_bar.tick(dt);
    notifications.tick(dt);

    if keyboard.just_pressed(KeyCode::KeyB) {
        inv_ui.is_open = !inv_ui.is_open;
    }
    if keyboard.just_pressed(KeyCode::KeyM) {
        hud.minimap_visible = !hud.minimap_visible;
    }
    if keyboard.just_pressed(KeyCode::KeyC) {
        char_ui.is_open = !char_ui.is_open;
    }

    let skill_keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
    ];
    for (idx, key) in skill_keys.into_iter().enumerate() {
        if keyboard.just_pressed(key) {
            skill_bar.activate_slot(idx);
        }
    }
}

/// Bevy plugin registering all client UI resources and update systems.
pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HudState>()
            .init_resource::<SkillBarState>()
            .init_resource::<InventoryUiState>()
            .init_resource::<CharacterSheetUiState>()
            .init_resource::<ChatBoxUiState>()
            .init_resource::<NotificationManager>()
            .init_resource::<TargetingReticleState>()
            .init_resource::<WindowSettings>()
            .init_resource::<LocalizationTable>()
            .add_systems(Update, handle_ui_shortcuts_and_timers);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use valkryn_shared::items::starter_ids;
    use std::time::Duration;

    #[test]
    fn test_hud_inventory_tooltip_aspect_ratio_and_localization() {
        let hud = HudState {
            health: 50,
            max_health: 200,
            mana: 75,
            max_mana: 150,
            experience: 250,
            experience_required: 1000,
            ..Default::default()
        };
        assert!((hud.health_ratio() - 0.25).abs() < 0.001);
        assert!((hud.mana_ratio() - 0.50).abs() < 0.001);
        assert!((hud.xp_ratio() - 0.25).abs() < 0.001);

        let db = ItemDatabase::with_starter_items();
        let sword = ItemInstance::new(starter_ids::IRON_SWORD, 1);
        let mut inv_ui = InventoryUiState::default();
        inv_ui.begin_drag(0);
        assert_eq!(inv_ui.end_drag(), Some(0));
        inv_ui.set_hover_tooltip(Some(0), Some(&sword), &db);
        assert!(inv_ui.tooltip_text.as_deref().unwrap().contains("Iron Sword"));

        let win = WindowSettings::default();
        let (x, y, w, h) = win.compute_viewport_rect(1920.0, 1200.0);
        assert_eq!(x, 0.0);
        assert!((w - 1920.0).abs() < 0.1);
        assert!((h - 1080.0).abs() < 0.1);
        assert!((y - 60.0).abs() < 0.1);

        let mut loc = LocalizationTable::default();
        assert_eq!(loc.translate("ui.inventory"), "Inventory");
        loc.set_locale("es");
        assert_eq!(loc.translate("ui.inventory"), "Inventario");
    }

    #[test]
    fn test_ui_shortcuts_skill_bar_and_5s_notifications_headless() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins(GameUiPlugin)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(200),
            ));

        app.world
            .resource_mut::<SkillBarState>()
            .assign(0, "fireball", 2.0);
        app.world
            .resource_mut::<NotificationManager>()
            .push("Welcome to the realm!");

        app.world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyB);
        app.world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Digit1);

        // Frame 0 initializes time; next frames advance 200ms each
        app.update();
        assert!(app.world.resource::<InventoryUiState>().is_open);
        assert_eq!(app.world.resource::<SkillBarState>().last_activated_slot, Some(0));

        app.world.resource_mut::<ButtonInput<KeyCode>>().reset(KeyCode::KeyB);
        app.world.resource_mut::<ButtonInput<KeyCode>>().reset(KeyCode::Digit1);

        // Advance 5.2s (26 frames * 200ms) -> notification auto-dismissed & skill cooldown expired
        for _ in 0..26 {
            app.update();
        }
        assert!(app.world.resource::<NotificationManager>().active.is_empty());
        assert_eq!(
            app.world.resource::<SkillBarState>().slots[0].cooldown_remaining,
            0.0
        );
    }
}
