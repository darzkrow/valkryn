# Changelog / Registro de Cambios

---

## [0.1.0] - 2026-12-09

### English
- **Rebrand**: Renamed project and workspace crates to **Valkryn** (`valkryn-shared`, `valkryn-server`, `valkryn-client`) and environment variables to `VALKRYN_*`.
- **Infrastructure & Docker**: Added `docker-compose.yml` (`valkryn-postgres` PostgreSQL 16 + `valkryn-server`), `server/Dockerfile`, `.env.example`, SQLx connection pooling, and SQL migration runner (`run-migrations`).
- **Valkryn Rendering Engine**: Implemented 2:1 projection (`64x32`, `128x64`, `256x128`), Z-ordering, 80x60 viewport culling, ambient occlusion, parallax scrolling, and Bevy 0.13 `ValkrynRenderPlugin`.
- **Networking**: Implemented binary `bincode` protocol (`0x01`–`0xFF`), 4-byte framing, Tokio TCP & Tungstenite WebSocket servers/clients, 20 Hz delta updates, client-side prediction/interpolation, and anti-speed-hack movement validation.
- **Gameplay Systems**: Character creation (4 races, 4 classes, 6 attributes, derived stats), 10-slot equipment, 20-slot stacking inventory, real-time melee/skill combat, floating damage numbers, 30s death/respawn, PvP/safe zones, quests + `J` journal UI, NPC AI + dialogue + merchant shops, chat channels + rate limiting + friends, guilds + 100-slot guild bank, 1024x1024 zones + 32x32 chunks + portals + instanced dungeons + A* pathfinding, spatial audio, and bilingual EN/ES UI localization.
- **Security**: TLS 1.3 (`rustls`), bcrypt (cost 12), 24h session tokens, 5-failure lockout, TOTP 2FA, SQL/command injection sanitizer, anti-cheat permanent bans, and 100 req/s rate limiting.
- **Verification**: Full unit, property-based (14 properties), E2E, live Docker PostgreSQL persistence/auth, and 10,000-entity load tests.

### Español
- **Identidad del Proyecto**: Renombrado el proyecto y los crates del workspace a **Valkryn** (`valkryn-shared`, `valkryn-server`, `valkryn-client`) y las variables de entorno a `VALKRYN_*`.
- **Infraestructura y Docker**: Se añadieron `docker-compose.yml` (`valkryn-postgres` PostgreSQL 16 + `valkryn-server`), `server/Dockerfile`, `.env.example`, pool de conexiones SQLx y herramienta de migraciones (`run-migrations`).
- **Motor de Renderizado de Valkryn**: Proyección 2:1 (`64x32`, `128x64`, `256x128`), ordenamiento Z, viewport culling 80x60, oclusión ambiental, desplazamiento parallax y `ValkrynRenderPlugin` en Bevy 0.13.
- **Red**: Protocolo binario `bincode` (`0x01`–`0xFF`), entramado de 4 bytes, servidor/cliente TCP (Tokio) y WebSocket (Tungstenite), actualizaciones delta a 20 Hz, predicción/interpolación en cliente y validación anti-speed-hack.
- **Sistemas de Juego**: Creación de personajes (4 razas, 4 clases, 6 atributos), equipamiento de 10 ranuras, inventario de 20 ranuras con apilamiento, combate en tiempo real, números de daño flotantes, respawn de 30s, zonas PvP/seguras, misiones + diario (`J`), IA de NPCs + diálogos + tiendas, chat multicanal + anti-spam + amigos, clanes + banco de 100 ranuras, zonas 1024x1024 + chunks 32x32 + portales + mazmorras instanciadas + pathfinding A*, audio espacial y localización UI EN/ES.
- **Seguridad**: TLS 1.3 (`rustls`), bcrypt (costo 12), tokens de sesión de 24h, bloqueo por intentos fallidos, 2FA TOTP, sanitizador SQL/comandos, anti-cheat y límite de 100 req/s.
- **Verificación**: Pruebas unitarias, basadas en propiedades (14 propiedades), E2E, persistencia/autenticación en Docker PostgreSQL y pruebas de carga para 10,000 entidades.
