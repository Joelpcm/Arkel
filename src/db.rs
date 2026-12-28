//! SQLite storage and schema migrations.

use crate::error::Result;
use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension, params};
use std::{path::Path, sync::Arc};

/// Each entry runs once, in order. Never edit one that has been released.
const MIGRATIONS: &[&str] = &[
    // 1: accounts, permissions, audit and settings
    "
    CREATE TABLE users (
        id            TEXT PRIMARY KEY,
        username      TEXT NOT NULL UNIQUE COLLATE NOCASE,
        password_hash TEXT NOT NULL,
        language      TEXT NOT NULL DEFAULT 'es',
        active        INTEGER NOT NULL DEFAULT 1,
        created_at    INTEGER NOT NULL,
        last_login_at INTEGER
    );
    CREATE TABLE sessions (
        token_hash TEXT PRIMARY KEY,
        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        created_at INTEGER NOT NULL,
        expires_at INTEGER NOT NULL,
        client     TEXT NOT NULL DEFAULT ''
    );
    CREATE INDEX sessions_user ON sessions(user_id);
    CREATE TABLE roles (
        id          TEXT PRIMARY KEY,
        name        TEXT NOT NULL UNIQUE COLLATE NOCASE,
        builtin     INTEGER NOT NULL DEFAULT 0,
        permissions TEXT NOT NULL
    );
    CREATE TABLE role_assignments (
        user_id   TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        role_id   TEXT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
        server_id TEXT NOT NULL DEFAULT '',
        PRIMARY KEY (user_id, role_id, server_id)
    );
    CREATE TABLE audit_log (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        at        INTEGER NOT NULL,
        user_id   TEXT,
        username  TEXT NOT NULL,
        action    TEXT NOT NULL,
        server_id TEXT,
        detail    TEXT NOT NULL DEFAULT ''
    );
    CREATE INDEX audit_at ON audit_log(at);
    CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    ",
    // 2: servers; `desired` is 1 while the map should be running
    "
    CREATE TABLE servers (
        id         TEXT PRIMARY KEY,
        config     TEXT NOT NULL,
        desired    INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL
    );
    ",
    // 3: backups and scheduled tasks
    "
    CREATE TABLE backups (
        id         TEXT PRIMARY KEY,
        server_id  TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        reason     TEXT NOT NULL,
        size       INTEGER NOT NULL,
        sha256     TEXT NOT NULL,
        map        TEXT NOT NULL,
        build      TEXT,
        note       TEXT NOT NULL DEFAULT ''
    );
    CREATE INDEX backups_server ON backups(server_id, created_at);
    CREATE TABLE tasks (
        id          TEXT PRIMARY KEY,
        server_id   TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        action      TEXT NOT NULL,
        schedule    TEXT NOT NULL,
        timezone    TEXT NOT NULL,
        enabled     INTEGER NOT NULL DEFAULT 1,
        created_at  INTEGER NOT NULL,
        next_at     INTEGER,
        last_at     INTEGER,
        last_status TEXT,
        last_error  TEXT
    );
    ",
    // 4: clusters
    "
    CREATE TABLE clusters (
        id         TEXT PRIMARY KEY,
        name       TEXT NOT NULL,
        created_at INTEGER NOT NULL
    );
    ",
    // 5: what is known about each mod
    "
    CREATE TABLE mods (
        id   INTEGER PRIMARY KEY,
        data TEXT NOT NULL
    );
    ",
    // 6: events; `active` is 1 while its multipliers are in the configuration
    "
    CREATE TABLE events (
        id        TEXT PRIMARY KEY,
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        data      TEXT NOT NULL,
        active    INTEGER NOT NULL DEFAULT 0
    );
    ",
    // 7: who has played in each server; `played` is in seconds
    "
    CREATE TABLE players (
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        player_id TEXT NOT NULL,
        name      TEXT NOT NULL,
        first_at  INTEGER NOT NULL,
        last_at   INTEGER NOT NULL,
        played    INTEGER NOT NULL,
        visits    INTEGER NOT NULL,
        PRIMARY KEY (server_id, player_id)
    );
    CREATE INDEX players_id ON players(player_id, last_at);
    ",
    // 8: use over time, one row each minute
    "
    CREATE TABLE usage (
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        at        INTEGER NOT NULL,
        cpu       REAL NOT NULL,
        memory    INTEGER NOT NULL,
        players   INTEGER NOT NULL,
        PRIMARY KEY (server_id, at)
    ) WITHOUT ROWID;
    ",
    // 9: other places for the backups
    "
    CREATE TABLE targets (
        id         TEXT PRIMARY KEY,
        name       TEXT NOT NULL,
        place      TEXT NOT NULL, -- encrypted
        enabled    INTEGER NOT NULL,
        keep       INTEGER NOT NULL,
        last_at    INTEGER,
        last_error TEXT
    );
    -- What each place holds. An empty server is a copy of the panel. They
    -- outlive the backup here: that is what they are for.
    CREATE TABLE copies (
        target_id  TEXT NOT NULL REFERENCES targets(id) ON DELETE CASCADE,
        backup_id  TEXT NOT NULL,
        server_id  TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        reason     TEXT NOT NULL,
        size       INTEGER NOT NULL,
        sha256     TEXT NOT NULL,
        map        TEXT NOT NULL,
        build      TEXT,
        note       TEXT NOT NULL,
        key        TEXT NOT NULL,
        PRIMARY KEY (target_id, backup_id)
    );
    CREATE INDEX copies_server ON copies(server_id);
    ",
    // 10: a second step to sign in
    "
    ALTER TABLE users ADD COLUMN totp_secret TEXT; -- encrypted
    ALTER TABLE users ADD COLUMN totp_active INTEGER NOT NULL DEFAULT 0;
    -- The last period used: each code works once.
    ALTER TABLE users ADD COLUMN totp_step INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE users ADD COLUMN recovery TEXT NOT NULL DEFAULT '[]'; -- hashes
    ",
    // 11: tribe log, and events that bring mods; `ran` says that the event has
    // been on at least once
    "
    CREATE TABLE tribe_log (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        at        INTEGER NOT NULL,
        tribe_id  TEXT NOT NULL,
        tribe     TEXT NOT NULL,
        day       INTEGER NOT NULL,
        clock     TEXT NOT NULL,
        kind      TEXT NOT NULL,
        text      TEXT NOT NULL,
        UNIQUE (server_id, at, tribe_id, clock, text)
    );
    ALTER TABLE events ADD COLUMN ran INTEGER NOT NULL DEFAULT 0;
    UPDATE events SET ran = active;
    ",
    // 12: settings of a server after each change, without its passwords
    "
    CREATE TABLE config_versions (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        at        INTEGER NOT NULL,
        author    TEXT,
        user      TEXT NOT NULL,
        game      TEXT NOT NULL
    );
    CREATE INDEX config_versions_server ON config_versions(server_id, id);
    ",
    // 13: settings to use in several servers
    "
    CREATE TABLE templates (
        id     TEXT PRIMARY KEY,
        name   TEXT NOT NULL,
        author TEXT NOT NULL,
        at     INTEGER NOT NULL,
        data   TEXT NOT NULL -- JSON
    );
    ",
    // 14: a notice that did not exist when the others were chosen
    "
    UPDATE settings SET value = json_insert(value, '$.events[#]', 'disk') WHERE key = 'discord';
    ",
    // 15: the chat of the game
    "
    CREATE TABLE chat (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        at        INTEGER NOT NULL,
        player    TEXT, -- nobody: the server itself
        character TEXT,
        user      TEXT, -- who wrote it from the panel
        text      TEXT NOT NULL,
        asked     INTEGER NOT NULL -- by RCON, not from the log
    );
    CREATE INDEX chat_server ON chat(server_id, id);
    CREATE INDEX chat_at ON chat(server_id, at);
    ",
    "
    CREATE TABLE census (
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        map       TEXT NOT NULL,
        saved_at  INTEGER NOT NULL,
        wild      TEXT NOT NULL, -- how many of each class, in JSON
        PRIMARY KEY (server_id, map, saved_at)
    );
    ",
    "
    CREATE TABLE welcome (
        server_id TEXT PRIMARY KEY REFERENCES servers(id) ON DELETE CASCADE,
        settings  TEXT NOT NULL
    );
    ALTER TABLE players ADD COLUMN greeted_at INTEGER;
    ",
    "ALTER TABLE usage ADD COLUMN fps INTEGER;",
    // What it was last started with, in JSON.
    "ALTER TABLE servers ADD COLUMN loaded TEXT;",
    // Settings of what a server does on its own, in JSON, one row for each thing.
    "
    CREATE TABLE features (
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        name      TEXT NOT NULL,
        settings  TEXT NOT NULL,
        PRIMARY KEY (server_id, name)
    );
    ",
    // Seconds each player played each day (UTC), for the summaries.
    "
    CREATE TABLE play (
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        player_id TEXT NOT NULL,
        day       INTEGER NOT NULL,
        seconds   INTEGER NOT NULL,
        PRIMARY KEY (server_id, player_id, day)
    ) WITHOUT ROWID;
    ",
    // Links to make an account, with the roles it will have in JSON.
    "
    CREATE TABLE invitations (
        id         TEXT PRIMARY KEY,
        token_hash TEXT NOT NULL UNIQUE,
        created_by TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        roles      TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        expires_at INTEGER NOT NULL
    );
    ",
];

#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        // Password hashes are nobody else's business. SQLite gives its other
        // files the same mode.
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let file = std::fs::OpenOptions::new().append(true).create(true).mode(0o600).open(path)?;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        drop(file);
        Self::prepare(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
        let done: usize = conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
        for (index, sql) in MIGRATIONS.iter().enumerate().skip(done) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", index as i64 + 1)?;
            tx.commit()?;
        }
        Ok(Self(Arc::new(Mutex::new(conn))))
    }

    /// Run a short query. Everything here is local and small, so it is fine to
    /// hold the lock without leaving the async thread.
    pub fn with<T>(&self, run: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> Result<T> {
        Ok(run(&mut self.0.lock())?)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        self.with(|c| c.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional())
    }

    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<()> {
        self.with(|c| match value {
            Some(value) => c.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            ),
            None => c.execute("DELETE FROM settings WHERE key = ?1", [key]),
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_run_once_and_survive_reopening() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("arkel.db");
        Db::open(&path).unwrap().set_setting("a", Some("1")).unwrap();
        let db = Db::open(&path).unwrap();
        assert_eq!(db.setting("a").unwrap().as_deref(), Some("1"));
        db.set_setting("a", None).unwrap();
        assert_eq!(db.setting("a").unwrap(), None);
    }
}
