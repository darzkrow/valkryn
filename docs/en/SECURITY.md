# Valkryn — Security & Anti-Cheat Architecture

[Español (ES)](../es/SEGURIDAD.md) | [Back to README](../../README.md)

## Transport Encryption (`server/src/security.rs`)
- `build_tls_13_server_config_from_pem` configures `rustls::ServerConfig` using `aws-lc-rs` restricted strictly to **TLS 1.3** (`rustls::version::TLS13`), loading X.509 certificate chains and PKCS#8/RSA/EC private keys via `rustls-pemfile`.

## Authentication, Lockout & 2FA (`server/src/auth.rs`)
- **Validation**: Usernames must be 3–16 alphanumeric characters; passwords must be at least 8 characters.
- **Password Hashing**: `bcrypt` with cost factor **12** (`BCRYPT_COST = 12`).
- **Sessions**: `SessionStore` issues cryptographically random 64-char `SessionToken`s valid for **24 hours** (`86,400s`), immediately evicts expired tokens so they cannot be reused, and rejects duplicate logins for an already-online character.
- **Brute-Force Protection**: `LockoutTracker` locks an account for **15 minutes** after **5 failed attempts within 5 minutes**.
- **Two-Factor Authentication (TOTP)**: `TotpHelper` (`totp-rs`) generates 32-char Base32 secrets, `otpauth://` provisioning URLs (issuer `"Valkryn"`), and verifies 6-digit RFC 6238 codes.

## Input Sanitization, Anti-Cheat & Rate Limiting
- **Injection Prevention**: `InputSanitizer` rejects null bytes, length overflows, SQL injection patterns (`UNION SELECT`, `DROP TABLE`, `--`, `' OR '1'='1`), and shell command metacharacters (`$(`, `` ` ``, `;`, `|`, `&&`, `||`, `<`, `>`). Parameterized SQLx queries are used for all database access.
- **Anti-Cheat (`AntiCheatSystem`)**: Tracks `SpeedHack`, `UnauthorizedSoftware`, `MemoryManipulation`, and `InvalidPacketData` detections; permanently bans exploit offenders immediately on unauthorized software/memory manipulation or after 3 flagged incidents.
- **Movement Validation (`MovementValidator`)**: Enforces map bounds, monotonic timestamps, and terrain-scaled speed limits, triggering `DisconnectReason::SpeedHackDetected`.
- **Network Rate Limiting (`NetworkRateLimiter`)**: Enforces a sliding 1-second window capped at **100 requests/second** per `ClientId`.
