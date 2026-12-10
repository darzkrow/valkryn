//! Guild System Module / Módulo del Sistema de Clanes
//! ====================================================
//! Guild creation (3-20 unique name), ranks & permissions, invitations & membership,
//! online/offline roster, 100-slot guild bank with transaction log, and guild chat.
//! See Requirements: 13.1–13.6

use crate::errors::{GameError, GameResult, ValidationError};
use crate::items::ItemInstance;
use crate::types::{AccountId, CharacterId, GuildId};
use crate::utils::validate_guild_name;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Guild bank capacity (100 slots matching database schema)
pub const GUILD_BANK_SLOTS: usize = 100;

/// Guild member ranks (Requirement 13.2) / Rangos de clan
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GuildRank {
    Leader,
    Officer,
    Member,
    Recruit,
}

impl GuildRank {
    pub fn default_permissions(&self) -> GuildPermissions {
        match self {
            GuildRank::Leader => GuildPermissions {
                can_invite: true,
                can_withdraw_items: true,
                can_manage_ranks: true,
                can_disband: true,
            },
            GuildRank::Officer => GuildPermissions {
                can_invite: true,
                can_withdraw_items: true,
                can_manage_ranks: false,
                can_disband: false,
            },
            GuildRank::Member => GuildPermissions {
                can_invite: false,
                can_withdraw_items: true,
                can_manage_ranks: false,
                can_disband: false,
            },
            GuildRank::Recruit => GuildPermissions {
                can_invite: false,
                can_withdraw_items: false,
                can_manage_ranks: false,
                can_disband: false,
            },
        }
    }
}

/// Rank-based permissions / Permisos basados en rango
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GuildPermissions {
    pub can_invite: bool,
    pub can_withdraw_items: bool,
    pub can_manage_ranks: bool,
    pub can_disband: bool,
}

/// Guild member entry / Miembro del clan
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuildMember {
    pub account_id: AccountId,
    pub character_id: CharacterId,
    pub name: String,
    pub rank: GuildRank,
    pub online: bool,
}

/// Guild bank transaction log entry / Registro de transacción del banco de clan
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuildBankTransaction {
    pub account_id: AccountId,
    pub slot_index: usize,
    pub action: String,
    pub quantity: u32,
    pub timestamp: DateTime<Utc>,
}

/// 100-slot guild bank with permission-checked withdrawals and audit log (Requirement 13.5)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildBank {
    pub slots: Vec<Option<ItemInstance>>,
    pub transactions: Vec<GuildBankTransaction>,
}

impl Default for GuildBank {
    fn default() -> Self {
        Self::new()
    }
}

impl GuildBank {
    pub fn new() -> Self {
        Self {
            slots: vec![None; GUILD_BANK_SLOTS],
            transactions: Vec::new(),
        }
    }

    pub fn deposit(&mut self, account_id: AccountId, item: ItemInstance) -> GameResult<usize> {
        let Some((idx, slot)) = self
            .slots
            .iter_mut()
            .enumerate()
            .find(|(_, s)| s.is_none())
        else {
            return Err(GameError::InventoryFull);
        };
        let qty = item.quantity;
        *slot = Some(item);
        self.transactions.push(GuildBankTransaction {
            account_id,
            slot_index: idx,
            action: "deposit".to_string(),
            quantity: qty,
            timestamp: Utc::now(),
        });
        Ok(idx)
    }

    pub fn withdraw(
        &mut self,
        account_id: AccountId,
        slot_index: usize,
        permissions: GuildPermissions,
    ) -> GameResult<ItemInstance> {
        if !permissions.can_withdraw_items {
            return Err(GameError::InsufficientPermissions(
                "Rank lacks guild bank withdrawal permission".to_string(),
            ));
        }
        let slot = self
            .slots
            .get_mut(slot_index)
            .ok_or_else(|| GameError::ItemNotFound("Invalid guild bank slot".to_string()))?;
        let item = slot
            .take()
            .ok_or_else(|| GameError::ItemNotFound("Guild bank slot is empty".to_string()))?;
        self.transactions.push(GuildBankTransaction {
            account_id,
            slot_index,
            action: "withdraw".to_string(),
            quantity: item.quantity,
            timestamp: Utc::now(),
        });
        Ok(item)
    }
}

/// Pending guild invitation / Invitación pendiente al clan
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuildInvitation {
    pub guild_id: GuildId,
    pub invitee_character: CharacterId,
    pub inviter_account: AccountId,
}

/// Guild state / Estado del clan
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Guild {
    pub id: GuildId,
    pub name: String,
    pub leader: AccountId,
    pub members: Vec<GuildMember>,
    pub bank: GuildBank,
    pub created_at: DateTime<Utc>,
}

impl Guild {
    /// Return full guild roster (online and offline members) (Requirement 13.4).
    pub fn roster(&self) -> &[GuildMember] {
        &self.members
    }

    /// Return online member character IDs for guild chat routing (Requirement 13.6).
    pub fn guild_chat_recipients(&self) -> Vec<CharacterId> {
        self.members
            .iter()
            .filter(|m| m.online)
            .map(|m| m.character_id)
            .collect()
    }

    pub fn find_member(&self, character_id: CharacterId) -> Option<&GuildMember> {
        self.members.iter().find(|m| m.character_id == character_id)
    }

    pub fn find_member_mut(&mut self, character_id: CharacterId) -> Option<&mut GuildMember> {
        self.members
            .iter_mut()
            .find(|m| m.character_id == character_id)
    }
}

/// Manages guild creation, invitations, membership, roster, bank, and guild chat.
#[derive(Debug, Default)]
pub struct GuildManager {
    pub guilds: HashMap<GuildId, Guild>,
    pub pending_invites: Vec<GuildInvitation>,
}

impl GuildManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a new guild with a unique 3-20 alphanumeric name and set creator as Leader.
    pub fn create_guild(
        &mut self,
        name: impl Into<String>,
        leader_account: AccountId,
        leader_character: CharacterId,
        leader_name: impl Into<String>,
    ) -> Result<GuildId, GameError> {
        let name = name.into();
        if !validate_guild_name(&name) {
            return Err(GameError::InsufficientPermissions(
                ValidationError::InvalidInput("Guild name must be 3-20 alphanumeric characters".to_string())
                    .to_string(),
            ));
        }

        if self
            .guilds
            .values()
            .any(|g| g.name.eq_ignore_ascii_case(&name))
        {
            return Err(GameError::GuildNameTaken);
        }

        if self
            .guilds
            .values()
            .any(|g| g.find_member(leader_character).is_some())
        {
            return Err(GameError::AlreadyInGuild);
        }

        let id = GuildId::new();
        let guild = Guild {
            id,
            name,
            leader: leader_account,
            members: vec![GuildMember {
                account_id: leader_account,
                character_id: leader_character,
                name: leader_name.into(),
                rank: GuildRank::Leader,
                online: true,
            }],
            bank: GuildBank::new(),
            created_at: Utc::now(),
        };
        self.guilds.insert(id, guild);
        Ok(id)
    }

    /// Invite a player to `guild_id` if `inviter_character` has `can_invite` permission.
    pub fn invite_player(
        &mut self,
        guild_id: GuildId,
        inviter_character: CharacterId,
        invitee_character: CharacterId,
    ) -> GameResult<()> {
        if self
            .guilds
            .values()
            .any(|g| g.find_member(invitee_character).is_some())
        {
            return Err(GameError::AlreadyInGuild);
        }

        let guild = self
            .guilds
            .get(&guild_id)
            .ok_or_else(|| GameError::GuildNotFound(format!("{:?}", guild_id)))?;
        let inviter = guild
            .find_member(inviter_character)
            .ok_or(GameError::NotInGuild)?;

        if !inviter.rank.default_permissions().can_invite {
            return Err(GameError::InsufficientPermissions(
                "Rank cannot invite players".to_string(),
            ));
        }

        if !self
            .pending_invites
            .iter()
            .any(|i| i.guild_id == guild_id && i.invitee_character == invitee_character)
        {
            self.pending_invites.push(GuildInvitation {
                guild_id,
                invitee_character,
                inviter_account: inviter.account_id,
            });
        }
        Ok(())
    }

    /// Accept a pending guild invitation, joining as `Recruit`.
    pub fn accept_invitation(
        &mut self,
        guild_id: GuildId,
        account_id: AccountId,
        character_id: CharacterId,
        name: impl Into<String>,
    ) -> GameResult<()> {
        let Some(pos) = self
            .pending_invites
            .iter()
            .position(|i| i.guild_id == guild_id && i.invitee_character == character_id)
        else {
            return Err(GameError::GuildNotFound("Invitation not found".to_string()));
        };
        self.pending_invites.remove(pos);

        let guild = self
            .guilds
            .get_mut(&guild_id)
            .ok_or_else(|| GameError::GuildNotFound(format!("{:?}", guild_id)))?;

        guild.members.push(GuildMember {
            account_id,
            character_id,
            name: name.into(),
            rank: GuildRank::Recruit,
            online: true,
        });
        Ok(())
    }

    /// Decline a pending guild invitation.
    pub fn decline_invitation(&mut self, guild_id: GuildId, character_id: CharacterId) {
        self.pending_invites
            .retain(|i| !(i.guild_id == guild_id && i.invitee_character == character_id));
    }

    /// Leave `guild_id`. If the last member leaves, the guild is removed.
    pub fn leave_guild(&mut self, guild_id: GuildId, character_id: CharacterId) -> GameResult<()> {
        let guild = self
            .guilds
            .get_mut(&guild_id)
            .ok_or_else(|| GameError::GuildNotFound(format!("{:?}", guild_id)))?;

        let prev_len = guild.members.len();
        guild.members.retain(|m| m.character_id != character_id);
        if guild.members.len() == prev_len {
            return Err(GameError::NotInGuild);
        }
        if guild.members.is_empty() {
            self.guilds.remove(&guild_id);
        }
        Ok(())
    }

    /// Promote or demote a member (requires `can_manage_ranks`).
    pub fn set_member_rank(
        &mut self,
        guild_id: GuildId,
        actor_character: CharacterId,
        target_character: CharacterId,
        new_rank: GuildRank,
    ) -> GameResult<()> {
        let guild = self
            .guilds
            .get_mut(&guild_id)
            .ok_or_else(|| GameError::GuildNotFound(format!("{:?}", guild_id)))?;
        let actor_perms = guild
            .find_member(actor_character)
            .ok_or(GameError::NotInGuild)?
            .rank
            .default_permissions();
        if !actor_perms.can_manage_ranks {
            return Err(GameError::InsufficientPermissions(
                "Only Leader can manage ranks".to_string(),
            ));
        }
        let target = guild
            .find_member_mut(target_character)
            .ok_or(GameError::NotInGuild)?;
        target.rank = new_rank;
        Ok(())
    }

    /// Deposit an item into the guild bank (allowed for all guild members).
    pub fn deposit_to_bank(
        &mut self,
        guild_id: GuildId,
        character_id: CharacterId,
        item: ItemInstance,
    ) -> GameResult<usize> {
        let guild = self
            .guilds
            .get_mut(&guild_id)
            .ok_or_else(|| GameError::GuildNotFound(format!("{:?}", guild_id)))?;
        let account_id = guild
            .find_member(character_id)
            .ok_or(GameError::NotInGuild)?
            .account_id;
        guild.bank.deposit(account_id, item)
    }

    /// Withdraw an item from the guild bank (permission-checked by rank).
    pub fn withdraw_from_bank(
        &mut self,
        guild_id: GuildId,
        character_id: CharacterId,
        slot_index: usize,
    ) -> GameResult<ItemInstance> {
        let guild = self
            .guilds
            .get_mut(&guild_id)
            .ok_or_else(|| GameError::GuildNotFound(format!("{:?}", guild_id)))?;
        let member = guild
            .find_member(character_id)
            .ok_or(GameError::NotInGuild)?;
        let perms = member.rank.default_permissions();
        let account_id = member.account_id;
        guild.bank.withdraw(account_id, slot_index, perms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::starter_ids;

    #[test]
    fn test_guild_creation_invites_ranks_bank_and_chat() {
        let mut mgr = GuildManager::new();
        let leader_acc = AccountId::new();
        let leader_ch = CharacterId::new();
        let member_acc = AccountId::new();
        let member_ch = CharacterId::new();

        let gid = mgr
            .create_guild("Vanguard", leader_acc, leader_ch, "Arthur")
            .unwrap();

        // Duplicate name rejected (case-insensitive)
        assert!(matches!(
            mgr.create_guild("vanguard", AccountId::new(), CharacterId::new(), "Other"),
            Err(GameError::GuildNameTaken)
        ));

        // Invite, decline, re-invite, accept
        mgr.invite_player(gid, leader_ch, member_ch).unwrap();
        mgr.decline_invitation(gid, member_ch);
        assert!(mgr.pending_invites.is_empty());

        mgr.invite_player(gid, leader_ch, member_ch).unwrap();
        mgr.accept_invitation(gid, member_acc, member_ch, "Lancelot")
            .unwrap();

        // Roster & online chat recipients
        assert_eq!(mgr.guilds[&gid].roster().len(), 2);
        assert_eq!(mgr.guilds[&gid].guild_chat_recipients().len(), 2);

        // Recruit deposits item; cannot withdraw until promoted to Member
        let slot = mgr
            .deposit_to_bank(gid, member_ch, ItemInstance::new(starter_ids::IRON_SWORD, 1))
            .unwrap();
        assert!(matches!(
            mgr.withdraw_from_bank(gid, member_ch, slot),
            Err(GameError::InsufficientPermissions(_))
        ));

        mgr.set_member_rank(gid, leader_ch, member_ch, GuildRank::Member)
            .unwrap();
        let withdrawn = mgr.withdraw_from_bank(gid, member_ch, slot).unwrap();
        assert_eq!(withdrawn.definition_id, starter_ids::IRON_SWORD);
        assert_eq!(mgr.guilds[&gid].bank.transactions.len(), 2);

        // Leave guild
        mgr.leave_guild(gid, member_ch).unwrap();
        assert_eq!(mgr.guilds[&gid].roster().len(), 1);
    }
}
