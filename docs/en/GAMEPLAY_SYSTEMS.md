# Valkryn — Gameplay Systems

[Español (ES)](../es/SISTEMAS_DE_JUEGO.md) | [Back to README](../../README.md)

## 1. Isometric Rendering Engine (`client/src/isometric/`)
- **Projection**: Classic 2:1 isometric projection (`screen_x = (x - y) * half_w`, `screen_y = (x + y) * half_h`).
- **Tile Sizes**: `Tile64x32` (64×32), `Tile128x64` (128×64), `Tile256x128` (256×128).
- **Z-Ordering**: Depth priority `y + (height * 10.0) as i32` mapped to Bevy orthographic Z.
- **Viewport Culling**: 80×60 tile default viewport (`cull_visible_tiles`) with edge clamping and ambient occlusion darkening (`ambient_occlusion_factor`).
- **Parallax**: `ParallaxBackground` supports multiple ordered layers with independent X/Y scroll speeds.

## 2. Character & Equipment System (`shared/src/character.rs`)
- **Races**: `Human`, `Elf`, `Dwarf`, `Orc`.
- **Classes**: `Warrior`, `Mage`, `Rogue`, `Cleric` (Dwarves and Orcs restrict `Mage`).
- **Attributes**: `Strength`, `Dexterity`, `Intelligence`, `Constitution`, `Wisdom`, `Charisma`.
  - Starting characters distribute **100** total points, each between **5** and **50** inclusive.
  - Each level-up grants **+5** unspent attribute points.
- **Derived Stats**:
  - `max_health = Constitution * 10`
  - `max_mana = Intelligence * 10`
  - `max_stamina = Dexterity * 10`
  - `attack_power = 10 + Strength`, `defense = 5 + Constitution / 2`, `crit_chance = 0.05 + Dexterity * 0.001`
- **Equipment Slots (10)**: `Head`, `Chest`, `Legs`, `Feet`, `Hands`, `MainHand`, `OffHand`, `RingLeft`, `RingRight`, `Amulet`. Equipping/unequipping recalculates derived stats immediately and enforces level requirements.

## 3. Inventory & Item System (`shared/src/items.rs`, `shared/src/inventory.rs`)
- **Quality Tiers**: `Common` (White), `Uncommon` (Green), `Rare` (Blue), `Epic` (Purple), `Legendary` (Orange).
- **20-Slot Inventory**: Atomic `add_item` with stack merging up to `stack_size`, `remove_item`, `move_item`, adjacent stack combining (`combine_adjacent_stacks`), gold tracking, 3-tile pickup range (`can_pick_up`), and context actions (`Use`, `Equip`, `Drop`, `Trade`).

## 4. Combat System (`shared/src/combat.rs`, `client/src/combat.rs`)
- **Damage Formula**: `(Attack - Defense) * Random(0.9, 1.1)`, multiplied by `2.0` on critical hits, minimum `1` damage.
- **Attack Speed & Skills**: Base 1.0 attack/sec modified by weapon speed (`AttackSpeedTracker`); `SkillBook` validates mana cost and cooldowns in seconds.
- **Death & Respawn**: At 0 HP, enters `Dead` state for **30 seconds** before respawning at the nearest safe location (`DeathRespawnState`).
- **PvP / Safe Zones**: `check_pvp_allowed` blocks player-vs-player damage in `Safe`/`PvE` zones with a warning message; enabled in `PvP` zones.
- **Floating Damage Numbers**: Displayed for **1.5 seconds** with `CRIT` indicators (`DamageVisualizationPlugin`).

## 5. Quest System (`shared/src/quests.rs`, `client/src/quest_ui.rs`)
- **Objectives**: `KillMonsters`, `CollectItems`, `TalkToNpc`, `ReachLocation`.
- **Lifecycle**: Prerequisite & level gating (`available_quests_for_npc`), clamped objective progress tracking, reward granting (XP, gold, items), quest abandonment removing quest items from inventory, and `'J'`-key journal toggle (`QuestJournalPlugin`).

## 6. NPC & AI System (`shared/src/npc.rs`)
- **NPC Types**: `Merchant`, `Trainer`, `QuestGiver`, `Guard`, `Monster`, `Boss`.
- **AI State Machine**: `Idle`, `Patrolling` (waypoints), `Chasing` (aggro range 10 tiles), `Attacking`, `Returning` (leashes beyond aggro + 5 = 15 tiles), `Dead` (60s configurable respawn).
- **Dialogue & Shop**: Branching `DialogueTree` (with quest offers) and `MerchantShop` buy/sell transactions.

## 7. Chat, Friends & Guilds (`shared/src/chat.rs`, `shared/src/guild.rs`)
- **Chat**: `Say` (30-tile radius), `Shout` (zone-wide), `Whisper` (`/w [name] [msg]`), `Party`, `Guild`, `HH:MM` timestamps, configurable `ProfanityFilter`, `ChatRateLimiter` (>5 msgs in 10s -> 30s mute), and `FriendsList` online notifications.
- **Guilds**: Unique 3–20 alphanumeric names, ranks (`Leader`, `Officer`, `Member`, `Recruit`) with permissions, invites, online/offline roster, 100-slot `GuildBank` with transaction audit log, and guild chat routing.

## 8. World, Audio & UI (`shared/src/world.rs`, `client/src/audio.rs`, `client/src/ui.rs`)
- **World**: `1024×1024`+ zones, `32×32` chunk streaming, terrain speed multipliers (`Water` 50%, `Mountain` 25%, `Forest` 75%, `Snow` 75%, `Grass`/`Desert` 100%), zone boundary transitions, portals, private party `DungeonInstance`s, and A* `find_path`.
- **Audio**: OGG/WAV/MP3 support, `Music`/`Sfx`/`Voice` channels, zone music crossfades, 3D spatial stereo panning, JSON-persisted volumes.
- **UI**: Health/Mana/XP HUD bars, 10-slot skill bar (`1`–`0`), inventory (`B`), minimap (`M`), character sheet (`C`), quest journal (`J`), 5s auto-dismiss notifications, targeting reticle, aspect-ratio viewport scaling, and externalized EN/ES localization.
