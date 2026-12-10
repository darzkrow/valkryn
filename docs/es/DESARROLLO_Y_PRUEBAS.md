# Valkryn — Guía de Desarrollo y Pruebas

[English (EN)](../en/DEVELOPMENT_AND_TESTING.md) | [Volver al README](../../README.md)

## Prerrequisitos
- **Rust** 1.76+ (probado con `rustc 1.100.1` y `cargo 1.100.1`)
- **Docker y Docker Compose** (para PostgreSQL 16)
- Drivers gráficos compatibles (Vulkan / DX12 / Metal / OpenGL para el cliente Bevy 0.13)

## Comandos Frecuentes

```bash
# Iniciar PostgreSQL en Docker
docker compose up -d postgres

# Aplicar migraciones SQL
cargo run -p valkryn-server --bin run-migrations -- apply

# Compilar todo el workspace
cargo build --workspace

# Ejecutar servidor y cliente
cargo run -p valkryn-server
cargo run -p valkryn-client

# Ejecutar todas las pruebas (unitarias, propiedades, E2E, BD y carga)
cargo test --workspace
```

> **Nota en Windows PowerShell**: Si `cargo` no está en el `PATH` por defecto, agrega `$env:USERPROFILE\.cargo\bin`:
> ```powershell
> $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
> ```

## Resumen de Pruebas (104+ Tests)

### 1. Pruebas Basadas en Propiedades (`proptest` — Las 14 Propiedades de Corrección)
| Propiedad | Módulo | Descripción |
|---|---|---|
| Propiedad 1 | `valkryn-client::isometric::coords` | Ida y vuelta cuadrícula ↔ pantalla 2:1 en los 3 tamaños de baldosa |
| Propiedad 2 | `valkryn-client::isometric::z_order` | Ordenamiento monotónico de profundidad (`y + z_offset`) |
| Propiedad 3 | `valkryn-shared::character` | Los atributos iniciales suman 100, cada uno en `[5, 50]` |
| Propiedad 4 | `valkryn-shared::character` | Salud/Mana/Stamina derivados = CON/INT/DEX × 10 |
| Propiedad 5 | `valkryn-shared::combat` | Daño cuerpo a cuerpo dentro de `[1, ataque * 1.1 * (2 si crítico)]` |
| Propiedad 6 | `valkryn-shared::inventory` | Invariante de capacidad máxima de 20 ranuras al agregar ítems |
| Propiedad 7 | `valkryn-shared::inventory` | Fusión de pilas limitada a `stack_size` preservando excedente |
| Propiedad 8 | `valkryn-shared::quests` | El progreso de objetivos nunca excede la cantidad requerida |
| Propiedad 9 | `valkryn-server::auth` | Validez de sesión por 24 horas y rechazo tras expiración |
| Propiedad 10 | `valkryn-shared::chat` | >5 mensajes en 10s activa silencio de 30s y rechaza spam |
| Propiedad 11 | `valkryn-server::character_repository` | Persistencia inmediata en PostgreSQL y recarga consistente |
| Propiedad 12 | `valkryn-shared::character` | Actualización inmediata de estadísticas al equipar/desequipar |
| Propiedad 13 | `valkryn-shared::combat` | Muerte al llegar a 0 HP y respawn de 30s en zona segura más cercana |
| Propiedad 14 | `valkryn-shared::serialization` | Serialización binaria ida y vuelta de `Position2D`/`Position3D` |

### 2. Pruebas de Integración y Carga
- `client/tests/network_integration.rs`: Pruebas en vivo TCP y WebSocket entre cliente y servidor, Keep-Alive `0xF0`, difusión por zona y desconexión desde el servidor.
- `client/tests/e2e_gameplay.rs`: Flujo completo de juego de extremo a extremo (personaje, predicción, combate, misiones, mercader, clanes, chat y pathfinding).
- `server/tests/load_test.rs`: Simulación de 10,000 entidades concurrentes sobre `DeltaTracker`, `MovementValidator`, `NetworkRateLimiter` y `SessionStore`, además de 64 conexiones TCP simultáneas.
- `server/src/auth.rs` y `server/src/character_repository.rs`: Pruebas de integración en vivo contra PostgreSQL en Docker (se omiten automáticamente si PostgreSQL no responde en `localhost:5432`).
