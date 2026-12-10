//! Quest Journal UI / Interfaz del Diario de Misiones
//! ====================================================
//! Client state and keyboard ('J') toggle for the Quest Journal.
//! See Requirement: 6.7

use bevy::prelude::*;
use valkryn_shared::types::QuestId;

/// Display summary for a single active quest in the journal
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestJournalEntry {
    pub quest_id: QuestId,
    pub title: String,
    pub progress_lines: Vec<String>,
    pub is_complete: bool,
}

/// Bevy resource controlling the Quest Journal panel visibility and entries
#[derive(Debug, Clone, Resource, Default)]
pub struct QuestJournalState {
    pub is_open: bool,
    pub entries: Vec<QuestJournalEntry>,
}

impl QuestJournalState {
    pub fn toggle(&mut self) {
        self.is_open = !self.is_open;
    }
}

/// Bevy system toggling the Quest Journal when 'J' is pressed (Requirement 6.7).
pub fn toggle_quest_journal(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<QuestJournalState>,
) {
    if keyboard.just_pressed(KeyCode::KeyJ) {
        state.toggle();
    }
}

/// Bevy plugin registering Quest Journal state and toggle system.
pub struct QuestJournalPlugin;

impl Plugin for QuestJournalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<QuestJournalState>()
            .add_systems(Update, toggle_quest_journal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_j_key_toggles_quest_journal() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins(QuestJournalPlugin);

        assert!(!app.world.resource::<QuestJournalState>().is_open);

        app.world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyJ);
        app.update();
        assert!(app.world.resource::<QuestJournalState>().is_open);

        app.world
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset(KeyCode::KeyJ);
        app.update();

        app.world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyJ);
        app.update();
        assert!(!app.world.resource::<QuestJournalState>().is_open);
    }
}
