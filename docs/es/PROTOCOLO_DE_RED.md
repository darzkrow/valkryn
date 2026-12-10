# Valkryn — Protocolo de Red y Sincronización

[English (EN)](../en/NETWORK_PROTOCOL.md) | [Volver al README](../../README.md)

## Transportes y Entramado (Framing)
- **TCP** (`VALKRYN_PORT`, por defecto `8080`): `TcpListener` / `TcpStream` de Tokio con prefijo de longitud big-endian de 4 bytes (`MAX_PACKET_SIZE = 1 MiB`) envolviendo sobres `Packet` serializados con `bincode` (`shared/src/serialization.rs`).
- **WebSocket** (`VALKRYN_WS_PORT`, por defecto `8081`): Tramas binarias WebSocket con `tokio-tungstenite` transportando paquetes `Packet` en formato `bincode` para clientes web.

## Sobre de Paquete y Opcodes (`shared/src/network.rs`)

```rust
pub struct Packet {
    pub opcode: u16,
    pub sequence: u32, // Secuencia atómica monotónica
    pub payload: PacketPayload,
}
```

| Opcode | Dirección | Variante | Descripción |
|---|---|---|---|
| `0x01` | C → S | `AuthRequest` | Credenciales de acceso y versión del cliente |
| `0x02` | S → C | `AuthResponse` | Token de sesión y lista de personajes |
| `0x10` | C → S | `PlayerInput` | Posición objetivo y marca de tiempo |
| `0x11` | S → C | `EntityUpdate` | Posición, rotación y animación completa |
| `0x12` | S → C | `DeltaUpdate` | Solo campos modificados (`20 Hz`) |
| `0x20` | C → S | `CombatAction` | Ataque, habilidad, ítem o hechizo |
| `0x21` | S → C | `CombatResult` | Daño, crítico, salud restante y baja |
| `0x30` | C → S | `ChatMessage` | Mensaje de chat saliente y canal |
| `0x31` | S → C | `ChatBroadcast` | Difusión formateada con hora `HH:MM` |
| `0x40` | C → S | `InventoryOperation` | Mover, dividir, usar, soltar, equipar, desequipar |
| `0x41` | S → C | `InventoryUpdate` | Actualizaciones de ranuras |
| `0x50` | C → S | `QuestAction` | Aceptar, abandonar o completar misión |
| `0x51` | S → C | `QuestUpdate` | Progreso de objetivos activos |
| `0x60` | Bidireccional | `NpcDialogue` | Estado y opciones de diálogo con NPC |
| `0x61` | Bidireccional | `NpcShop` | Operaciones de compra/venta en tienda |
| `0x70` | C → S | `GuildAction` | Crear clan, invitar, aceptar/rechazar, salir, rangos |
| `0x71` | S → C | `GuildUpdate` | Lista de miembros y notificaciones del clan |
| `0xF0` | Bidireccional | `KeepAlive` | Latido de conexión (intervalo por defecto 30s) |
| `0xFF` | Bidireccional | `Disconnect` | Notificación con `DisconnectReason` estructurado |

## Pipeline de Sincronización y Anti-Speed-Hack
1. **Predicción en Cliente (`client/src/network/prediction.rs`)**: `MovementPredictor` aplica `PlayerInput` de inmediato encolando entradas no confirmadas y reconcilia suavemente (`lerp` o ajuste directo si supera el umbral) con las correcciones del servidor.
2. **Interpolación de Entidades**: `EntityInterpolator` almacena instantáneas con marca temporal e interpola entidades remotas suavemente incluso con latencia superior a `200ms`.
3. **Actualizaciones Delta a 20 Hz (`server/src/network/delta.rs`)**: `DeltaTracker` (`TICK_INTERVAL = 50ms`) emite `EntityDelta` únicamente con los campos modificados (`position`, `health`, `mana`).
4. **Validación Autoritativa (`server/src/network/validation.rs`)**: `MovementValidator` verifica límites del mapa, marcas temporales monotónicas y velocidad ajustada por `TerrainType::speed_multiplier()`. Violaciones repetidas o teletransportación inmediata generan `DisconnectReason::SpeedHackDetected` y desconectan al cliente.
