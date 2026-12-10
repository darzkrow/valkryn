//! Core Types Module / Módulo de Tipos Principales
//! ===============================================
//! Fundamental game types used throughout the project.
//! Tipos de juego fundamentales usados en todo el proyecto.
//!
//! This module contains:
//! - Entity identifiers (EntityId, CharacterId, AccountId, etc.)
//! - Position types (Position2D, Position3D)
//! - Game enums (Race, Class, ItemQuality, etc.)
//! - Core game structures (Character, Item, Quest, etc.)

use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ============================================================================
// ID Types / Tipos de Identificador
// ============================================================================

/// Unique entity identifier - any object in the game world
/// Identificador único de entidad - cualquier objeto en el mundo del juego
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityId(pub Uuid);

impl EntityId {
    /// Create a new random entity ID / Crear un nuevo ID de entidad aleatorio
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for EntityId {
    fn default() -> Self {
        Self::new()
    }
}

/// Connected network client identifier / Identificador de cliente de red conectado
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClientId(pub Uuid);

impl ClientId {
    /// Create a new random client ID / Crear un nuevo ID de cliente aleatorio
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ClientId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for ClientId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Character identifier / Identificador de personaje
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CharacterId(pub Uuid);

impl CharacterId {
    /// Create a new character ID / Crear un nuevo ID de personaje
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for CharacterId {
    fn default() -> Self {
        Self::new()
    }
}

/// Account identifier / Identificador de cuenta
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AccountId(pub Uuid);

impl AccountId {
    /// Create a new account ID / Crear un nuevo ID de cuenta
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for AccountId {
    fn default() -> Self {
        Self::new()
    }
}

/// Zone identifier / Identificador de zona
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ZoneId(pub Uuid);

impl ZoneId {
    /// Create a new zone ID / Crear un nuevo ID de zona
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ZoneId {
    fn default() -> Self {
        Self::new()
    }
}

/// Item definition identifier / Identificador de definición de ítem
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemDefinitionId(pub Uuid);

impl ItemDefinitionId {
    /// Create a new item definition ID / Crear un nuevo ID de definición de ítem
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ItemDefinitionId {
    fn default() -> Self {
        Self::new()
    }
}

/// Item instance identifier / Identificador de instancia de ítem
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemInstanceId(pub Uuid);

impl ItemInstanceId {
    /// Create a new item instance ID / Crear un nuevo ID de instancia de ítem
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ItemInstanceId {
    fn default() -> Self {
        Self::new()
    }
}

/// Quest identifier / Identificador de misión
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct QuestId(pub Uuid);

impl QuestId {
    /// Create a new quest ID / Crear un nuevo ID de misión
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for QuestId {
    fn default() -> Self {
        Self::new()
    }
}

/// NPC identifier / Identificador de NPC
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NpcId(pub Uuid);

impl NpcId {
    /// Create a new NPC ID / Crear un nuevo ID de NPC
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for NpcId {
    fn default() -> Self {
        Self::new()
    }
}

/// Guild identifier / Identificador de clan
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GuildId(pub Uuid);

impl GuildId {
    /// Create a new guild ID / Crear un nuevo ID de clan
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for GuildId {
    fn default() -> Self {
        Self::new()
    }
}

/// Session token for authentication / Token de sesión para autenticación
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionToken(pub String);

impl SessionToken {
    /// Generate a new session token / Generar un nuevo token de sesión
    pub fn new() -> Self {
        // Generate random token / Generar token aleatorio
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let token: String = (0..64)
            .map(|_| {
                let idx = rng.gen_range(0..62);
                "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
                    .chars()
                    .nth(idx)
                    .unwrap()
            })
            .collect();
        Self(token)
    }
}

impl Default for SessionToken {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Position Types / Tipos de Posición
// ============================================================================

/// 2D position in the game world / Posición 2D en el mundo del juego
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Position2D {
    /// X coordinate on the grid / Coordenada X en la cuadrícula
    pub x: i32,
    /// Y coordinate on the grid / Coordenada Y en la cuadrícula
    pub y: i32,
}

impl Position2D {
    /// Create a new 2D position / Crear una nueva posición 2D
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Calculate distance to another position / Calcular distancia a otra posición
    pub fn distance_to(&self, other: &Position2D) -> f32 {
        let dx = (self.x - other.x) as f32;
        let dy = (self.y - other.y) as f32;
        (dx * dx + dy * dy).sqrt()
    }

    /// Check if position is within range / Verificar si la posición está dentro del rango
    pub fn in_range(&self, other: &Position2D, range: i32) -> bool {
        self.distance_to(other) <= range as f32
    }

    /// Get zero position / Obtener posición cero
    pub fn zero() -> Self {
        Self { x: 0, y: 0 }
    }
}

/// 3D position in the game world / Posición 3D en el mundo del juego
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Position3D {
    /// X coordinate on the grid / Coordenada X en la cuadrícula
    pub x: i32,
    /// Y coordinate on the grid / Coordenada Y en la cuadrícula
    pub y: i32,
    /// Z height (elevation) / Altura Z (elevación)
    pub z: f32,
}

impl Position3D {
    /// Create a new 3D position / Crear una nueva posición 3D
    pub fn new(x: i32, y: i32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Convert to 2D position / Convertir a posición 2D
    pub fn to_2d(&self) -> Position2D {
        Position2D::new(self.x, self.y)
    }

    /// Calculate distance to another position / Calcular distancia a otra posición
    pub fn distance_to(&self, other: &Position3D) -> f32 {
        let dx = (self.x - other.x) as f32;
        let dy = (self.y - other.y) as f32;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    /// Get zero position / Obtener posición cero
    pub fn zero() -> Self {
        Self { x: 0, y: 0, z: 0.0 }
    }
}

/// Screen position for rendering / Posición de pantalla para renderizado
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct ScreenPosition {
    /// X coordinate on screen / Coordenada X en pantalla
    pub x: i32,
    /// Y coordinate on screen / Coordenada Y en pantalla
    pub y: i32,
}

impl ScreenPosition {
    /// Create a new screen position / Crear una nueva posición de pantalla
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

// ============================================================================
// Character Enums / Enums de Personaje
// ============================================================================

/// Available races for character creation
/// Razas disponibles para creación de personaje
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Race {
    Human = 0,
    Elf = 1,
    Dwarf = 2,
    Orc = 3,
}

impl Race {
    /// Get all races / Obtener todas las razas
    pub fn all() -> &'static [Race] {
        &[Race::Human, Race::Elf, Race::Dwarf, Race::Orc]
    }

    /// Get race name / Obtener nombre de raza
    pub fn name(&self) -> &'static str {
        match self {
            Race::Human => "Human",
            Race::Elf => "Elf",
            Race::Dwarf => "Dwarf",
            Race::Orc => "Orc",
        }
    }

    /// Parse race from database/string name (case-insensitive)
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "human" => Some(Race::Human),
            "elf" => Some(Race::Elf),
            "dwarf" => Some(Race::Dwarf),
            "orc" => Some(Race::Orc),
            _ => None,
        }
    }
}

/// Available classes for character creation
/// Clases disponibles para creación de personaje
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Class {
    Warrior = 0,
    Mage = 1,
    Rogue = 2,
    Cleric = 3,
}

impl Class {
    /// Get all classes / Obtener todas las clases
    pub fn all() -> &'static [Class] {
        &[Class::Warrior, Class::Mage, Class::Rogue, Class::Cleric]
    }

    /// Get class name / Obtener nombre de clase
    pub fn name(&self) -> &'static str {
        match self {
            Class::Warrior => "Warrior",
            Class::Mage => "Mage",
            Class::Rogue => "Rogue",
            Class::Cleric => "Cleric",
        }
    }

    /// Parse class from database/string name (case-insensitive)
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "warrior" => Some(Class::Warrior),
            "mage" => Some(Class::Mage),
            "rogue" => Some(Class::Rogue),
            "cleric" => Some(Class::Cleric),
            _ => None,
        }
    }
}

// ============================================================================
// Item Enums / Enums de Ítem
// ============================================================================

/// Item quality tiers / Niveles de calidad de ítem
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ItemQuality {
    Common = 0,    // White / Blanco
    Uncommon = 1,  // Green / Verde
    Rare = 2,      // Blue / Azul
    Epic = 3,      // Purple / Púrpura
    Legendary = 4, // Orange / Naranja
}

impl ItemQuality {
    /// Get color hex value for UI / Obtener valor de color hex para UI
    pub fn color(&self) -> u32 {
        match self {
            ItemQuality::Common => 0xFFFFFFFF,     // White
            ItemQuality::Uncommon => 0xFF00FF00,   // Green
            ItemQuality::Rare => 0xFF0000FF,       // Blue
            ItemQuality::Epic => 0xFF800080,       // Purple
            ItemQuality::Legendary => 0xFFFF8000,  // Orange
        }
    }

    /// Get quality name / Obtener nombre de calidad
    pub fn name(&self) -> &'static str {
        match self {
            ItemQuality::Common => "Common",
            ItemQuality::Uncommon => "Uncommon",
            ItemQuality::Rare => "Rare",
            ItemQuality::Epic => "Epic",
            ItemQuality::Legendary => "Legendary",
        }
    }
}

/// Equipment slot types / Tipos de ranura de equipamiento
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum EquipmentSlot {
    Head = 0,
    Chest = 1,
    Legs = 2,
    Feet = 3,
    Hands = 4,
    MainHand = 5,
    OffHand = 6,
    RingLeft = 7,
    RingRight = 8,
    Amulet = 9,
}

impl EquipmentSlot {
    /// Database/canonical slot identifier / Identificador canónico de ranura
    pub fn as_str(&self) -> &'static str {
        match self {
            EquipmentSlot::Head => "head",
            EquipmentSlot::Chest => "chest",
            EquipmentSlot::Legs => "legs",
            EquipmentSlot::Feet => "feet",
            EquipmentSlot::Hands => "hands",
            EquipmentSlot::MainHand => "main_hand",
            EquipmentSlot::OffHand => "off_hand",
            EquipmentSlot::RingLeft => "ring_left",
            EquipmentSlot::RingRight => "ring_right",
            EquipmentSlot::Amulet => "amulet",
        }
    }

    /// Parse canonical slot identifier / Parsear identificador canónico de ranura
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "head" => Some(EquipmentSlot::Head),
            "chest" => Some(EquipmentSlot::Chest),
            "legs" => Some(EquipmentSlot::Legs),
            "feet" => Some(EquipmentSlot::Feet),
            "hands" => Some(EquipmentSlot::Hands),
            "main_hand" => Some(EquipmentSlot::MainHand),
            "off_hand" => Some(EquipmentSlot::OffHand),
            "ring_left" => Some(EquipmentSlot::RingLeft),
            "ring_right" => Some(EquipmentSlot::RingRight),
            "amulet" => Some(EquipmentSlot::Amulet),
            _ => None,
        }
    }
}

/// Item type categories / Categorías de tipo de ítem
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemType {
    Weapon(WeaponType),
    Armor(ArmorType),
    Consumable(ConsumableType),
    QuestItem,
    Material,
}

/// Weapon types / Tipos de arma
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeaponType {
    Sword,
    Axe,
    Mace,
    Dagger,
    Bow,
    Staff,
    Wand,
}

/// Armor types / Tipos de armadura
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArmorType {
    Helmet,
    Chestplate,
    Leggings,
    Boots,
    Gloves,
    Shield,
}

/// Consumable types / Tipos de consumible
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsumableType {
    HealthPotion,
    ManaPotion,
    Food,
    Scroll,
}

// ============================================================================
// Terrain and World Types / Tipos de Terreno y Mundo
// ============================================================================

/// Terrain types that affect movement / Tipos de terreno que afectan el movimiento
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum TerrainType {
    Grass = 0,   // 100% speed / 100% velocidad
    Water = 1,   // 50% speed / 50% velocidad
    Mountain = 2, // 25% speed / 25% velocidad
    Forest = 3,  // 75% speed / 75% velocidad
    Desert = 4,  // 100% speed / 100% velocidad
    Snow = 5,    // 75% speed / 75% velocidad
}

impl TerrainType {
    /// Get movement speed multiplier / Obtener multiplicador de velocidad de movimiento
    pub fn speed_multiplier(&self) -> f32 {
        match self {
            TerrainType::Grass => 1.0,
            TerrainType::Water => 0.5,
            TerrainType::Mountain => 0.25,
            TerrainType::Forest => 0.75,
            TerrainType::Desert => 1.0,
            TerrainType::Snow => 0.75,
        }
    }
}

/// Zone type definitions / Definiciones de tipo de zona
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoneType {
    Safe,       // No PvP allowed / No PvP permitido
    PvP,        // Player vs Player enabled / PvP habilitado
    PvE,        // Player vs Environment / Entorno de jugador
    Instance,   // Private instance / Instancia privada
}

// ============================================================================
// NPC and AI Types / Tipos de NPC e IA
// ============================================================================

/// NPC types / Tipos de NPC
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum NpcType {
    Merchant = 0,    // Sells items / Vende ítems
    Trainer = 1,     // Teaches skills / Enseña habilidades
    QuestGiver = 2,  // Offers quests / Ofrece misiones
    Guard = 3,       // Aggro on criminals / Agresa a criminales
    Monster = 4,     // Hostile creature / Criatura hostil
    Boss = 5,        // Boss monster / Monstruo jefe
}

/// AI behavior states / Estados de comportamiento de IA
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum AIState {
    Idle = 0,
    Patrolling = 1,
    Chasing = 2,
    Attacking = 3,
    Returning = 4,
    Dead = 5,
}

// ============================================================================
// Chat and Social Types / Tipos de Chat y Social
// ============================================================================

/// Chat channel types / Tipos de canal de chat
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[repr(u8)]
pub enum ChatChannel {
    Say = 0,      // Local area (30 tile radius) / Área local (30 baldosas)
    Shout = 1,    // Zone-wide / Toda la zona
    Whisper = 2,  // Private message / Mensaje privado
    Party = 3,    // Party members only / Solo miembros del grupo
    Guild = 4,    // Guild members only / Solo miembros del clan
}

// ============================================================================
// Game State Types / Tipos de Estado del Juego
// ============================================================================

/// Character status / Estado del personaje
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CharacterState {
    Alive,
    Dead,
    Respawning,
    Offline,
}

// ============================================================================
// Attribute and Stats Types / Tipos de Atributos y Estadísticas
// ============================================================================

/// Character attributes / Atributos del personaje
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attributes {
    /// Physical damage, carrying capacity / Daño físico, capacidad de carga
    pub strength: u8,
    /// Attack speed, evasion / Velocidad de ataque, evasión
    pub dexterity: u8,
    /// Magic power, mana pool / Poder mágico, mana
    pub intelligence: u8,
    /// Health, resistance / Salud, resistencia
    pub constitution: u8,
    /// Mana regeneration, debuff resistance / Regeneración de mana, resistencia a debuffs
    pub wisdom: u8,
    /// Trade prices, NPC interactions / Precios de comercio, interacciones con NPC
    pub charisma: u8,
}

impl Default for Attributes {
    fn default() -> Self {
        Self {
            strength: 10,
            dexterity: 10,
            intelligence: 10,
            constitution: 10,
            wisdom: 10,
            charisma: 10,
        }
    }
}

/// Derived statistics calculated from attributes
/// Estadísticas derivadas calculadas de atributos
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DerivedStats {
    /// Maximum health points (Constitution × 10) / Puntos de salud máximos
    pub max_health: u32,
    /// Maximum mana points (Intelligence × 10) / Puntos de mana máximos
    pub max_mana: u32,
    /// Maximum stamina points (Dexterity × 10) / Puntos de stamina máximos
    pub max_stamina: u32,
    /// Base attack power / Poder de ataque base
    pub attack_power: u32,
    /// Base defense / Defensa base
    pub defense: u32,
    /// Critical hit chance (0.0 - 1.0) / Probabilidad de golpe crítico
    pub crit_chance: f32,
}

impl DerivedStats {
    /// Calculate derived stats from attributes
    /// Calcular estadísticas derivadas de atributos
    pub fn calculate(attributes: &Attributes) -> Self {
        Self {
            max_health: (attributes.constitution as u32) * 10,
            max_mana: (attributes.intelligence as u32) * 10,
            max_stamina: (attributes.dexterity as u32) * 10,
            attack_power: 10 + (attributes.strength as u32),
            defense: 5 + (attributes.constitution as u32) / 2,
            crit_chance: 0.05 + (attributes.dexterity as f32) * 0.001,
        }
    }
}

// ============================================================================
// Tests / Pruebas
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_id() {
        let id = EntityId::new();
        let id2 = EntityId::new();
        assert_ne!(id, id2); // Different IDs should be different
    }

    #[test]
    fn test_position_2d_distance() {
        let pos1 = Position2D::new(0, 0);
        let pos2 = Position2D::new(3, 4);
        assert!((pos1.distance_to(&pos2) - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_position_2d_in_range() {
        let pos1 = Position2D::new(0, 0);
        let pos2 = Position2D::new(3, 4);
        assert!(pos1.in_range(&pos2, 5));
        assert!(!pos1.in_range(&pos2, 4));
    }

    #[test]
    fn test_terrain_speed() {
        assert_eq!(TerrainType::Grass.speed_multiplier(), 1.0);
        assert_eq!(TerrainType::Water.speed_multiplier(), 0.5);
        assert_eq!(TerrainType::Mountain.speed_multiplier(), 0.25);
    }

    #[test]
    fn test_derived_stats() {
        let attrs = Attributes {
            strength: 20,
            dexterity: 15,
            intelligence: 25,
            constitution: 30,
            wisdom: 20,
            charisma: 10,
        };
        let derived = DerivedStats::calculate(&attrs);
        assert_eq!(derived.max_health, 300); // 30 * 10
        assert_eq!(derived.max_mana, 250);   // 25 * 10
        assert_eq!(derived.max_stamina, 150); // 15 * 10
    }

    #[test]
    fn test_item_quality_colors() {
        assert_eq!(ItemQuality::Common.color(), 0xFFFFFFFF);
        assert_eq!(ItemQuality::Legendary.color(), 0xFFFF8000);
    }
}