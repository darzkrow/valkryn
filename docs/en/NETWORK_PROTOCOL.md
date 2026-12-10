# Valkryn — Network Protocol & Synchronization

[Español (ES)](../es/PROTOCOLO_DE_RED.md) | [Back to README](../../README.md)

## Transports & Framing
- **TCP** (`VALKRYN_PORT`, default `8080`): Raw Tokio `TcpListener` / `TcpStream` using 4-byte big-endian length prefixes (`MAX_PACKET_SIZE = 1 MiB`) wrapping `bincode`-serialized `Packet` envelopes (`shared/src/serialization.rs`).
- **WebSocket** (`VALKRYN_WS_PORT`, default `8081`): `tokio-tungstenite` binary WebSocket frames carrying `bincode`-serialized `Packet`s for browser/web clients.

## Packet Envelope & Opcodes (`shared/src/network.rs`)

```rust
pub struct Packet {
    pub opcode: u16,
    pub sequence: u32, // Atomic monotonic sequence
    pub payload: PacketPayload,
}
```

| Opcode | Direction | Variant | Description |
|---|---|---|---|
| `0x01` | C → S | `AuthRequest` | Login credentials & client version |
| `0x02` | S → C | `AuthResponse` | Session token & character list |
| `0x10` | C → S | `PlayerInput` | Movement target & timestamp |
| `0x11` | S → C | `EntityUpdate` | Full entity position/rotation/animation |
| `0x12` | S → C | `DeltaUpdate` | Changed fields only (`20 Hz`) |
| `0x20` | C → S | `CombatAction` | Attack, skill, item, or spell action |
| `0x21` | S → C | `CombatResult` | Damage, crit flag, remaining HP, kill flag |
| `0x30` | C → S | `ChatMessage` | Outgoing chat message & channel |
| `0x31` | S → C | `ChatBroadcast` | Formatted broadcast with `HH:MM` timestamp |
| `0x40` | C → S | `InventoryOperation` | Move, split, use, drop, equip, unequip |
| `0x41` | S → C | `InventoryUpdate` | Slot state deltas |
| `0x50` | C → S | `QuestAction` | Accept, abandon, or complete quest |
| `0x51` | S → C | `QuestUpdate` | Active objective progress |
| `0x60` | Bidirectional | `NpcDialogue` | Branching NPC dialogue state & choices |
| `0x61` | Bidirectional | `NpcShop` | Merchant buy/sell/list operations |
| `0x70` | C → S | `GuildAction` | Create, invite, accept/decline, leave, rank ops |
| `0x71` | S → C | `GuildUpdate` | Guild roster & state notifications |
| `0xF0` | Bidirectional | `KeepAlive` | Heartbeat (default 30s interval) |
| `0xFF` | Bidirectional | `Disconnect` | Structured `DisconnectReason` notice |

## Synchronization & Anti-Cheat Movement Pipeline
1. **Client-Side Prediction (`client/src/network/prediction.rs`)**: `MovementPredictor` applies `PlayerInput` immediately while queuing unacknowledged inputs, then reconciles smoothly (`lerp` or snap beyond threshold) when authoritative updates arrive.
2. **Entity Interpolation**: `EntityInterpolator` buffers timestamped `Position3D` snapshots and interpolates remote entities smoothly even when latency exceeds `200ms`.
3. **20 Hz Delta Sync (`server/src/network/delta.rs`)**: `DeltaTracker` (`TICK_INTERVAL = 50ms`) emits `EntityDelta` containing only changed fields (`position`, `health`, `mana`).
4. **Authoritative Movement Validation (`server/src/network/validation.rs`)**: `MovementValidator` checks map bounds, monotonic timestamps, and speed limits scaled by `TerrainType::speed_multiplier()`. Repeated violations or instant teleportation trigger `DisconnectReason::SpeedHackDetected` and disconnect the client via `NetworkServer::disconnect`.
