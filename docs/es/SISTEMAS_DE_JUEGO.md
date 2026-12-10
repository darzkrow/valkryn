# Valkryn — Sistemas de Juego

[English (EN)](../en/GAMEPLAY_SYSTEMS.md) | [Volver al README](../../README.md)

## 1. Motor de Renderizado Isométrico (`client/src/isometric/`)
- **Proyección**: Proyección isométrica clásica 2:1 (`screen_x = (x - y) * half_w`, `screen_y = (x + y) * half_h`).
- **Tamaños de Baldosa**: `Tile64x32` (64×32), `Tile128x64` (128×64), `Tile256x128` (256×128).
- **Ordenamiento Z**: Prioridad de profundidad `y + (height * 10.0) as i32` mapeada al eje Z ortográfico de Bevy.
- **Viewport Culling**: Área visible de 80×60 baldosas (`cull_visible_tiles`) con recorte de bordes y oclusión ambiental (`ambient_occlusion_factor`).
- **Parallax**: `ParallaxBackground` soporta múltiples capas ordenadas con velocidades independientes en X/Y.

## 2. Sistema de Personajes y Equipamiento (`shared/src/character.rs`)
- **Razas**: `Human` (Humano), `Elf` (Elfo), `Dwarf` (Enano), `Orc` (Orco).
- **Clases**: `Warrior` (Guerrero), `Mage` (Mago), `Rogue` (Pícaro), `Cleric` (Clérigo). Enanos y Orcos restringen `Mage`.
- **Atributos**: `Strength`, `Dexterity`, `Intelligence`, `Constitution`, `Wisdom`, `Charisma`.
  - Al crear un personaje se distribuyen **100** puntos en total, con valores entre **5** y **50** por atributo.
  - Cada subida de nivel otorga **+5** puntos de atributo.
- **Estadísticas Derivadas**:
  - `max_health = Constitution * 10`
  - `max_mana = Intelligence * 10`
  - `max_stamina = Dexterity * 10`
  - `attack_power = 10 + Strength`, `defense = 5 + Constitution / 2`, `crit_chance = 0.05 + Dexterity * 0.001`
- **Ranuras de Equipo (10)**: `Head`, `Chest`, `Legs`, `Feet`, `Hands`, `MainHand`, `OffHand`, `RingLeft`, `RingRight`, `Amulet`. Equipar o desequipar actualiza las estadísticas al instante y valida el nivel requerido.

## 3. Inventario e Ítems (`shared/src/items.rs`, `shared/src/inventory.rs`)
- **Niveles de Calidad**: `Common` (Blanco), `Uncommon` (Verde), `Rare` (Azul), `Epic` (Púrpura), `Legendary` (Naranja).
- **Inventario de 20 Ranuras**: `add_item` atómico con apilamiento hasta `stack_size`, `remove_item`, `move_item`, combinación de pilas adyacentes (`combine_adjacent_stacks`), almacenamiento de oro, rango de recogida de 3 baldosas (`can_pick_up`) y menú contextual (`Use`, `Equip`, `Drop`, `Trade`).

## 4. Sistema de Combate (`shared/src/combat.rs`, `client/src/combat.rs`)
- **Fórmula de Daño**: `(Ataque - Defensa) * Random(0.9, 1.1)`, multiplicado por `2.0` en golpe crítico, daño mínimo `1`.
- **Velocidad de Ataque y Habilidades**: Base de 1.0 ataque/segundo modificada por la velocidad del arma (`AttackSpeedTracker`); `SkillBook` valida costo de mana y cooldowns en segundos.
- **Muerte y Reaparición**: Al llegar a 0 HP entra en estado `Dead` durante **30 segundos** y reaparece en la ubicación segura más cercana (`DeathRespawnState`).
- **Zonas PvP y Seguras**: `check_pvp_allowed` impide el daño jugador contra jugador en zonas `Safe`/`PvE` mostrando una advertencia; habilitado en zonas `PvP`.
- **Números Flotantes de Daño**: Se muestran durante **1.5 segundos** con indicador `CRIT` (`DamageVisualizationPlugin`).

## 5. Sistema de Misiones (`shared/src/quests.rs`, `client/src/quest_ui.rs`)
- **Objetivos**: `KillMonsters`, `CollectItems`, `TalkToNpc`, `ReachLocation`.
- **Ciclo de Vida**: Validación de prerequisitos y nivel (`available_quests_for_npc`), seguimiento con límite exacto por objetivo, entrega de recompensas (XP, oro, ítems), abandono limpiando ítems de misión y diario abierto con la tecla `J` (`QuestJournalPlugin`).

## 6. Sistema de NPCs e IA (`shared/src/npc.rs`)
- **Tipos de NPC**: `Merchant`, `Trainer`, `QuestGiver`, `Guard`, `Monster`, `Boss`.
- **Máquina de Estados de IA**: `Idle`, `Patrolling` (rutas), `Chasing` (rango aggro 10 baldosas), `Attacking`, `Returning` (regresa al superar aggro + 5 = 15 baldosas), `Dead` (respawn configurable de 60s).
- **Diálogos y Tienda**: Árboles ramificados `DialogueTree` (con oferta de misiones) y tienda `MerchantShop` para compra/venta.

## 7. Chat, Amigos y Clanes (`shared/src/chat.rs`, `shared/src/guild.rs`)
- **Chat**: `Say` (30 baldosas), `Shout` (toda la zona), `Whisper` (`/w [nombre] [mensaje]`), `Party`, `Guild`, marcas de hora `HH:MM`, filtro configurable `ProfanityFilter`, `ChatRateLimiter` (>5 mensajes en 10s -> silencio de 30s) y notificaciones de amigos en línea (`FriendsList`).
- **Clanes**: Nombres únicos de 3–20 caracteres alfanuméricos, rangos (`Leader`, `Officer`, `Member`, `Recruit`) con permisos, invitaciones, lista de miembros conectados/desconectados, `GuildBank` de 100 ranuras con registro de transacciones y chat de clan.

## 8. Mundo, Audio e Interfaz (`shared/src/world.rs`, `client/src/audio.rs`, `client/src/ui.rs`)
- **Mundo**: Zonas `1024×1024`+, streaming por chunks de `32×32`, penalizaciones de terreno (`Water` 50%, `Mountain` 25%, `Forest` 75%, `Snow` 75%, `Grass`/`Desert` 100%), transiciones de borde, portales, mazmorras privadas instanciadas por grupo (`DungeonInstance`) y pathfinding A* (`find_path`).
- **Audio**: Formatos OGG/WAV/MP3, canales `Music`/`Sfx`/`Voice`, crossfade de música por zona, paneo espacial 3D y volúmenes persistidos en JSON.
- **Interfaz (UI)**: Barras HUD de Salud/Mana/XP, barra de 10 habilidades (`1`–`0`), inventario (`B`), minimapa (`M`), hoja de personaje (`C`), diario (`J`), notificaciones con autocierre en 5s, retícula de objetivo, escalado por relación de aspecto y localización externa EN/ES.
