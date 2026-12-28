//! Accounts, sessions, permissions and login throttling.

use crate::{
    crypto,
    db::{Db, now},
    error::{Error, Result},
};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::http::StatusCode;
use parking_lot::Mutex;
use rusqlite::{OptionalExtension, Transaction, params};
use serde::Serialize;
use std::{
    collections::{BTreeSet, HashMap},
    sync::LazyLock,
    time::{Duration, Instant},
};

pub const SESSION_DAYS: i64 = 30;
pub const ADMIN_ROLE: &str = "admin";

/// Every permission. The flag tells whether it can be granted for one server.
pub const PERMISSIONS: &[(&str, bool)] = &[
    ("servers.view", true),
    ("servers.power", true),
    ("servers.edit", true),
    ("servers.create", false),
    ("servers.delete", true),
    ("console.view", true),
    ("console.command", true),
    ("config.view", true),
    ("config.edit", true),
    ("backups.view", true),
    ("backups.create", true),
    ("backups.download", true),
    ("backups.restore", true),
    ("backups.delete", true),
    ("tasks.view", true),
    ("tasks.edit", true),
    ("mods.edit", true),
    ("clusters.edit", false),
    ("game.update", false),
    ("users.manage", false),
    ("settings.manage", false),
    ("audit.view", false),
];

const OPERATOR: &[&str] = &[
    "servers.view",
    "servers.power",
    "console.view",
    "console.command",
    "config.view",
    "backups.view",
    "backups.create",
    "tasks.view",
];
const VIEWER: &[&str] = &["servers.view", "console.view", "backups.view", "tasks.view"];

/// Create the built-in roles. The administrator always has everything, also
/// what later versions add.
pub fn seed_roles(db: &Db) -> Result<()> {
    let all: Vec<&str> = PERMISSIONS.iter().map(|p| p.0).collect();
    db.with(|c| {
        for (id, permissions, refresh) in
            [(ADMIN_ROLE, all.as_slice(), true), ("operator", OPERATOR, false), ("viewer", VIEWER, false)]
        {
            let json = serde_json::to_string(permissions).unwrap_or_default();
            c.execute(
                "INSERT INTO roles (id, name, builtin, permissions) VALUES (?1, ?1, 1, ?2) ON CONFLICT DO NOTHING",
                params![id, json],
            )?;
            if refresh {
                c.execute("UPDATE roles SET permissions = ?2 WHERE id = ?1", params![id, json])?;
            }
        }
        Ok(())
    })
}

pub async fn hash_password(password: String) -> Result<String> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|error| Error::internal(format!("password hash: {error}")))
    })
    .await?
}

pub async fn verify_password(password: String, hash: String) -> Result<bool> {
    Ok(tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash).is_ok_and(|hash| Argon2::default().verify_password(password.as_bytes(), &hash).is_ok())
    })
    .await?)
}

pub fn check_username(name: &str) -> Result<()> {
    let ok = (3..=32).contains(&name.len())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok {
        Ok(())
    } else {
        Err(Error::invalid("bad_username", "Use 3 to 32 letters, digits, dots, dashes or underscores"))
    }
}

pub fn check_password(password: &str) -> Result<()> {
    match password.chars().count() {
        0..10 => Err(Error::invalid("weak_password", "The password needs at least 10 characters")),
        10..=256 => Ok(()),
        _ => Err(Error::invalid("weak_password", "The password is too long")),
    }
}

/// The signed-in user and what it may do.
#[derive(Clone, Debug, Serialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub language: String,
    /// Permissions on everything.
    pub global: BTreeSet<String>,
    /// Extra permissions per server.
    pub servers: HashMap<String, BTreeSet<String>>,
}

impl User {
    pub fn can(&self, permission: &str, server: &str) -> bool {
        self.global.contains(permission) || self.servers.get(server).is_some_and(|set| set.contains(permission))
    }
    pub fn require(&self, permission: &str) -> Result<()> {
        if self.global.contains(permission) { Ok(()) } else { Err(Error::forbidden()) }
    }
    /// Servers the user cannot see answer "not found", so that their ids do
    /// not leak.
    pub fn require_on(&self, permission: &str, server: &str) -> Result<()> {
        if !self.can("servers.view", server) {
            Err(Error::not_found("Server"))
        } else if self.can(permission, server) {
            Ok(())
        } else {
            Err(Error::forbidden())
        }
    }
}

pub fn load_user(db: &Db, id: &str) -> Result<Option<User>> {
    db.with(|c| {
        let Some((username, language)) = c
            .query_row("SELECT username, language FROM users WHERE id = ?1 AND active = 1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?
        else {
            return Ok(None);
        };
        let mut user = User { id: id.to_owned(), username, language, global: BTreeSet::new(), servers: HashMap::new() };
        let mut query = c.prepare(
            "SELECT a.server_id, r.permissions FROM role_assignments a
             JOIN roles r ON r.id = a.role_id WHERE a.user_id = ?1",
        )?;
        let rows = query.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (server, json) = row?;
            let permissions: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
            if server.is_empty() {
                user.global.extend(permissions);
            } else {
                user.servers.entry(server).or_default().extend(permissions);
            }
        }
        Ok(Some(user))
    })
}

pub fn has_users(db: &Db) -> Result<bool> {
    db.with(|c| c.query_row("SELECT EXISTS (SELECT 1 FROM users)", [], |r| r.get(0)))
}

pub fn name_taken() -> Error {
    Error::conflict("username_taken", "That user name already exists")
}

/// Insert a user with roles given as (role, server or "" for all), as part of
/// something bigger. False when the name is taken.
pub fn insert_user(
    tx: &Transaction,
    id: &str,
    username: &str,
    hash: &str,
    language: &str,
    roles: &[(String, String)],
) -> rusqlite::Result<bool> {
    let added = tx.execute(
        "INSERT INTO users (id, username, password_hash, language, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
        params![id, username, hash, language, now()],
    )?;
    if added == 1 {
        for (role, server) in roles {
            tx.execute(
                "INSERT INTO role_assignments VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
                params![id, role, server],
            )?;
        }
    }
    Ok(added == 1)
}

pub fn create_user(db: &Db, username: &str, hash: &str, language: &str, roles: &[(String, String)]) -> Result<String> {
    let id = crypto::new_id();
    let created = db.with(|c| {
        let tx = c.transaction()?;
        let added = insert_user(&tx, &id, username, hash, language, roles)?;
        tx.commit()?;
        Ok(added)
    })?;
    if created { Ok(id) } else { Err(name_taken()) }
}

pub fn open_session(db: &Db, user_id: &str, client: &str) -> Result<String> {
    let token = crypto::new_token();
    let client: String = client.chars().take(200).collect();
    db.with(|c| {
        c.execute("DELETE FROM sessions WHERE expires_at < ?1", [now()])?;
        c.execute(
            "INSERT INTO sessions VALUES (?1, ?2, ?3, ?4, ?5)",
            params![crypto::sha256_hex(&token), user_id, now(), now() + SESSION_DAYS * 86400, client],
        )?;
        c.execute("UPDATE users SET last_login_at = ?2 WHERE id = ?1", params![user_id, now()])
    })?;
    Ok(token)
}

pub fn session_user(db: &Db, token: &str) -> Result<Option<User>> {
    let id: Option<String> = db.with(|c| {
        c.query_row(
            "SELECT user_id FROM sessions WHERE token_hash = ?1 AND expires_at > ?2",
            params![crypto::sha256_hex(token), now()],
            |r| r.get(0),
        )
        .optional()
    })?;
    match id {
        Some(id) => load_user(db, &id),
        None => Ok(None),
    }
}

pub fn close_session(db: &Db, token: &str) -> Result<()> {
    db.with(|c| c.execute("DELETE FROM sessions WHERE token_hash = ?1", [crypto::sha256_hex(token)]))?;
    Ok(())
}

#[derive(Serialize)]
pub struct Session {
    /// Enough of the hash to tell one from another.
    pub id: String,
    pub created_at: i64,
    /// What the browser says it is.
    pub client: String,
    pub current: bool,
}

pub fn sessions(db: &Db, user_id: &str, token: &str) -> Result<Vec<Session>> {
    let current = crypto::sha256_hex(token);
    db.with(|c| {
        let mut query = c.prepare(
            "SELECT token_hash, created_at, client FROM sessions
             WHERE user_id = ?1 AND expires_at > ?2 ORDER BY created_at DESC",
        )?;
        let rows = query.query_map(params![user_id, now()], |r| {
            let hash: String = r.get(0)?;
            Ok(Session {
                current: hash == current,
                id: hash[..16].to_owned(),
                created_at: r.get(1)?,
                client: r.get(2)?,
            })
        })?;
        rows.collect()
    })
}

pub fn close_one_session(db: &Db, user_id: &str, id: &str) -> Result<()> {
    db.with(|c| {
        c.execute(
            "DELETE FROM sessions WHERE user_id = ?1 AND length(?2) = 16 AND substr(token_hash, 1, 16) = ?2",
            params![user_id, id],
        )
    })?;
    Ok(())
}

/// End every session of a user except, optionally, the current one.
pub fn close_sessions(db: &Db, user_id: &str, keep: Option<&str>) -> Result<()> {
    let keep = keep.map(crypto::sha256_hex).unwrap_or_default();
    db.with(|c| c.execute("DELETE FROM sessions WHERE user_id = ?1 AND token_hash <> ?2", params![user_id, keep]))?;
    Ok(())
}

/// What turns off the second step.
const NO_TWO_FACTOR: &str = "totp_secret = NULL, totp_active = 0, recovery = '[]'";

pub fn stop_two_factor(db: &Db, user_id: &str) -> Result<()> {
    db.with(|c| c.execute(&format!("UPDATE users SET {NO_TWO_FACTOR} WHERE id = ?1"), [user_id]))?;
    Ok(())
}

/// Give a new password to somebody who lost theirs, and let them in again,
/// also without the phone.
pub async fn reset_password(db: &Db, username: &str, password: &str) -> Result<()> {
    let hash = hash_password(password.to_owned()).await?;
    let id: Option<String> = db.with(|c| {
        c.query_row(
            &format!(
                "UPDATE users SET password_hash = ?2, active = 1, {NO_TWO_FACTOR}
                 WHERE username = ?1 COLLATE NOCASE RETURNING id"
            ),
            params![username, hash],
            |row| row.get(0),
        )
        .optional()
    })?;
    let id = id.ok_or_else(|| Error::not_found("User"))?;
    close_sessions(db, &id, None)?;
    audit(db, None, "user.password", None, username);
    Ok(())
}

pub fn audit(db: &Db, user: Option<&User>, action: &str, server: Option<&str>, detail: &str) {
    let (id, name) = user.map_or((None, "panel"), |u| (Some(u.id.as_str()), u.username.as_str()));
    let saved = db.with(|c| {
        c.execute(
            "INSERT INTO audit_log (at, user_id, username, action, server_id, detail)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![now(), id, name, action, server, detail],
        )
    });
    if let Err(error) = saved {
        tracing::error!("audit log: {error}");
    }
}

/// Slows down password guessing, by address and by account.
#[derive(Default)]
pub struct LoginLimiter(Mutex<HashMap<String, (u32, Instant)>>);

/// Accounts get a higher limit than addresses: a low one would let anybody
/// lock another user out by failing on purpose.
fn allowed(key: &str) -> u32 {
    if key.starts_with("user:") { 50 } else { 5 }
}
const WINDOW: Duration = Duration::from_secs(15 * 60);

impl LoginLimiter {
    /// Count an attempt before checking the password, so that parallel
    /// guesses cannot slip through.
    pub fn attempt(&self, keys: &[String]) -> Result<()> {
        let mut table = self.0.lock();
        let moment = Instant::now();
        table.retain(|_, (_, since)| moment.duration_since(*since) < WINDOW);
        if keys.iter().any(|key| table.get(key).is_some_and(|(count, _)| *count >= allowed(key))) {
            return Err(Error::new(
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_attempts",
                "Too many attempts, wait 15 minutes",
            ));
        }
        for key in keys {
            let entry = table.entry(key.clone()).or_insert((0, moment));
            *entry = (entry.0 + 1, moment);
        }
        Ok(())
    }
    pub fn clear(&self, keys: &[String]) {
        let mut table = self.0.lock();
        for key in keys {
            table.remove(key);
        }
    }
}

/// Checked when the user does not exist, so that the answer takes as long.
static DUMMY_HASH: LazyLock<String> =
    LazyLock::new(|| Argon2::default().hash_password(b"no such user").map(|h| h.to_string()).unwrap_or_default());

/// The user id if the credentials are right.
pub async fn check_login(db: &Db, username: &str, password: String) -> Result<Option<String>> {
    let found: Option<(String, String)> = db.with(|c| {
        c.query_row("SELECT id, password_hash FROM users WHERE username = ?1 AND active = 1", [username], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()
    })?;
    let (id, hash) = match found {
        Some((id, hash)) => (Some(id), hash),
        None => (None, DUMMY_HASH.clone()),
    };
    let valid = verify_password(password, hash).await?;
    Ok(id.filter(|_| valid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn login_sessions_and_scoped_permissions() {
        let db = Db::in_memory().unwrap();
        seed_roles(&db).unwrap();
        let hash = hash_password("correct horse".into()).await.unwrap();
        let id = create_user(&db, "Joel", &hash, "es", &[("viewer".into(), "s1".into())]).unwrap();
        assert!(create_user(&db, "joel", &hash, "es", &[]).is_err());

        assert_eq!(check_login(&db, "JOEL", "correct horse".into()).await.unwrap(), Some(id.clone()));
        assert_eq!(check_login(&db, "joel", "wrong".into()).await.unwrap(), None);
        assert_eq!(check_login(&db, "nobody", "no such user".into()).await.unwrap(), None);

        let token = open_session(&db, &id, "test").unwrap();
        let user = session_user(&db, &token).unwrap().unwrap();
        assert!(user.can("servers.view", "s1") && !user.can("servers.view", "s2"));
        assert_eq!(user.require_on("servers.power", "s1").unwrap_err().code, "forbidden");
        assert_eq!(user.require_on("servers.power", "s2").unwrap_err().code, "not_found");
        assert!(user.require("users.manage").is_err());

        reset_password(&db, "joel", "another password").await.unwrap();
        assert!(session_user(&db, &token).unwrap().is_none());
        assert_eq!(check_login(&db, "joel", "another password".into()).await.unwrap(), Some(id.clone()));
        assert!(reset_password(&db, "nobody", "another password").await.is_err());
        let token = open_session(&db, &id, "test").unwrap();

        close_sessions(&db, &id, Some(&token)).unwrap();
        assert!(session_user(&db, &token).unwrap().is_some());
        db.with(|c| c.execute("UPDATE users SET active = 0", [])).unwrap();
        assert!(session_user(&db, &token).unwrap().is_none());
    }

    #[test]
    fn limiter_blocks_the_sixth_attempt() {
        let limiter = LoginLimiter::default();
        let keys = ["ip:1".to_owned(), "user:joel".to_owned()];
        for _ in 0..5 {
            limiter.attempt(&keys).unwrap();
        }
        assert_eq!(limiter.attempt(&keys[..1]).unwrap_err().code, "too_many_attempts");
        limiter.clear(&keys);
        limiter.attempt(&keys).unwrap();
    }
}
