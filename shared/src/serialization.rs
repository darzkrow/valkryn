//! Serialization Helpers Module / Módulo de Ayudas de Serialización
//! =================================================================
//! Helper functions for serializing, deserializing, and framing game data.
//! Funciones de ayuda para serializar, deserializar y entramar datos del juego.

use crate::errors::NetworkError;
use crate::network::Packet;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Maximum permitted packet frame size (1 MiB) / Tamaño máximo de trama de paquete
pub const MAX_PACKET_SIZE: usize = 1024 * 1024;

// ============================================================================
// JSON Serialization / Serialización JSON
// ============================================================================

/// Serialize struct to JSON string / Serializar struct a cadena JSON
pub fn to_json<T: serde::Serialize>(value: &T) -> Result<String, NetworkError> {
    serde_json::to_string(value).map_err(|e| NetworkError::SerializationError(e.to_string()))
}

/// Deserialize struct from JSON string / Deserializar struct de cadena JSON
pub fn from_json<T: serde::de::DeserializeOwned>(json: &str) -> Result<T, NetworkError> {
    serde_json::from_str(json).map_err(|e| NetworkError::SerializationError(e.to_string()))
}

// ============================================================================
// Binary Serialization / Serialización Binaria
// ============================================================================

/// Serialize struct to binary using bincode
/// Serializar struct a binario usando bincode
pub fn to_binary<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, NetworkError> {
    bincode::serialize(value).map_err(|e| NetworkError::SerializationError(e.to_string()))
}

/// Deserialize struct from binary using bincode
/// Deserializar struct de binario usando bincode
pub fn from_binary<T: serde::de::DeserializeOwned>(data: &[u8]) -> Result<T, NetworkError> {
    bincode::deserialize(data).map_err(|e| NetworkError::SerializationError(e.to_string()))
}

// ============================================================================
// Packet Serialization & Framing / Serialización y Entramado de Paquetes
// ============================================================================

/// Serialize packet to binary / Serializar paquete a binario
pub fn serialize_packet(packet: &Packet) -> Result<Vec<u8>, NetworkError> {
    to_binary(packet)
}

/// Deserialize packet from binary / Deserializar paquete de binario
pub fn deserialize_packet(data: &[u8]) -> Result<Packet, NetworkError> {
    from_binary(data)
}

/// Encode a packet into a 4-byte big-endian length-prefixed frame.
pub fn encode_frame(packet: &Packet) -> Result<Vec<u8>, NetworkError> {
    let payload = serialize_packet(packet)?;
    if payload.len() > MAX_PACKET_SIZE {
        return Err(NetworkError::InvalidPacket(format!(
            "Packet payload size {} exceeds maximum {}",
            payload.len(),
            MAX_PACKET_SIZE
        )));
    }
    let len_bytes = (payload.len() as u32).to_be_bytes();
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&len_bytes);
    frame.extend_from_slice(&payload);
    Ok(frame)
}

/// Decode a single 4-byte big-endian length-prefixed frame into a `Packet`.
pub fn decode_frame(frame: &[u8]) -> Result<Packet, NetworkError> {
    if frame.len() < 4 {
        return Err(NetworkError::InvalidPacket(
            "Frame too short for 4-byte length header".to_string(),
        ));
    }
    let len = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;
    if len == 0 || len > MAX_PACKET_SIZE {
        return Err(NetworkError::InvalidPacket(format!(
            "Invalid frame length: {}",
            len
        )));
    }
    if frame.len() < 4 + len {
        return Err(NetworkError::InvalidPacket(format!(
            "Truncated frame: expected {} bytes, got {}",
            4 + len,
            frame.len()
        )));
    }
    deserialize_packet(&frame[4..4 + len])
}

/// Write a length-prefixed packet asynchronously to a Tokio `AsyncWrite` stream.
pub async fn write_packet<W: AsyncWrite + Unpin>(
    writer: &mut W,
    packet: &Packet,
) -> Result<(), NetworkError> {
    let frame = encode_frame(packet)?;
    writer
        .write_all(&frame)
        .await
        .map_err(|e| NetworkError::ConnectionClosed(e.to_string()))?;
    writer
        .flush()
        .await
        .map_err(|e| NetworkError::ConnectionClosed(e.to_string()))?;
    Ok(())
}

/// Read a length-prefixed packet asynchronously from a Tokio `AsyncRead` stream.
pub async fn read_packet<R: AsyncRead + Unpin>(reader: &mut R) -> Result<Packet, NetworkError> {
    let mut len_buf = [0u8; 4];
    reader
        .read_exact(&mut len_buf)
        .await
        .map_err(|e| NetworkError::ConnectionClosed(e.to_string()))?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > MAX_PACKET_SIZE {
        return Err(NetworkError::InvalidPacket(format!(
            "Invalid incoming packet length: {}",
            len
        )));
    }
    let mut buf = vec![0u8; len];
    reader
        .read_exact(&mut buf)
        .await
        .map_err(|e| NetworkError::ConnectionClosed(e.to_string()))?;
    deserialize_packet(&buf)
}

// ============================================================================
// Tests / Pruebas
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::*;
    use crate::types::*;
    use proptest::prelude::*;

    #[test]
    fn test_json_serialization() {
        let pos = Position2D::new(10, 20);
        let json = to_json(&pos).unwrap();
        let pos2: Position2D = from_json(&json).unwrap();
        assert_eq!(pos, pos2);
    }

    #[test]
    fn test_binary_serialization() {
        let pos = Position2D::new(10, 20);
        let binary = to_binary(&pos).unwrap();
        let pos2: Position2D = from_binary(&binary).unwrap();
        assert_eq!(pos, pos2);
    }

    #[test]
    fn test_packet_serialization() {
        let packet = Packet::new(
            opcode::KEEP_ALIVE,
            PacketPayload::KeepAlive(KeepAlive { timestamp: 12345 }),
        );

        let binary = serialize_packet(&packet).unwrap();
        let packet2: Packet = deserialize_packet(&binary).unwrap();

        assert_eq!(packet.opcode, packet2.opcode);
        assert_eq!(packet.sequence, packet2.sequence);
    }

    #[test]
    fn test_all_packet_payloads_roundtrip() {
        let payloads: Vec<PacketPayload> = vec![
            PacketPayload::AuthRequest(AuthRequest {
                username: "hero1".to_string(),
                password: "secret_password".to_string(),
                client_version: 1,
            }),
            PacketPayload::AuthResponse(AuthResponse {
                success: true,
                token: Some(SessionToken::new()),
                characters: vec![CharacterInfo {
                    id: CharacterId::new(),
                    name: "Arthur".to_string(),
                    level: 10,
                    race: Race::Human,
                    class: Class::Warrior,
                }],
                error_message: None,
            }),
            PacketPayload::PlayerInput(PlayerInput {
                input_id: 42,
                target_position: Position2D::new(12, 34),
                timestamp: 1_700_000_000_000,
            }),
            PacketPayload::EntityUpdate(EntityUpdate {
                entity_id: EntityId::new(),
                position: Position3D::new(5, 6, 1.5),
                rotation: 1.25,
                animation: "walk".to_string(),
            }),
            PacketPayload::DeltaUpdate(DeltaUpdate {
                updates: vec![EntityDelta {
                    entity_id: EntityId::new(),
                    position: Some(Position3D::new(7, 8, 0.0)),
                    health: Some(95),
                    mana: None,
                }],
            }),
            PacketPayload::CombatAction(CombatAction {
                action_type: CombatActionType::UseSkill,
                target_id: Some(EntityId::new()),
                skill_id: Some("fireball".to_string()),
            }),
            PacketPayload::CombatResult(CombatResult {
                target_id: EntityId::new(),
                damage: 45,
                is_critical: true,
                remaining_health: 55,
                killed: false,
            }),
            PacketPayload::ChatMessage(ChatMessage {
                channel: ChatChannel::Whisper,
                content: "Meet at town".to_string(),
                recipient: Some("Merlin".to_string()),
            }),
            PacketPayload::ChatBroadcast(ChatBroadcast {
                channel: ChatChannel::Say,
                sender: "Arthur".to_string(),
                content: "Hello world".to_string(),
                timestamp: "12:34".to_string(),
            }),
            PacketPayload::InventoryOperation(InventoryOperation {
                operation: InventoryOpType::Move,
                source_slot: 0,
                dest_slot: Some(5),
                quantity: 3,
            }),
            PacketPayload::InventoryUpdate(InventoryUpdate {
                slots: vec![SlotUpdate {
                    slot: 5,
                    item_id: Some(ItemInstanceId::new()),
                    definition_id: Some(ItemDefinitionId::new()),
                    quantity: 3,
                }],
            }),
            PacketPayload::QuestAction(QuestAction {
                action_type: QuestActionType::Accept,
                quest_id: QuestId::new(),
            }),
            PacketPayload::QuestUpdate(QuestUpdate {
                active_quests: vec![QuestProgress {
                    quest_id: QuestId::new(),
                    objectives: vec![ObjectiveProgress {
                        index: 0,
                        current: 2,
                        required: 5,
                    }],
                    completed: false,
                }],
                new_available: None,
            }),
            PacketPayload::NpcDialogue(NpcDialogue {
                npc_id: NpcId::new(),
                node_id: "greeting".to_string(),
                selected_option: Some(0),
                text: "Welcome adventurer!".to_string(),
                options: vec!["Show wares".to_string(), "Goodbye".to_string()],
            }),
            PacketPayload::NpcShop(NpcShop {
                npc_id: NpcId::new(),
                action: NpcShopAction::Buy,
                item_definition_id: Some(ItemDefinitionId::new()),
                quantity: 2,
                items: vec![ShopItemEntry {
                    item_definition_id: ItemDefinitionId::new(),
                    price: 50,
                    stock: Some(10),
                }],
            }),
            PacketPayload::GuildAction(GuildAction {
                action: GuildActionType::Create,
                guild_name: Some("Knights".to_string()),
                target_player: None,
                rank: None,
            }),
            PacketPayload::GuildUpdate(GuildUpdate {
                guild_id: Some(GuildId::new()),
                guild_name: Some("Knights".to_string()),
                message: "Guild created".to_string(),
                online_members: vec!["Arthur".to_string()],
            }),
            PacketPayload::KeepAlive(KeepAlive {
                timestamp: 1_700_000_000,
            }),
            PacketPayload::Disconnect(Disconnect::from_reason(&DisconnectReason::ClientRequested)),
        ];

        assert_eq!(payloads.len(), 19);
        for payload in payloads {
            let expected_opcode = payload.opcode();
            let packet = Packet::from_payload(payload);
            assert_eq!(packet.opcode, expected_opcode);

            let frame = encode_frame(&packet).unwrap();
            let decoded = decode_frame(&frame).unwrap();
            assert_eq!(decoded.opcode, expected_opcode);
            assert_eq!(decoded.sequence, packet.sequence);
            assert_eq!(decoded.payload.opcode(), expected_opcode);
        }
    }

    #[test]
    fn test_frame_validation_errors() {
        assert!(decode_frame(&[0, 1]).is_err());

        let mut oversized = ((MAX_PACKET_SIZE as u32) + 1).to_be_bytes().to_vec();
        oversized.extend_from_slice(&[0u8; 8]);
        assert!(decode_frame(&oversized).is_err());

        let zero_len = 0u32.to_be_bytes();
        assert!(decode_frame(&zero_len).is_err());
    }

    #[tokio::test]
    async fn test_async_stream_packet_roundtrip() {
        let (mut writer, mut reader) = tokio::io::duplex(1024);
        let packet = Packet::from_payload(PacketPayload::KeepAlive(KeepAlive {
            timestamp: 99_999,
        }));
        write_packet(&mut writer, &packet).await.unwrap();
        drop(writer);

        let received = read_packet(&mut reader).await.unwrap();
        assert_eq!(received.opcode, opcode::KEEP_ALIVE);
        assert_eq!(received.sequence, packet.sequence);
    }

    // Property 14: Position Serialization Round-Trip
    // Validates: Requirements 2.4, 16.1
    proptest! {
        #[test]
        fn proptest_position_serialization_roundtrip(
            x in any::<i32>(),
            y in any::<i32>(),
            z in -10000.0f32..10000.0f32,
        ) {
            let pos2d = Position2D::new(x, y);
            let bin2d = to_binary(&pos2d).unwrap();
            let dec2d: Position2D = from_binary(&bin2d).unwrap();
            prop_assert_eq!(dec2d, pos2d);

            let pos3d = Position3D::new(x, y, z);
            let bin3d = to_binary(&pos3d).unwrap();
            let dec3d: Position3D = from_binary(&bin3d).unwrap();
            prop_assert_eq!(dec3d, pos3d);
        }
    }
}
