//! Network Protocol Module / Módulo de Protocolo de Red
//! ====================================================
//! Network packet definitions and serialization for client-server communication.
//! Definiciones de paquetes de red y serialización para comunicación cliente-servidor.
//!
//! The protocol uses binary serialization with bincode for efficiency.
//! El protocolo usa serialización binaria con bincode para eficiencia.

use serde::{Deserialize, Serialize};
use crate::types::*;

// ============================================================================
// Packet Structure / Estructura de Paquete
// ============================================================================

/// Network packet envelope / Sobre de paquete de red
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Packet {
    /// Packet opcode (message type) / Opcode del paquete (tipo de mensaje)
    pub opcode: u16,
    /// Sequence number for ordering / Número de secuencia para ordenamiento
    pub sequence: u32,
    /// Packet payload / Carga útil del paquete
    pub payload: PacketPayload,
}

impl Packet {
    /// Create a new packet / Crear un nuevo paquete
    pub fn new(opcode: u16, payload: PacketPayload) -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT_SEQUENCE: AtomicU32 = AtomicU32::new(1);
        let sequence = NEXT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        Self { opcode, sequence, payload }
    }
}

// ============================================================================
// Packet Opcodes / Opcodes de Paquete
// ============================================================================

/// Packet opcode constants / Constantes de opcode de paquete
pub mod opcode {
    // Authentication / Autenticación
    pub const AUTH_REQUEST: u16 = 0x01;
    pub const AUTH_RESPONSE: u16 = 0x02;

    // Movement / Movimiento
    pub const PLAYER_INPUT: u16 = 0x10;
    pub const ENTITY_UPDATE: u16 = 0x11;
    pub const DELTA_UPDATE: u16 = 0x12;

    // Combat / Combate
    pub const COMBAT_ACTION: u16 = 0x20;
    pub const COMBAT_RESULT: u16 = 0x21;

    // Chat / Chat
    pub const CHAT_MESSAGE: u16 = 0x30;
    pub const CHAT_BROADCAST: u16 = 0x31;

    // Inventory / Inventario
    pub const INVENTORY_OPERATION: u16 = 0x40;
    pub const INVENTORY_UPDATE: u16 = 0x41;

    // Quests / Misiones
    pub const QUEST_ACTION: u16 = 0x50;
    pub const QUEST_UPDATE: u16 = 0x51;

    // NPC Interaction / Interacción con NPC
    pub const NPC_DIALOGUE: u16 = 0x60;
    pub const NPC_SHOP: u16 = 0x61;

    // Guild / Clan
    pub const GUILD_ACTION: u16 = 0x70;
    pub const GUILD_UPDATE: u16 = 0x71;

    // System / Sistema
    pub const KEEP_ALIVE: u16 = 0xF0;
    pub const DISCONNECT: u16 = 0xFF;
}

// ============================================================================
// Authentication Packets / Paquetes de Autenticación
// ============================================================================

/// Authentication request from client / Solicitud de autenticación del cliente
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthRequest {
    /// Username / Nombre de usuario
    pub username: String,
    /// Password / Contraseña
    pub password: String,
    /// Client version / Versión del cliente
    pub client_version: u32,
}

/// Authentication response from server / Respuesta de autenticación del servidor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    /// Success flag / Bandera de éxito
    pub success: bool,
    /// Session token if successful / Token de sesión si tiene éxito
    pub token: Option<SessionToken>,
    /// Character list if logged in / Lista de personajes si ha iniciado sesión
    pub characters: Vec<CharacterInfo>,
    /// Error message if failed / Mensaje de error si falló
    pub error_message: Option<String>,
}

/// Character summary for selection screen / Resumen de personaje para pantalla de selección
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterInfo {
    /// Character ID / ID del personaje
    pub id: CharacterId,
    /// Character name / Nombre del personaje
    pub name: String,
    /// Character level / Nivel del personaje
    pub level: u32,
    /// Character race / Raza del personaje
    pub race: Race,
    /// Character class / Clase del personaje
    pub class: Class,
}

// ============================================================================
// Movement Packets / Paquetes de Movimiento
// ============================================================================

/// Player movement input from client / Entrada de movimiento del jugador del cliente
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerInput {
    /// Input sequence / Secuencia de entrada
    pub input_id: u32,
    /// Target position / Posición objetivo
    pub target_position: Position2D,
    /// Timestamp when input was created / Marca de tiempo cuando se creó la entrada
    pub timestamp: i64,
}

/// Entity position update from server / Actualización de posición de entidad del servidor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityUpdate {
    /// Entity ID / ID de entidad
    pub entity_id: EntityId,
    /// New position / Nueva posición
    pub position: Position3D,
    /// Rotation / Rotación
    pub rotation: f32,
    /// Animation state / Estado de animación
    pub animation: String,
}

/// Delta update containing only changed values
/// Actualización delta conteniendo solo valores cambiados
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaUpdate {
    /// Updates / Actualizaciones
    pub updates: Vec<EntityDelta>,
}

/// Single entity delta / Delta de una sola entidad
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityDelta {
    /// Entity ID / ID de entidad
    pub entity_id: EntityId,
    /// Position change (if Some) / Cambio de posición (si es Some)
    pub position: Option<Position3D>,
    /// Health change (if Some) / Cambio de salud (si es Some)
    pub health: Option<i32>,
    /// Mana change (if Some) / Cambio de mana (si es Some)
    pub mana: Option<i32>,
}

// ============================================================================
// Combat Packets / Paquetes de Combate
// ============================================================================

/// Combat action from client / Acción de combate del cliente
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatAction {
    /// Action type / Tipo de acción
    pub action_type: CombatActionType,
    /// Target entity ID / ID de entidad objetivo
    pub target_id: Option<EntityId>,
    /// Skill ID if using skill / ID de habilidad si usa habilidad
    pub skill_id: Option<String>,
}

/// Combat action types / Tipos de acción de combate
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CombatActionType {
    Attack,
    UseSkill,
    UseItem,
    CastSpell,
}

/// Combat result from server / Resultado de combate del servidor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatResult {
    /// Target entity / Entidad objetivo
    pub target_id: EntityId,
    /// Damage dealt / Daño causado
    pub damage: i32,
    /// Critical hit flag / Bandera de golpe crítico
    pub is_critical: bool,
    /// Remaining health / Salud restante
    pub remaining_health: i32,
    /// Kill flag / Bandera de muerte
    pub killed: bool,
}

// ============================================================================
// Chat Packets / Paquetes de Chat
// ============================================================================

/// Chat message from client / Mensaje de chat del cliente
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// Channel / Canal
    pub channel: ChatChannel,
    /// Message content / Contenido del mensaje
    pub content: String,
    /// Recipient for whispers / Destinatario para susurros
    pub recipient: Option<String>,
}

/// Chat broadcast from server / Difusión de chat del servidor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatBroadcast {
    /// Channel / Canal
    pub channel: ChatChannel,
    /// Sender name / Nombre del remitente
    pub sender: String,
    /// Message content / Contenido del mensaje
    pub content: String,
    /// Timestamp / Marca de tiempo
    pub timestamp: String,
}

// ============================================================================
// Inventory Packets / Paquetes de Inventario
// ============================================================================

/// Inventory operation from client / Operación de inventario del cliente
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryOperation {
    /// Operation type / Tipo de operación
    pub operation: InventoryOpType,
    /// Source slot / Ranura de origen
    pub source_slot: u32,
    /// Destination slot (for moves) / Ranura de destino (para movimientos)
    pub dest_slot: Option<u32>,
    /// Item quantity / Cantidad de ítem
    pub quantity: u32,
}

/// Inventory operation types / Tipos de operación de inventario
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InventoryOpType {
    Move,
    Split,
    Use,
    Drop,
    Equip,
    Unequip,
}

/// Inventory update from server / Actualización de inventario del servidor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryUpdate {
    /// Slot updates / Actualizaciones de ranura
    pub slots: Vec<SlotUpdate>,
}

/// Single slot update / Actualización de una sola ranura
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotUpdate {
    /// Slot index / Índice de ranura
    pub slot: u32,
    /// Item ID if present / ID de ítem si está presente
    pub item_id: Option<ItemInstanceId>,
    /// Item definition ID / ID de definición de ítem
    pub definition_id: Option<ItemDefinitionId>,
    /// Quantity / Cantidad
    pub quantity: u32,
}

// ============================================================================
// Quest Packets / Paquetes de Misión
// ============================================================================

/// Quest action from client / Acción de misión del cliente
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestAction {
    /// Action type / Tipo de acción
    pub action_type: QuestActionType,
    /// Quest ID / ID de misión
    pub quest_id: QuestId,
}

/// Quest action types / Tipos de acción de misión
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum QuestActionType {
    Accept,
    Abandon,
    Complete,
}

/// Quest update from server / Actualización de misión del servidor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestUpdate {
    /// Active quests / Misiones activas
    pub active_quests: Vec<QuestProgress>,
    /// New quest available / Nueva misión disponible
    pub new_available: Option<QuestId>,
}

/// Quest progress tracking / Seguimiento de progreso de misión
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestProgress {
    /// Quest ID / ID de misión
    pub quest_id: QuestId,
    /// Objective progress / Progreso de objetivo
    pub objectives: Vec<ObjectiveProgress>,
    /// Completed flag / Bandera de completado
    pub completed: bool,
}

/// Objective progress / Progreso de objetivo
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectiveProgress {
    /// Objective index / Índice de objetivo
    pub index: u32,
    /// Current progress / Progreso actual
    pub current: u32,
    /// Required count / Cantidad requerida
    pub required: u32,
}

// ============================================================================
// NPC & Guild Packets / Paquetes de NPC y Clan
// ============================================================================

/// NPC dialogue interaction packet (0x60) / Paquete de diálogo con NPC
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcDialogue {
    pub npc_id: NpcId,
    pub node_id: String,
    pub selected_option: Option<u32>,
    pub text: String,
    pub options: Vec<String>,
}

/// NPC shop action type / Tipo de acción de tienda NPC
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NpcShopAction {
    Open,
    Buy,
    Sell,
    List,
}

/// Single item entry in an NPC shop / Entrada de ítem en tienda NPC
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShopItemEntry {
    pub item_definition_id: ItemDefinitionId,
    pub price: u32,
    pub stock: Option<u32>,
}

/// NPC shop packet (0x61) / Paquete de tienda NPC
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcShop {
    pub npc_id: NpcId,
    pub action: NpcShopAction,
    pub item_definition_id: Option<ItemDefinitionId>,
    pub quantity: u32,
    pub items: Vec<ShopItemEntry>,
}

/// Guild action type / Tipo de acción de clan
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuildActionType {
    Create,
    Invite,
    AcceptInvite,
    DeclineInvite,
    Leave,
    Kick,
    Promote,
    Demote,
}

/// Guild action packet (0x70) / Paquete de acción de clan
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildAction {
    pub action: GuildActionType,
    pub guild_name: Option<String>,
    pub target_player: Option<String>,
    pub rank: Option<String>,
}

/// Guild state update packet (0x71) / Paquete de actualización de clan
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildUpdate {
    pub guild_id: Option<GuildId>,
    pub guild_name: Option<String>,
    pub message: String,
    pub online_members: Vec<String>,
}

// ============================================================================
// System Packets / Paquetes de Sistema
// ============================================================================

/// Structured disconnect reason / Razón estructurada de desconexión
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisconnectReason {
    ClientRequested,
    Timeout,
    InvalidPacket,
    SpeedHackDetected,
    RateLimitExceeded,
    ServerFull,
    ServerShutdown,
    Other(String),
}

impl std::fmt::Display for DisconnectReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DisconnectReason::ClientRequested => write!(f, "Client requested disconnect"),
            DisconnectReason::Timeout => write!(f, "Connection timed out"),
            DisconnectReason::InvalidPacket => write!(f, "Invalid packet received"),
            DisconnectReason::SpeedHackDetected => write!(f, "Invalid movement / speed hack detected"),
            DisconnectReason::RateLimitExceeded => write!(f, "Rate limit exceeded"),
            DisconnectReason::ServerFull => write!(f, "Server is full"),
            DisconnectReason::ServerShutdown => write!(f, "Server shutting down"),
            DisconnectReason::Other(msg) => write!(f, "{}", msg),
        }
    }
}

/// Keep-alive packet / Paquete de mantener vivo
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeepAlive {
    /// Timestamp / Marca de tiempo
    pub timestamp: i64,
}

/// Disconnect notification / Notificación de desconexión
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Disconnect {
    /// Reason code / Código de razón
    pub reason: String,
}

impl Disconnect {
    /// Construct a disconnect packet from a structured `DisconnectReason`
    pub fn from_reason(reason: &DisconnectReason) -> Self {
        Self {
            reason: reason.to_string(),
        }
    }
}

// ============================================================================
// Packet Payloads / Cargas Útiles de Paquete
// ============================================================================

/// All possible packet payloads / Todas las cargas útiles de paquete posibles
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub enum PacketPayload {
    // Authentication / Autenticación
    AuthRequest(AuthRequest),
    AuthResponse(AuthResponse),

    // Movement / Movimiento
    PlayerInput(PlayerInput),
    EntityUpdate(EntityUpdate),
    DeltaUpdate(DeltaUpdate),

    // Combat / Combate
    CombatAction(CombatAction),
    CombatResult(CombatResult),

    // Chat / Chat
    ChatMessage(ChatMessage),
    ChatBroadcast(ChatBroadcast),

    // Inventory / Inventario
    InventoryOperation(InventoryOperation),
    InventoryUpdate(InventoryUpdate),

    // Quests / Misiones
    QuestAction(QuestAction),
    QuestUpdate(QuestUpdate),

    // NPC Interaction / Interacción con NPC
    NpcDialogue(NpcDialogue),
    NpcShop(NpcShop),

    // Guild / Clan
    GuildAction(GuildAction),
    GuildUpdate(GuildUpdate),

    // System / Sistema
    KeepAlive(KeepAlive),
    Disconnect(Disconnect),
}

// ============================================================================
// Helper Functions / Funciones de Ayuda
// ============================================================================

impl PacketPayload {
    /// Get the opcode for this payload type / Obtener el opcode para este tipo de carga útil
    pub fn opcode(&self) -> u16 {
        match self {
            PacketPayload::AuthRequest(_) => opcode::AUTH_REQUEST,
            PacketPayload::AuthResponse(_) => opcode::AUTH_RESPONSE,
            PacketPayload::PlayerInput(_) => opcode::PLAYER_INPUT,
            PacketPayload::EntityUpdate(_) => opcode::ENTITY_UPDATE,
            PacketPayload::DeltaUpdate(_) => opcode::DELTA_UPDATE,
            PacketPayload::CombatAction(_) => opcode::COMBAT_ACTION,
            PacketPayload::CombatResult(_) => opcode::COMBAT_RESULT,
            PacketPayload::ChatMessage(_) => opcode::CHAT_MESSAGE,
            PacketPayload::ChatBroadcast(_) => opcode::CHAT_BROADCAST,
            PacketPayload::InventoryOperation(_) => opcode::INVENTORY_OPERATION,
            PacketPayload::InventoryUpdate(_) => opcode::INVENTORY_UPDATE,
            PacketPayload::QuestAction(_) => opcode::QUEST_ACTION,
            PacketPayload::QuestUpdate(_) => opcode::QUEST_UPDATE,
            PacketPayload::NpcDialogue(_) => opcode::NPC_DIALOGUE,
            PacketPayload::NpcShop(_) => opcode::NPC_SHOP,
            PacketPayload::GuildAction(_) => opcode::GUILD_ACTION,
            PacketPayload::GuildUpdate(_) => opcode::GUILD_UPDATE,
            PacketPayload::KeepAlive(_) => opcode::KEEP_ALIVE,
            PacketPayload::Disconnect(_) => opcode::DISCONNECT,
        }
    }
}

impl Packet {
    /// Convenience constructor deriving opcode automatically from payload
    pub fn from_payload(payload: PacketPayload) -> Self {
        let op = payload.opcode();
        Self::new(op, payload)
    }
}

// ============================================================================
// Tests / Pruebas
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let payload = PacketPayload::KeepAlive(KeepAlive { timestamp: 12345 });
        let packet = Packet::new(opcode::KEEP_ALIVE, payload);
        assert_eq!(packet.opcode, opcode::KEEP_ALIVE);
    }

    #[test]
    fn test_payload_opcode() {
        assert_eq!(PacketPayload::AuthRequest(AuthRequest {
            username: "test".to_string(),
            password: "password".to_string(),
            client_version: 1,
        }).opcode(), opcode::AUTH_REQUEST);

        assert_eq!(PacketPayload::ChatMessage(ChatMessage {
            channel: ChatChannel::Say,
            content: "Hello".to_string(),
            recipient: None,
        }).opcode(), opcode::CHAT_MESSAGE);
    }

    #[test]
    fn test_auth_response() {
        let response = AuthResponse {
            success: true,
            token: Some(SessionToken::new()),
            characters: vec![],
            error_message: None,
        };
        assert!(response.success);
        assert!(response.characters.is_empty());
    }
}