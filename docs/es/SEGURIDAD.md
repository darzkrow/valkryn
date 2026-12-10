# Valkryn — Arquitectura de Seguridad y Anti-Cheat

[English (EN)](../en/SECURITY.md) | [Volver al README](../../README.md)

## Cifrado de Transporte (`server/src/security.rs`)
- `build_tls_13_server_config_from_pem` configura `rustls::ServerConfig` con el proveedor `aws-lc-rs` restringido estrictamente a **TLS 1.3** (`rustls::version::TLS13`), cargando cadenas de certificados X.509 y claves privadas mediante `rustls-pemfile`.

## Autenticación, Bloqueo y 2FA (`server/src/auth.rs`)
- **Validación**: Nombres de usuario de 3 a 16 caracteres alfanuméricos; contraseñas de mínimo 8 caracteres.
- **Hashing de Contraseñas**: `bcrypt` con factor de costo **12** (`BCRYPT_COST = 12`).
- **Sesiones**: `SessionStore` emite tokens aleatorios `SessionToken` de 64 caracteres válidos por **24 horas** (`86,400s`), invalida inmediatamente tokens expirados para impedir su reutilización y rechaza inicios de sesión duplicados de un personaje ya conectado.
- **Protección contra Fuerza Bruta**: `LockoutTracker` bloquea la cuenta durante **15 minutos** tras **5 intentos fallidos en 5 minutos**.
- **Autenticación de Dos Factores (TOTP)**: `TotpHelper` (`totp-rs`) genera secretos Base32 de 32 caracteres, URLs `otpauth://` (emisor `"Valkryn"`) y valida códigos RFC 6238 de 6 dígitos.

## Sanitización, Anti-Cheat y Límite de Tasa
- **Prevención de Inyecciones**: `InputSanitizer` rechaza bytes nulos, desbordamientos de longitud, patrones de inyección SQL (`UNION SELECT`, `DROP TABLE`, `--`, `' OR '1'='1`) y metacaracteres de inyección de comandos (`$(`, `` ` ``, `;`, `|`, `&&`, `||`, `<`, `>`). Todas las consultas de base de datos usan parámetros enlazados con SQLx.
- **Anti-Cheat (`AntiCheatSystem`)**: Registra detecciones de `SpeedHack`, `UnauthorizedSoftware`, `MemoryManipulation` e `InvalidPacketData`; aplica baneo permanente inmediato ante software no autorizado o manipulación de memoria, o tras 3 incidentes acumulados.
- **Validación de Movimiento (`MovementValidator`)**: Valida límites de mapa, marcas temporales monotónicas y velocidad máxima por terreno, desconectando con `DisconnectReason::SpeedHackDetected`.
- **Límite de Tasa de Red (`NetworkRateLimiter`)**: Aplica una ventana deslizante de 1 segundo con un máximo de **100 peticiones/segundo** por conexión (`ClientId`).
