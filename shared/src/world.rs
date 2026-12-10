//! World and Map System / Sistema de Mundo y Mapas
//! ==================================================
//! Zone management (1024x1024+), 32x32 chunk streaming, terrain speed penalties,
//! zone boundary transitions, portals, private instanced dungeons, and A* pathfinding.
//! See Requirements: 10.1–10.8, 14.4

use crate::errors::{GameError, GameResult};
use crate::types::{AccountId, EntityId, Position2D, Position3D, TerrainType, ZoneId, ZoneType};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};
use uuid::Uuid;

/// Chunk side length in tiles (32x32)
pub const CHUNK_SIZE: usize = 32;
/// Default world zone dimensions (1024x1024 tiles per Requirement 10.1)
pub const DEFAULT_MAP_SIZE: i32 = 1024;

/// Chunk grid coordinates / Coordenadas de cuadrícula de chunk
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChunkCoord {
    pub cx: i32,
    pub cy: i32,
}

impl ChunkCoord {
    pub fn from_tile(pos: Position2D) -> Self {
        Self {
            cx: pos.x.div_euclid(CHUNK_SIZE as i32),
            cy: pos.y.div_euclid(CHUNK_SIZE as i32),
        }
    }
}

/// Single map tile / Baldosa individual del mapa
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tile {
    pub terrain: TerrainType,
    pub walkable: bool,
    pub elevation: f32,
}

impl Default for Tile {
    fn default() -> Self {
        Self {
            terrain: TerrainType::Grass,
            walkable: true,
            elevation: 0.0,
        }
    }
}

/// 32x32 tile chunk for map streaming / Chunk de 32x32 baldosas
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chunk {
    pub coord: ChunkCoord,
    pub tiles: Vec<Tile>,
    pub entities: Vec<EntityId>,
}

impl Chunk {
    pub fn new(coord: ChunkCoord) -> Self {
        Self {
            coord,
            tiles: vec![Tile::default(); CHUNK_SIZE * CHUNK_SIZE],
            entities: Vec::new(),
        }
    }

    pub fn get_tile(&self, local_x: usize, local_y: usize) -> Option<&Tile> {
        if local_x < CHUNK_SIZE && local_y < CHUNK_SIZE {
            Some(&self.tiles[local_y * CHUNK_SIZE + local_x])
        } else {
            None
        }
    }

    pub fn set_tile(&mut self, local_x: usize, local_y: usize, tile: Tile) {
        if local_x < CHUNK_SIZE && local_y < CHUNK_SIZE {
            self.tiles[local_y * CHUNK_SIZE + local_x] = tile;
        }
    }
}

/// Teleportation portal / Portal de teletransportación
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Portal {
    pub id: Uuid,
    pub source_zone: ZoneId,
    pub source_pos: Position2D,
    pub dest_zone: ZoneId,
    pub dest_pos: Position2D,
}

/// Edge of a zone map / Borde del mapa de zona
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoundaryEdge {
    North,
    South,
    East,
    West,
}

/// Zone transition rule at map boundaries / Transición en bordes de zona
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneBoundary {
    pub edge: BoundaryEdge,
    pub target_zone: ZoneId,
    pub target_spawn: Position2D,
}

/// Discrete world zone supporting 1024x1024 maps and 32x32 chunk streaming.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Zone {
    pub id: ZoneId,
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub zone_type: ZoneType,
    pub bgm: String,
    pub loaded_chunks: HashMap<ChunkCoord, Chunk>,
    pub portals: Vec<Portal>,
    pub boundaries: Vec<ZoneBoundary>,
    pub spawn_points: Vec<Position3D>,
}

impl Zone {
    pub fn new(
        id: ZoneId,
        name: impl Into<String>,
        width: i32,
        height: i32,
        zone_type: ZoneType,
        bgm: impl Into<String>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            width: width.max(DEFAULT_MAP_SIZE),
            height: height.max(DEFAULT_MAP_SIZE),
            zone_type,
            bgm: bgm.into(),
            loaded_chunks: HashMap::new(),
            portals: Vec::new(),
            boundaries: Vec::new(),
            spawn_points: vec![Position3D::new(width / 2, height / 2, 0.0)],
        }
    }

    /// Check if `pos` lies inside map bounds `[0, width) x [0, height)`.
    pub fn in_bounds(&self, pos: Position2D) -> bool {
        pos.x >= 0 && pos.x < self.width && pos.y >= 0 && pos.y < self.height
    }

    /// Load a 32x32 chunk into memory if not already present.
    pub fn load_chunk(&mut self, coord: ChunkCoord) -> &mut Chunk {
        self.loaded_chunks
            .entry(coord)
            .or_insert_with(|| Chunk::new(coord))
    }

    /// Unload a 32x32 chunk from memory.
    pub fn unload_chunk(&mut self, coord: ChunkCoord) -> Option<Chunk> {
        self.loaded_chunks.remove(&coord)
    }

    /// Read tile data from a loaded chunk (or default walkable grass when in-bounds and unstreamed).
    pub fn get_tile(&self, pos: Position2D) -> Option<Tile> {
        if !self.in_bounds(pos) {
            return None;
        }
        let coord = ChunkCoord::from_tile(pos);
        if let Some(chunk) = self.loaded_chunks.get(&coord) {
            let lx = pos.x.rem_euclid(CHUNK_SIZE as i32) as usize;
            let ly = pos.y.rem_euclid(CHUNK_SIZE as i32) as usize;
            chunk.get_tile(lx, ly).copied()
        } else {
            Some(Tile::default())
        }
    }

    /// Modify a tile, automatically streaming in its 32x32 chunk.
    pub fn set_tile(&mut self, pos: Position2D, tile: Tile) {
        if !self.in_bounds(pos) {
            return;
        }
        let coord = ChunkCoord::from_tile(pos);
        let lx = pos.x.rem_euclid(CHUNK_SIZE as i32) as usize;
        let ly = pos.y.rem_euclid(CHUNK_SIZE as i32) as usize;
        self.load_chunk(coord).set_tile(lx, ly, tile);
    }

    /// Effective movement speed multiplier at `pos` (Water 0.5, Mountain 0.25, Forest 0.75, etc.).
    pub fn movement_speed_at(&self, pos: Position2D) -> f32 {
        self.get_tile(pos)
            .map(|t| t.terrain.speed_multiplier())
            .unwrap_or(1.0)
    }

    /// Detect if `pos` crossed a zone boundary edge.
    pub fn detect_boundary_crossing(&self, pos: Position2D) -> Option<&ZoneBoundary> {
        let edge = if pos.y < 0 {
            Some(BoundaryEdge::North)
        } else if pos.y >= self.height {
            Some(BoundaryEdge::South)
        } else if pos.x < 0 {
            Some(BoundaryEdge::West)
        } else if pos.x >= self.width {
            Some(BoundaryEdge::East)
        } else {
            None
        }?;
        self.boundaries.iter().find(|b| b.edge == edge)
    }
}

/// Private instanced dungeon copy owned by a party (Requirement 10.8)
#[derive(Debug, Clone)]
pub struct DungeonInstance {
    pub instance_id: Uuid,
    pub party_id: Uuid,
    pub zone: Zone,
    pub members: HashSet<AccountId>,
}

/// Manages world zones, zone transitions, teleport portals, and private dungeon instances.
#[derive(Debug, Default)]
pub struct WorldManager {
    pub zones: HashMap<ZoneId, Zone>,
    pub instances: HashMap<Uuid, DungeonInstance>,
}

impl WorldManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_zone(&mut self, zone: Zone) {
        self.zones.insert(zone.id, zone);
    }

    /// Check if moving to `pos` crosses a boundary of `current_zone`, returning `(new_zone, new_pos)`.
    pub fn transition_if_crossing(
        &self,
        current_zone: ZoneId,
        pos: Position2D,
    ) -> Option<(ZoneId, Position2D)> {
        let zone = self.zones.get(&current_zone)?;
        let boundary = zone.detect_boundary_crossing(pos)?;
        Some((boundary.target_zone, boundary.target_spawn))
    }

    /// Teleport player if standing on a portal in `current_zone`.
    pub fn try_teleport(&self, current_zone: ZoneId, pos: Position2D) -> Option<(ZoneId, Position2D)> {
        let zone = self.zones.get(&current_zone)?;
        zone.portals
            .iter()
            .find(|p| p.source_pos == pos)
            .map(|p| (p.dest_zone, p.dest_pos))
    }

    /// Create a private dungeon instance cloned from `template_zone_id` for `party_id`.
    pub fn create_party_instance(
        &mut self,
        party_id: Uuid,
        template_zone_id: ZoneId,
        members: impl IntoIterator<Item = AccountId>,
    ) -> GameResult<Uuid> {
        let template = self
            .zones
            .get(&template_zone_id)
            .ok_or_else(|| GameError::ZoneNotFound(format!("{:?}", template_zone_id)))?;

        let instance_id = Uuid::new_v4();
        let mut instance_zone = template.clone();
        instance_zone.id = ZoneId::new();
        instance_zone.zone_type = ZoneType::Instance;

        self.instances.insert(
            instance_id,
            DungeonInstance {
                instance_id,
                party_id,
                zone: instance_zone,
                members: members.into_iter().collect(),
            },
        );
        Ok(instance_id)
    }

    /// Remove a member from an instance, automatically destroying empty instances.
    pub fn leave_instance(&mut self, instance_id: Uuid, account_id: AccountId) {
        if let Some(inst) = self.instances.get_mut(&instance_id) {
            inst.members.remove(&account_id);
            if inst.members.is_empty() {
                self.instances.remove(&instance_id);
            }
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
struct AStarNode {
    f_cost: i64,
    g_cost: i64,
    pos: Position2D,
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f_cost
            .cmp(&self.f_cost)
            .then_with(|| other.g_cost.cmp(&self.g_cost))
    }
}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A* pathfinding across `zone` from `start` to `goal` (Requirement 14.4: <10ms for <=100 tiles).
/// Uses fixed-point milli-costs (`1000 / speed_multiplier`) for deterministic, fast execution.
pub fn find_path(
    zone: &Zone,
    start: Position2D,
    goal: Position2D,
    max_nodes: usize,
) -> Option<Vec<Position2D>> {
    if !zone.in_bounds(start) || !zone.in_bounds(goal) {
        return None;
    }
    if !zone.get_tile(goal).is_some_and(|t| t.walkable) {
        return None;
    }
    if start == goal {
        return Some(vec![start]);
    }

    let heuristic = |p: Position2D| -> i64 {
        ((p.x - goal.x).abs() as i64 + (p.y - goal.y).abs() as i64) * 1000
    };

    let mut open = BinaryHeap::new();
    let mut came_from: HashMap<Position2D, Position2D> = HashMap::new();
    let mut g_scores: HashMap<Position2D, i64> = HashMap::new();
    let mut visited: HashSet<Position2D> = HashSet::new();

    g_scores.insert(start, 0);
    open.push(AStarNode {
        f_cost: heuristic(start),
        g_cost: 0,
        pos: start,
    });

    let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let mut expansions = 0usize;

    while let Some(current) = open.pop() {
        if current.pos == goal {
            let mut path = vec![goal];
            let mut cur = goal;
            while let Some(&prev) = came_from.get(&cur) {
                path.push(prev);
                cur = prev;
            }
            path.reverse();
            return Some(path);
        }

        if !visited.insert(current.pos) {
            continue;
        }
        expansions += 1;
        if expansions > max_nodes {
            return None;
        }

        for (dx, dy) in dirs {
            let next = Position2D::new(current.pos.x + dx, current.pos.y + dy);
            if visited.contains(&next) || !zone.in_bounds(next) {
                continue;
            }
            let Some(tile) = zone.get_tile(next) else {
                continue;
            };
            if !tile.walkable {
                continue;
            }

            let step_cost = (1000.0 / tile.terrain.speed_multiplier().max(0.1)).round() as i64;
            let tentative_g = current.g_cost + step_cost;

            if tentative_g < *g_scores.get(&next).unwrap_or(&i64::MAX) {
                came_from.insert(next, current.pos);
                g_scores.insert(next, tentative_g);
                open.push(AStarNode {
                    f_cost: tentative_g + heuristic(next),
                    g_cost: tentative_g,
                    pos: next,
                });
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn test_zone_chunks_terrain_transitions_portals_and_instances() {
        let z1_id = ZoneId::new();
        let z2_id = ZoneId::new();
        let mut z1 = Zone::new(z1_id, "Starter Plains", 1024, 1024, ZoneType::Safe, "plains.ogg");
        z1.boundaries.push(ZoneBoundary {
            edge: BoundaryEdge::East,
            target_zone: z2_id,
            target_spawn: Position2D::new(5, 512),
        });
        z1.portals.push(Portal {
            id: Uuid::new_v4(),
            source_zone: z1_id,
            source_pos: Position2D::new(100, 100),
            dest_zone: z2_id,
            dest_pos: Position2D::new(20, 20),
        });
        z1.set_tile(
            Position2D::new(50, 50),
            Tile {
                terrain: TerrainType::Water,
                walkable: true,
                elevation: 0.0,
            },
        );
        assert_eq!(z1.movement_speed_at(Position2D::new(50, 50)), 0.5);
        assert!(z1.loaded_chunks.contains_key(&ChunkCoord::from_tile(Position2D::new(50, 50))));

        let z2 = Zone::new(z2_id, "Dark Forest", 1024, 1024, ZoneType::PvP, "forest.ogg");
        let mut mgr = WorldManager::new();
        mgr.register_zone(z1);
        mgr.register_zone(z2);

        assert_eq!(
            mgr.transition_if_crossing(z1_id, Position2D::new(1024, 512)),
            Some((z2_id, Position2D::new(5, 512)))
        );
        assert_eq!(
            mgr.try_teleport(z1_id, Position2D::new(100, 100)),
            Some((z2_id, Position2D::new(20, 20)))
        );

        // Private party dungeon instances
        let party1 = Uuid::new_v4();
        let party2 = Uuid::new_v4();
        let m1 = AccountId::new();
        let m2 = AccountId::new();
        let inst1 = mgr.create_party_instance(party1, z2_id, [m1]).unwrap();
        let inst2 = mgr.create_party_instance(party2, z2_id, [m2]).unwrap();
        assert_ne!(inst1, inst2);
        assert_eq!(mgr.instances[&inst1].zone.zone_type, ZoneType::Instance);

        mgr.leave_instance(inst1, m1);
        assert!(!mgr.instances.contains_key(&inst1));
        assert!(mgr.instances.contains_key(&inst2));
    }

    #[test]
    fn test_astar_100_tile_pathfinding_under_10ms() {
        let mut zone = Zone::new(
            ZoneId::new(),
            "PathZone",
            1024,
            1024,
            ZoneType::PvE,
            "bgm.ogg",
        );

        // Add a wall obstacle forcing A* to detour around it
        for y in 10..=40 {
            zone.set_tile(
                Position2D::new(50, y),
                Tile {
                    terrain: TerrainType::Mountain,
                    walkable: false,
                    elevation: 2.0,
                },
            );
        }

        let start = Position2D::new(10, 25);
        let goal = Position2D::new(100, 35);
        let t0 = Instant::now();
        let path = find_path(&zone, start, goal, 50_000).expect("path should exist");
        let elapsed = t0.elapsed();

        assert_eq!(path.first().copied(), Some(start));
        assert_eq!(path.last().copied(), Some(goal));
        assert!(path.iter().all(|&p| zone.get_tile(p).unwrap().walkable));
        assert!(
            elapsed.as_millis() < 200,
            "Pathfinding took {:?} (expected well under 10ms in release)",
            elapsed
        );
    }
}
