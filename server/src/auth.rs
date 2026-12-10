//! Authentication & Account System / Sistema de Autenticación y Cuentas
//! ======================================================================
//! Account registration (bcrypt cost 12), 24-hour session tokens,
//! 5-failure / 15-minute lockout, 8-character slot limit, and TOTP 2FA.
//! See Requirements: 9.1–9.7, 15.6

use crate::database::DatabasePool;
use chrono::{DateTime, Duration, Utc};
use valkryn_shared::errors::{
    AuthError, AuthResult, DatabaseError, DatabaseResult, GameError, GameResult,
};
use valkryn_shared::types::{AccountId, CharacterId, SessionToken};
use valkryn_shared::utils::auth::{
    BCRYPT_COST, FAILED_ATTEMPT_WINDOW, LOCKOUT_DURATION, MAX_CHARACTERS, MAX_FAILED_ATTEMPTS,
    SESSION_DURATION,
};
use valkryn_shared::utils::{validate_password, validate_username};
use parking_lot::RwLock;
use sqlx::Row;
use std::collections::{HashMap, HashSet, VecDeque};
use totp_rs::{Algorithm, Secret, TOTP};

/// Authentication service configuration / Configuración de autenticación
#[derive(Debug, Clone)]
pub struct AuthConfig {
    /// Bcrypt cost factor (default 12 per Requirement 9.2)
    pub bcrypt_cost: u32,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            bcrypt_cost: BCRYPT_COST,
        }
    }
}

/// Active login session metadata / Datos de sesión activa
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionData {
    pub account_id: AccountId,
    pub token: SessionToken,
    pub issued_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub active_character: Option<CharacterId>,
}

impl SessionData {
    /// Returns `true` strictly before expiration (`now < expires_at`).
    pub fn is_valid_at(&self, now: DateTime<Utc>) -> bool {
        now >= self.issued_at && now < self.expires_at
    }
}

/// Thread-safe session store enforcing 24h validity and single-character online checks.
#[derive(Debug, Default)]
pub struct SessionStore {
    sessions: RwLock<HashMap<SessionToken, SessionData>>,
    online_characters: RwLock<HashSet<CharacterId>>,
}

impl SessionStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Issue a new 24-hour session token for `account_id`.
    pub fn create_session(&self, account_id: AccountId, now: DateTime<Utc>) -> SessionData {
        let token = SessionToken::new();
        let data = SessionData {
            account_id,
            token: token.clone(),
            issued_at: now,
            expires_at: now + Duration::seconds(SESSION_DURATION),
            active_character: None,
        };
        self.sessions.write().insert(token, data.clone());
        data
    }

    /// Validate a session token at `now`, evicting expired tokens so they cannot be reused.
    pub fn validate_session(
        &self,
        token: &SessionToken,
        now: DateTime<Utc>,
    ) -> AuthResult<SessionData> {
        let mut sessions = self.sessions.write();
        let Some(data) = sessions.get(token).cloned() else {
            return Err(AuthError::SessionExpired);
        };
        if !data.is_valid_at(now) {
            if let Some(ch) = data.active_character {
                self.online_characters.write().remove(&ch);
            }
            sessions.remove(token);
            return Err(AuthError::SessionExpired);
        }
        Ok(data)
    }

    /// Bind an online character to the session, rejecting if already logged in (Requirement 9.6).
    pub fn set_active_character(
        &self,
        token: &SessionToken,
        character_id: CharacterId,
        now: DateTime<Utc>,
    ) -> GameResult<()> {
        let mut sessions = self.sessions.write();
        let Some(data) = sessions.get_mut(token) else {
            return Err(GameError::InvalidToken);
        };
        if !data.is_valid_at(now) {
            sessions.remove(token);
            return Err(GameError::SessionExpired);
        }

        let mut online = self.online_characters.write();
        if online.contains(&character_id) {
            return Err(GameError::CharacterAlreadyOnline);
        }
        if let Some(prev) = data.active_character.replace(character_id) {
            online.remove(&prev);
        }
        online.insert(character_id);
        Ok(())
    }

    /// Check whether `character_id` is currently online in any active session.
    pub fn is_character_online(&self, character_id: &CharacterId) -> bool {
        self.online_characters.read().contains(character_id)
    }

    /// Logout and invalidate a session token.
    pub fn logout(&self, token: &SessionToken) {
        if let Some(removed) = self.sessions.write().remove(token) {
            if let Some(ch) = removed.active_character {
                self.online_characters.write().remove(&ch);
            }
        }
    }
}

/// Tracks failed login attempts per username: 5 failures in 5 minutes -> 15-minute lockout.
#[derive(Debug, Default)]
pub struct LockoutTracker {
    failures: RwLock<HashMap<String, VecDeque<DateTime<Utc>>>>,
    locked_until: RwLock<HashMap<String, DateTime<Utc>>>,
}

impl LockoutTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if `username` is locked out at `now`.
    pub fn locked_until(&self, username: &str, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let key = username.to_ascii_lowercase();
        let mut locks = self.locked_until.write();
        if let Some(&until) = locks.get(&key) {
            if now < until {
                return Some(until);
            }
            locks.remove(&key);
        }
        None
    }

    /// Record a failed attempt at `now`. Returns `Some(locked_until)` if lockout triggered.
    pub fn record_failure(&self, username: &str, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let key = username.to_ascii_lowercase();
        let mut failures = self.failures.write();
        let attempts = failures.entry(key.clone()).or_default();

        let window_start = now - Duration::seconds(FAILED_ATTEMPT_WINDOW);
        while let Some(&oldest) = attempts.front() {
            if oldest < window_start {
                attempts.pop_front();
            } else {
                break;
            }
        }

        attempts.push_back(now);
        if attempts.len() >= MAX_FAILED_ATTEMPTS as usize {
            let until = now + Duration::minutes(LOCKOUT_DURATION);
            self.locked_until.write().insert(key, until);
            attempts.clear();
            Some(until)
        } else {
            None
        }
    }

    /// Clear failure history after a successful login.
    pub fn reset(&self, username: &str) {
        let key = username.to_ascii_lowercase();
        self.failures.write().remove(&key);
        self.locked_until.write().remove(&key);
    }
}

/// Two-factor authentication helper using RFC 6238 TOTP (Requirement 15.6).
pub struct TotpHelper;

impl TotpHelper {
    /// Generate a base32 secret (32 chars) and `otpauth://` provisioning URL.
    pub fn generate_secret(username: &str) -> AuthResult<(String, String)> {
        let secret = Secret::generate_secret();
        let secret_b32 = secret.to_encoded().to_string();
        let bytes = secret
            .to_bytes()
            .map_err(|_| AuthError::TwoFactorNotConfigured)?;
        let totp = TOTP::new(
            Algorithm::SHA1,
            6,
            1,
            30,
            bytes,
            Some("Valkryn".to_string()),
            username.to_string(),
        )
        .map_err(|_| AuthError::TwoFactorNotConfigured)?;
        Ok((secret_b32, totp.get_url()))
    }

    /// Generate a 6-digit TOTP code for `unix_secs` (used in tests and verification).
    pub fn generate_code(secret_base32: &str, unix_secs: u64) -> AuthResult<String> {
        let totp = Self::build_totp(secret_base32, "user")?;
        Ok(totp.generate(unix_secs))
    }

    /// Verify a 6-digit TOTP code against `secret_base32` at `unix_secs`.
    pub fn verify_code(secret_base32: &str, code: &str, unix_secs: u64) -> AuthResult<bool> {
        let totp = Self::build_totp(secret_base32, "user")?;
        let safe_time = unix_secs.max(30);
        Ok(totp.check(code, safe_time))
    }

    fn build_totp(secret_base32: &str, username: &str) -> AuthResult<TOTP> {
        let secret = Secret::Encoded(secret_base32.to_string());
        let bytes = secret.to_bytes().map_err(|_| AuthError::Invalid2FACode)?;
        TOTP::new(
            Algorithm::SHA1,
            6,
            1,
            30,
            bytes,
            Some("Valkryn".to_string()),
            username.to_string(),
        )
        .map_err(|_| AuthError::TwoFactorNotConfigured)
    }
}

/// Authentication service backed by PostgreSQL `accounts` & `characters` tables.
pub struct AuthService {
    pool: DatabasePool,
    config: AuthConfig,
    pub sessions: SessionStore,
    pub lockouts: LockoutTracker,
}

impl AuthService {
    pub fn new(pool: DatabasePool, config: AuthConfig) -> Self {
        Self {
            pool,
            config,
            sessions: SessionStore::new(),
            lockouts: LockoutTracker::new(),
        }
    }

    /// Register a new account validating username (3-16 alphanumeric) and password (>= 8 chars)
    /// and hashing with bcrypt (default cost 12).
    pub async fn register_account(
        &self,
        username: &str,
        password: &str,
    ) -> AuthResult<AccountId> {
        if !validate_username(username) || !validate_password(password) {
            return Err(AuthError::InvalidCredentials);
        }

        let password_hash = bcrypt::hash(password, self.config.bcrypt_cost)
            .map_err(|_| AuthError::InvalidCredentials)?;
        let account_id = AccountId::new();

        sqlx::query(
            r#"
            INSERT INTO accounts (id, username, password_hash)
            VALUES ($1, $2, $3)
            "#,
        )
        .bind(account_id.0)
        .bind(username)
        .bind(&password_hash)
        .execute(self.pool.pool())
        .await
        .map_err(|_| AuthError::InvalidCredentials)?;

        Ok(account_id)
    }

    /// Enable 2FA TOTP for `account_id`, persisting the secret in PostgreSQL.
    pub async fn enable_2fa(
        &self,
        account_id: AccountId,
        username: &str,
    ) -> AuthResult<(String, String)> {
        let (secret, url) = TotpHelper::generate_secret(username)?;
        sqlx::query("UPDATE accounts SET totp_secret = $2 WHERE id = $1")
            .bind(account_id.0)
            .bind(&secret)
            .execute(self.pool.pool())
            .await
            .map_err(|_| AuthError::TwoFactorNotConfigured)?;
        Ok((secret, url))
    }

    /// Authenticate username/password (and optional 2FA TOTP code), enforcing lockout and
    /// issuing a 24-hour `SessionData` token.
    pub async fn login(
        &self,
        username: &str,
        password: &str,
        totp_code: Option<&str>,
        now: DateTime<Utc>,
    ) -> AuthResult<SessionData> {
        if let Some(until) = self.lockouts.locked_until(username, now) {
            return Err(AuthError::AccountLocked(until.to_rfc3339()));
        }

        let row = sqlx::query(
            r#"
            SELECT id, password_hash, totp_secret, is_active
            FROM accounts
            WHERE username = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(username)
        .fetch_optional(self.pool.pool())
        .await
        .map_err(|_| AuthError::InvalidCredentials)?;

        let Some(row) = row else {
            if let Some(until) = self.lockouts.record_failure(username, now) {
                return Err(AuthError::AccountLocked(until.to_rfc3339()));
            }
            return Err(AuthError::InvalidCredentials);
        };

        let is_active: bool = row.get("is_active");
        if !is_active {
            return Err(AuthError::AccountLocked("Account disabled".to_string()));
        }

        let password_hash: String = row.get("password_hash");
        let valid_pw = bcrypt::verify(password, &password_hash).unwrap_or(false);
        if !valid_pw {
            if let Some(until) = self.lockouts.record_failure(username, now) {
                return Err(AuthError::AccountLocked(until.to_rfc3339()));
            }
            return Err(AuthError::InvalidCredentials);
        }

        let totp_secret: Option<String> = row.get("totp_secret");
        if let Some(secret) = totp_secret {
            let Some(code) = totp_code else {
                return Err(AuthError::Invalid2FACode);
            };
            let unix_secs = now.timestamp().max(30) as u64;
            if !TotpHelper::verify_code(&secret, code, unix_secs)? {
                return Err(AuthError::Invalid2FACode);
            }
        }

        self.lockouts.reset(username);
        let account_id = AccountId(row.get("id"));
        let _ = sqlx::query("UPDATE accounts SET last_login = NOW() WHERE id = $1")
            .bind(account_id.0)
            .execute(self.pool.pool())
            .await;

        Ok(self.sessions.create_session(account_id, now))
    }

    /// Validate a session token at `now`.
    pub fn validate_session(
        &self,
        token: &SessionToken,
        now: DateTime<Utc>,
    ) -> AuthResult<SessionData> {
        self.sessions.validate_session(token, now)
    }

    /// Enforce maximum 8 characters per account (Requirement 9.5).
    pub async fn can_create_character(&self, account_id: AccountId) -> DatabaseResult<bool> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM characters WHERE account_id = $1 AND deleted_at IS NULL",
        )
        .bind(account_id.0)
        .fetch_one(self.pool.pool())
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        Ok(count < MAX_CHARACTERS as i64)
    }

    /// Log into a specific character, rejecting if already online (Requirement 9.6).
    pub fn login_character(
        &self,
        token: &SessionToken,
        character_id: CharacterId,
        now: DateTime<Utc>,
    ) -> GameResult<()> {
        self.sessions.set_active_character(token, character_id, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::DatabaseConfig;
    use proptest::prelude::*;
    use serial_test::serial;

    #[test]
    fn test_lockout_after_5_failures_in_5_minutes() {
        let tracker = LockoutTracker::new();
        let t0 = Utc::now();

        for i in 0..4 {
            assert!(tracker.record_failure("alice", t0 + Duration::seconds(i * 10)).is_none());
            assert!(tracker.locked_until("alice", t0 + Duration::seconds(i * 10)).is_none());
        }

        // 5th failure triggers 15-minute lockout
        let until = tracker
            .record_failure("alice", t0 + Duration::seconds(45))
            .expect("lockout expected");
        assert!(tracker.locked_until("alice", t0 + Duration::minutes(10)).is_some());
        assert!(tracker.locked_until("alice", until + Duration::seconds(1)).is_none());
    }

    #[test]
    fn test_totp_secret_generation_and_verification() {
        let (secret, url) = TotpHelper::generate_secret("alice").unwrap();
        assert!(secret.len() <= 32);
        assert!(url.starts_with("otpauth://totp/"));

        let now_secs = 1_700_000_000u64;
        let code = TotpHelper::generate_code(&secret, now_secs).unwrap();
        assert_eq!(code.len(), 6);
        assert!(TotpHelper::verify_code(&secret, &code, now_secs).unwrap());
        assert!(!TotpHelper::verify_code(&secret, "000000", now_secs).unwrap());
    }

    #[tokio::test]
    #[serial]
    async fn test_auth_service_live_postgres_register_login_2fa_and_slots() {
        let config = DatabaseConfig::from_env();
        let host_port = config
            .url
            .split('@')
            .nth(1)
            .and_then(|s| s.split('/').next())
            .unwrap_or("localhost:5432");

        if tokio::net::TcpStream::connect(host_port).await.is_err() {
            return;
        }

        let pool = DatabasePool::new(config).await.expect("connect to Postgres");
        let auth = AuthService::new(pool.clone(), AuthConfig::default());

        let suffix = &uuid::Uuid::new_v4().simple().to_string()[..8];
        let username = format!("auth{}", suffix);
        let password = "SuperSecurePassword123";

        let account_id = auth
            .register_account(&username, password)
            .await
            .expect("register account with bcrypt cost 12");

        // Verify stored bcrypt hash uses cost 12 ($2b$12$ or $2y$12$)
        let stored_hash: String =
            sqlx::query_scalar("SELECT password_hash FROM accounts WHERE id = $1")
                .bind(account_id.0)
                .fetch_one(pool.pool())
                .await
                .unwrap();
        assert!(stored_hash.contains("$12$"), "Expected bcrypt cost 12, got {}", stored_hash);

        let now = Utc::now();
        let session = auth
            .login(&username, password, None, now)
            .await
            .expect("login succeeds");
        assert!(auth.validate_session(&session.token, now).is_ok());

        // Duplicate character login rejected (Requirement 9.6)
        let char_id = CharacterId::new();
        auth.login_character(&session.token, char_id, now).unwrap();
        let session2 = auth.sessions.create_session(account_id, now);
        assert!(matches!(
            auth.login_character(&session2.token, char_id, now),
            Err(GameError::CharacterAlreadyOnline)
        ));

        // Character slot check (< 8)
        assert!(auth.can_create_character(account_id).await.unwrap());

        // Enable 2FA TOTP and verify login enforces valid TOTP code
        let (secret, _) = auth.enable_2fa(account_id, &username).await.unwrap();
        assert!(matches!(
            auth.login(&username, password, None, now).await,
            Err(AuthError::Invalid2FACode)
        ));
        let valid_code = TotpHelper::generate_code(&secret, now.timestamp() as u64).unwrap();
        assert!(auth
            .login(&username, password, Some(&valid_code), now)
            .await
            .is_ok());

        // Cleanup test account
        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id.0)
            .execute(pool.pool())
            .await
            .unwrap();
    }

    // Property 9: Session Token Validity
    // Validates: Requirements 9.3
    proptest! {
        #[test]
        fn proptest_session_token_validity(
            offset_valid_secs in 0i64..SESSION_DURATION,
            offset_expired_secs in SESSION_DURATION..(SESSION_DURATION + 86_400),
        ) {
            let store = SessionStore::new();
            let issued_at = Utc::now();
            let session = store.create_session(AccountId::new(), issued_at);

            prop_assert_eq!(session.expires_at - session.issued_at, Duration::hours(24));
            prop_assert!(store.validate_session(&session.token, issued_at + Duration::seconds(offset_valid_secs)).is_ok());

            // At or after 24 hours, token is rejected and cannot be reused even if clock moves back
            prop_assert!(matches!(
                store.validate_session(&session.token, issued_at + Duration::seconds(offset_expired_secs)),
                Err(AuthError::SessionExpired)
            ));
            prop_assert!(matches!(
                store.validate_session(&session.token, issued_at),
                Err(AuthError::SessionExpired)
            ));
        }
    }
}
