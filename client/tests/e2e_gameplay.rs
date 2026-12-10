//! End-to-End Gameplay Integration Test (Task 16.1)
//! Exercises client <-> server networking, movement validation, delta sync,
//! character creation, combat, quests, NPC merchant, guilds, chat, and world pathfinding.

use valkryn_client::network::{EntityInterpolator, MovementPredictor, NetworkClient};
use valkryn_server::network::{DeltaTracker, EntitySyncState, MovementValidationResult, MovementValidator, NetworkServer};
use valkryn_shared::character::Character;
use valkryn_shared::chat::{ChatParticipant, ChatRouter, ProfanityFilter};
use valkryn_shared::combat::calculate_melee_damage_with_rolls;
use valkryn_shared::guild::GuildManager;
use valkryn_shared::items::{starter_ids, ItemDatabase, ItemInstance};
use valkryn_shared::network::{opcode, Packet, PacketPayload, PlayerInput};
use valkryn_shared::npc::MerchantShop;
use valkryn_shared::quests::{QuestDatabase, QuestDefinition, QuestLog, QuestObjective, QuestRewards};
use valkryn_shared::types::{
    AccountId, Attributes, ChatChannel, Class, EntityId, EquipmentSlot, NpcId, Position2D,
    Position3D, QuestId, Race, TerrainType, ZoneId, ZoneType,
};
use valkryn_shared::world::{find_path, Portal, WorldManager, Zone};
use std::time::Duration;
use uuid::Uuid;

#[tokio::test]
async fn test_full_end_to_end_gameplay_flow() {
    // 1. Start server & connect TCP client
    let (server, mut incoming_rx) = NetworkServer::new(100);
    let addr = server.start_tcp("127.0.0.1:0".parse().unwrap()).await.unwrap();
    let mut client = NetworkClient::connect_tcp(&addr.to_string()).await.unwrap();

    // 2. Create character & equip starter sword
    let item_db = ItemDatabase::with_starter_items();
    let account_id = AccountId::new();
    let mut player = Character::create(
        account_id,
        "E2EHero",
        Race::Human,
        Class::Warrior,
        Attributes {
            strength: 25,
            dexterity: 15,
            intelligence: 15,
            constitution: 25,
            wisdom: 10,
            charisma: 10,
        },
    )
    .unwrap();
    player
        .inventory
        .add_item(ItemInstance::new(starter_ids::IRON_SWORD, 1), &item_db)
        .unwrap();
    player
        .equip_from_inventory(0, EquipmentSlot::MainHand, &item_db)
        .unwrap();

    // 3. Client predicts movement, sends packet, server validates & emits 20Hz delta
    let mut predictor = MovementPredictor::new(player.position);
    let input = PlayerInput {
        input_id: 1,
        target_position: Position2D::new(2, 1),
        timestamp: 1000,
    };
    predictor.apply_input(input.clone());
    client
        .send(Packet::from_payload(PacketPayload::PlayerInput(input)))
        .unwrap();

    let incoming = tokio::time::timeout(Duration::from_secs(2), incoming_rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(incoming.packet.opcode, opcode::PLAYER_INPUT);

    let mut validator = MovementValidator::default();
    validator.register_client(incoming.client_id, Position2D::new(0, 0), 500);
    if let PacketPayload::PlayerInput(pi) = incoming.packet.payload {
        assert_eq!(
            validator.validate_movement(incoming.client_id, &pi, TerrainType::Grass),
            MovementValidationResult::Accepted
        );
    }

    let entity_id = EntityId::new();
    let mut delta_tracker = DeltaTracker::new();
    delta_tracker.update_entity(
        entity_id,
        EntitySyncState {
            position: Position3D::new(2, 1, 0.0),
            health: player.current_health as i32,
            mana: player.current_mana as i32,
        },
    );
    let delta = delta_tracker.collect_delta().unwrap();
    server
        .send_to(
            incoming.client_id,
            Packet::from_payload(PacketPayload::DeltaUpdate(delta)),
        )
        .unwrap();

    let client_pkt = tokio::time::timeout(Duration::from_secs(2), client.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(client_pkt.opcode, opcode::DELTA_UPDATE);

    let mut interpolator = EntityInterpolator::new(100);
    interpolator.push_snapshot(entity_id, 1000, Position3D::new(2, 1, 0.0));
    assert_eq!(
        interpolator.get_interpolated(entity_id, 1100),
        Some(Position3D::new(2, 1, 0.0))
    );

    // 4. Combat & Quest completion
    let dmg = calculate_melee_damage_with_rolls(&player.derived, &player.derived, 0, 1.0, 0.99);
    assert!(dmg.amount >= 1);

    let monster_id = Uuid::new_v4();
    let quest_id = QuestId::new();
    let mut quest_db = QuestDatabase::new();
    quest_db.register(QuestDefinition {
        id: quest_id,
        name: "First Hunt".to_string(),
        description: "Slay 1 goblin".to_string(),
        giver_npc_id: NpcId::new(),
        prerequisites: vec![],
        objectives: vec![QuestObjective::KillMonsters {
            monster_id,
            count: 1,
        }],
        rewards: QuestRewards {
            experience: 1000,
            gold: 50,
            items: vec![],
        },
        level_required: 1,
        quest_item_ids: vec![],
    });
    let mut qlog = QuestLog::new();
    qlog.accept_quest(quest_id, player.level, &quest_db).unwrap();
    qlog.record_kill(monster_id, 1, &quest_db);
    qlog.complete_quest(quest_id, &mut player, &quest_db, &item_db)
        .unwrap();
    assert_eq!(player.level, 2);
    assert_eq!(player.inventory.gold, 50);

    // 5. Merchant purchase, Guild creation, Chat routing, and World portal + pathfinding
    let shop = MerchantShop::new(NpcId::new(), vec![(starter_ids::HEALTH_POTION, 10)]);
    shop.buy_item(&mut player, starter_ids::HEALTH_POTION, 2, &item_db)
        .unwrap();
    assert_eq!(player.inventory.gold, 30);

    let mut guilds = GuildManager::new();
    let gid = guilds
        .create_guild("E2EGuild", account_id, player.id, &player.name)
        .unwrap();
    assert_eq!(guilds.guilds[&gid].roster().len(), 1);

    let mut chat = ChatRouter::new(ProfanityFilter::default());
    let z1 = ZoneId::new();
    let z2 = ZoneId::new();
    let participant = ChatParticipant {
        name: player.name.clone(),
        zone_id: z1,
        position: Position2D::new(2, 1),
        party_id: None,
        guild_id: Some(gid),
    };
    let (msg, recips) = chat
        .route_message(
            &participant,
            ChatChannel::Guild,
            "GG!",
            None,
            std::slice::from_ref(&participant),
            2000,
        )
        .unwrap();
    assert_eq!(msg.content, "GG!");
    assert_eq!(recips, vec!["E2EHero"]);

    let mut world = WorldManager::new();
    let mut zone1 = Zone::new(z1, "Town", 1024, 1024, ZoneType::Safe, "town.ogg");
    zone1.portals.push(Portal {
        id: Uuid::new_v4(),
        source_zone: z1,
        source_pos: Position2D::new(10, 10),
        dest_zone: z2,
        dest_pos: Position2D::new(5, 5),
    });
    let path = find_path(&zone1, Position2D::new(2, 1), Position2D::new(10, 10), 10_000).unwrap();
    assert_eq!(path.last().copied(), Some(Position2D::new(10, 10)));
    world.register_zone(zone1);
    assert_eq!(
        world.try_teleport(z1, Position2D::new(10, 10)),
        Some((z2, Position2D::new(5, 5)))
    );

    client.disconnect("e2e complete");
    server.shutdown();
}
