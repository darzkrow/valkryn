//! Chat & Social System Module / Módulo de Chat y Sistema Social
//! ===============================================================
//! Chat channels (Say, Shout, Whisper, Party, Guild), command parsing (/w),
//! HH:MM timestamps, rate limiting (5 msgs/10s -> 30s mute), profanity filter,
//! and friends list notifications.
//! See Requirements: 8.1–8.8

use crate::types::{AccountId, ChatChannel, Position2D, ZoneId};
use crate::utils::chat::{MUTE_DURATION, RATE_LIMIT_MESSAGES, RATE_LIMIT_WINDOW, SAY_RANGE};
use crate::utils::format_time;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

/// Formatted chat message record / Registro de mensaje de chat formateado
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageRecord {
    pub channel: ChatChannel,
    pub sender: String,
    pub content: String,
    pub timestamp_hhmm: String,
    pub recipient: Option<String>,
}

/// Parse slash commands (`/w [name] [msg]`, `/say`, `/shout`, `/p`, `/g`).
pub fn parse_chat_command(
    raw: &str,
    default_channel: ChatChannel,
) -> (ChatChannel, Option<String>, String) {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("/w ") {
        let mut parts = rest.splitn(2, ' ');
        if let (Some(target), Some(msg)) = (parts.next(), parts.next()) {
            return (
                ChatChannel::Whisper,
                Some(target.trim().to_string()),
                msg.trim().to_string(),
            );
        }
    }
    if let Some(msg) = trimmed.strip_prefix("/say ") {
        return (ChatChannel::Say, None, msg.trim().to_string());
    }
    if let Some(msg) = trimmed.strip_prefix("/shout ") {
        return (ChatChannel::Shout, None, msg.trim().to_string());
    }
    if let Some(msg) = trimmed.strip_prefix("/p ") {
        return (ChatChannel::Party, None, msg.trim().to_string());
    }
    if let Some(msg) = trimmed.strip_prefix("/g ") {
        return (ChatChannel::Guild, None, msg.trim().to_string());
    }
    (default_channel, None, trimmed.to_string())
}

/// Configurable word filter replacing prohibited words with `***` (Requirement 8.4).
#[derive(Debug, Clone, Default)]
pub struct ProfanityFilter {
    blocked_words: Vec<String>,
}

impl ProfanityFilter {
    pub fn new(words: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let blocked_words = words
            .into_iter()
            .map(|w| w.into().to_ascii_lowercase())
            .filter(|w| !w.is_empty())
            .collect();
        Self { blocked_words }
    }

    /// Filter prohibited words (case-insensitive) and return `(filtered_text, was_filtered)`.
    pub fn filter(&self, text: &str) -> (String, bool) {
        let mut result = text.to_string();
        let mut changed = false;

        for word in &self.blocked_words {
            loop {
                let lower = result.to_ascii_lowercase();
                let Some(idx) = lower.find(word.as_str()) else {
                    break;
                };
                result.replace_range(idx..idx + word.len(), "***");
                changed = true;
            }
        }

        (result, changed)
    }
}

/// Per-player rate limiter: > 5 messages within 10 seconds triggers a 30-second mute.
#[derive(Debug, Clone)]
pub struct ChatRateLimiter {
    max_messages: usize,
    window_secs: i64,
    mute_duration_secs: i64,
    history: HashMap<String, VecDeque<i64>>,
    muted_until: HashMap<String, i64>,
}

impl Default for ChatRateLimiter {
    fn default() -> Self {
        Self {
            max_messages: RATE_LIMIT_MESSAGES as usize,
            window_secs: RATE_LIMIT_WINDOW as i64,
            mute_duration_secs: MUTE_DURATION,
            history: HashMap::new(),
            muted_until: HashMap::new(),
        }
    }
}

impl ChatRateLimiter {
    pub fn is_muted(&self, player: &str, now_secs: i64) -> bool {
        self.muted_until
            .get(player)
            .is_some_and(|&until| now_secs < until)
    }

    /// Check if `player` can send a message at `now_secs`.
    /// Rejects during active mute, and mutes for 30s if > 5 messages arrive in 10s.
    pub fn check_and_record(&mut self, player: &str, now_secs: i64) -> Result<(), String> {
        if let Some(&until) = self.muted_until.get(player) {
            if now_secs < until {
                return Err(format!(
                    "You are muted for {} more seconds due to spamming.",
                    until - now_secs
                ));
            }
            self.muted_until.remove(player);
        }

        let timestamps = self.history.entry(player.to_string()).or_default();
        while let Some(&oldest) = timestamps.front() {
            if now_secs - oldest >= self.window_secs {
                timestamps.pop_front();
            } else {
                break;
            }
        }

        if timestamps.len() >= self.max_messages {
            let until = now_secs + self.mute_duration_secs;
            self.muted_until.insert(player.to_string(), until);
            timestamps.clear();
            return Err(format!(
                "Spam detected: muted for {} seconds.",
                self.mute_duration_secs
            ));
        }

        timestamps.push_back(now_secs);
        Ok(())
    }
}

/// Participant metadata used for channel routing
#[derive(Debug, Clone)]
pub struct ChatParticipant {
    pub name: String,
    pub zone_id: ZoneId,
    pub position: Position2D,
    pub party_id: Option<uuid::Uuid>,
    pub guild_id: Option<crate::types::GuildId>,
}

/// Routes chat messages across Say, Shout, Whisper, Party, and Guild channels.
#[derive(Debug, Default)]
pub struct ChatRouter {
    pub rate_limiter: ChatRateLimiter,
    pub profanity_filter: ProfanityFilter,
}

impl ChatRouter {
    pub fn new(profanity_filter: ProfanityFilter) -> Self {
        Self {
            rate_limiter: ChatRateLimiter::default(),
            profanity_filter,
        }
    }

    /// Validate rate limits, membership rules, filter profanity, and return `(message, recipient_names)`.
    pub fn route_message(
        &mut self,
        sender: &ChatParticipant,
        channel: ChatChannel,
        raw_content: &str,
        recipient_name: Option<&str>,
        participants: &[ChatParticipant],
        now_secs: i64,
    ) -> Result<(ChatMessageRecord, Vec<String>), String> {
        // Channel membership checks (Requirement 8.3)
        if matches!(channel, ChatChannel::Party) && sender.party_id.is_none() {
            return Err("You are not in a party and cannot use party chat.".to_string());
        }
        if matches!(channel, ChatChannel::Guild) && sender.guild_id.is_none() {
            return Err("You are not in a guild and cannot use guild chat.".to_string());
        }

        self.rate_limiter
            .check_and_record(&sender.name, now_secs)?;

        let (filtered, _) = self.profanity_filter.filter(raw_content);
        let timestamp_hhmm = format_time(now_secs);

        let recipients: Vec<String> = match channel {
            ChatChannel::Say => participants
                .iter()
                .filter(|p| {
                    p.zone_id == sender.zone_id && p.position.in_range(&sender.position, SAY_RANGE)
                })
                .map(|p| p.name.clone())
                .collect(),
            ChatChannel::Shout => participants
                .iter()
                .filter(|p| p.zone_id == sender.zone_id)
                .map(|p| p.name.clone())
                .collect(),
            ChatChannel::Whisper => {
                let target = recipient_name
                    .ok_or_else(|| "Whisper requires a recipient name.".to_string())?;
                if !participants.iter().any(|p| p.name == target) {
                    return Err(format!("Player '{}' is not online.", target));
                }
                vec![sender.name.clone(), target.to_string()]
            }
            ChatChannel::Party => participants
                .iter()
                .filter(|p| p.party_id == sender.party_id)
                .map(|p| p.name.clone())
                .collect(),
            ChatChannel::Guild => participants
                .iter()
                .filter(|p| p.guild_id == sender.guild_id)
                .map(|p| p.name.clone())
                .collect(),
        };

        let record = ChatMessageRecord {
            channel,
            sender: sender.name.clone(),
            content: filtered,
            timestamp_hhmm,
            recipient: recipient_name.map(|s| s.to_string()),
        };
        Ok((record, recipients))
    }
}

/// Friends list manager with online arrival notifications (Requirements 8.6, 8.7)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FriendsList {
    friends: HashMap<AccountId, HashSet<AccountId>>,
}

impl FriendsList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_friend(&mut self, owner: AccountId, friend: AccountId) -> bool {
        if owner == friend {
            return false;
        }
        self.friends.entry(owner).or_default().insert(friend)
    }

    pub fn remove_friend(&mut self, owner: AccountId, friend: AccountId) -> bool {
        self.friends
            .get_mut(&owner)
            .is_some_and(|set| set.remove(&friend))
    }

    /// Return all owners who should receive an online notification when `friend_id` logs in.
    pub fn notify_online(&self, friend_id: AccountId, friend_name: &str) -> Vec<(AccountId, String)> {
        self.friends
            .iter()
            .filter(|(_, set)| set.contains(&friend_id))
            .map(|(&owner, _)| {
                (
                    owner,
                    format!("Your friend {} is now online.", friend_name),
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_command_parsing_profanity_and_channels() {
        let (ch, target, msg) = parse_chat_command("/w Merlin Hello there!", ChatChannel::Say);
        assert_eq!(ch, ChatChannel::Whisper);
        assert_eq!(target.as_deref(), Some("Merlin"));
        assert_eq!(msg, "Hello there!");

        let mut router = ChatRouter::new(ProfanityFilter::new(["badword"]));
        let z1 = ZoneId::new();
        let alice = ChatParticipant {
            name: "Alice".to_string(),
            zone_id: z1,
            position: Position2D::new(10, 10),
            party_id: None,
            guild_id: None,
        };
        let bob = ChatParticipant {
            name: "Bob".to_string(),
            zone_id: z1,
            position: Position2D::new(15, 10),
            party_id: None,
            guild_id: None,
        };
        let far = ChatParticipant {
            name: "Far".to_string(),
            zone_id: z1,
            position: Position2D::new(100, 100),
            party_id: None,
            guild_id: None,
        };
        let participants = vec![alice.clone(), bob, far];

        // Party chat rejected when not in a party
        assert!(router
            .route_message(&alice, ChatChannel::Party, "hi", None, &participants, 1000)
            .is_err());

        // Say filters profanity and formats HH:MM, reaching Alice and Bob (within 30 tiles) but not Far
        let (record, recips) = router
            .route_message(
                &alice,
                ChatChannel::Say,
                "This has a BadWord inside",
                None,
                &participants,
                1000,
            )
            .unwrap();
        assert_eq!(record.content, "This has a *** inside");
        assert_eq!(record.timestamp_hhmm.len(), 5);
        assert_eq!(recips, vec!["Alice", "Bob"]);
    }

    #[test]
    fn test_friends_list_online_notifications() {
        let mut fl = FriendsList::new();
        let a1 = AccountId::new();
        let a2 = AccountId::new();
        assert!(fl.add_friend(a1, a2));
        let notifs = fl.notify_online(a2, "Gandalf");
        assert_eq!(notifs.len(), 1);
        assert_eq!(notifs[0].0, a1);
        assert!(notifs[0].1.contains("Gandalf"));
        assert!(fl.remove_friend(a1, a2));
        assert!(fl.notify_online(a2, "Gandalf").is_empty());
    }

    // Property 10: Rate Limiting Enforcement
    // Validates: Requirements 8.5
    proptest! {
        #[test]
        fn proptest_chat_rate_limiting(base_time in 1_000i64..100_000) {
            let mut limiter = ChatRateLimiter::default();
            let player = "Spammer";

            // First 5 messages within 10s succeed
            for i in 0..5i64 {
                prop_assert!(limiter.check_and_record(player, base_time + i).is_ok());
            }

            // 6th message within 10s triggers 30s mute
            let mute_time = base_time + 5;
            prop_assert!(limiter.check_and_record(player, mute_time).is_err());
            prop_assert!(limiter.is_muted(player, mute_time));
            prop_assert!(limiter.is_muted(player, mute_time + 29));

            // Messages during the 30s mute are rejected
            prop_assert!(limiter.check_and_record(player, mute_time + 15).is_err());

            // After 30s mute expires, messaging resumes
            prop_assert!(limiter.check_and_record(player, mute_time + 30).is_ok());
        }
    }
}
