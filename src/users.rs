//! Managing accounts and roles. Whoever manages users can never hand out
//! more than they have, nor touch somebody who has more.

use crate::{
    app::App,
    auth::{self, ADMIN_ROLE, PERMISSIONS, User},
    crypto,
    error::{Error, Result},
    servers,
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assignment {
    pub role: String,
    /// `None` for everything.
    pub server: Option<String>,
}

#[derive(Serialize)]
pub struct Account {
    pub id: String,
    pub username: String,
    pub active: bool,
    pub created_at: i64,
    pub last_login_at: Option<i64>,
    /// Whether signing in needs a code from their phone.
    pub two_factor: bool,
    pub roles: Vec<Assignment>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub permissions: BTreeSet<String>,
}

fn is_scoped(permission: &str) -> bool {
    PERMISSIONS.iter().any(|(name, scoped)| *name == permission && *scoped)
}

fn too_much() -> Error {
    Error::new(
        axum::http::StatusCode::FORBIDDEN,
        "more_than_you",
        "You cannot give or change permissions that you do not have",
    )
}

// ------------------------------------------------------------------- Roles

fn read_role(row: &Row) -> rusqlite::Result<Role> {
    let json: String = row.get(3)?;
    Ok(Role {
        id: row.get(0)?,
        name: row.get(1)?,
        builtin: row.get(2)?,
        permissions: serde_json::from_str(&json).unwrap_or_default(),
    })
}

pub fn roles(app: &App) -> Result<Vec<Role>> {
    app.db.with(|c| {
        let mut query = c.prepare("SELECT id, name, builtin, permissions FROM roles ORDER BY builtin DESC, rowid")?;
        query.query_map([], read_role)?.collect()
    })
}

pub fn role(app: &App, id: &str) -> Result<Role> {
    roles(app)?.into_iter().find(|role| role.id == id).ok_or_else(|| Error::not_found("Role"))
}

#[derive(Deserialize)]
pub struct NewRole {
    pub name: String,
    pub permissions: BTreeSet<String>,
}

fn check_role(app: &App, actor: &User, new: &mut NewRole, id: &str) -> Result<()> {
    new.name = new.name.trim().to_owned();
    if new.name.is_empty() || new.name.chars().count() > 40 || new.name.chars().any(char::is_control) {
        return Err(Error::invalid("bad_name", "The name needs 1 to 40 characters"));
    }
    if roles(app)?.iter().any(|role| role.id != id && role.name.to_lowercase() == new.name.to_lowercase()) {
        return Err(Error::conflict("name_taken", "Another one already has that name"));
    }
    if new.permissions.iter().any(|name| !PERMISSIONS.iter().any(|(known, _)| known == name)) {
        return Err(Error::invalid("bad_permission", "Unknown permission"));
    }
    // Everything about a server starts by seeing it.
    if new.permissions.iter().any(|name| is_scoped(name)) {
        new.permissions.insert("servers.view".into());
    }
    if new.permissions.is_subset(&actor.global) { Ok(()) } else { Err(too_much()) }
}

pub fn create_role(app: &App, actor: &User, mut new: NewRole) -> Result<Role> {
    check_role(app, actor, &mut new, "")?;
    let id = crypto::new_id();
    let json = serde_json::to_string(&new.permissions)?;
    app.db.with(|c| {
        c.execute(
            "INSERT INTO roles (id, name, builtin, permissions) VALUES (?1, ?2, 0, ?3)",
            params![id, new.name, json],
        )
    })?;
    role(app, &id)
}

pub fn edit_role(app: &App, actor: &User, id: &str, mut new: NewRole) -> Result<Role> {
    let old = role(app, id)?;
    if id == ADMIN_ROLE {
        return Err(Error::conflict("fixed_role", "The administrator role cannot be changed"));
    }
    if old.builtin {
        // The interface translates its name.
        new.name.clone_from(&old.name);
    }
    if !old.permissions.is_subset(&actor.global) {
        return Err(too_much());
    }
    check_role(app, actor, &mut new, id)?;
    let json = serde_json::to_string(&new.permissions)?;
    app.db.with(|c| {
        c.execute("UPDATE roles SET name = ?2, permissions = ?3 WHERE id = ?1", params![id, new.name, json])
    })?;
    role(app, id)
}

pub fn delete_role(app: &App, actor: &User, id: &str) -> Result<Role> {
    let old = role(app, id)?;
    if old.builtin {
        return Err(Error::conflict("fixed_role", "This role cannot be deleted"));
    }
    if !old.permissions.is_subset(&actor.global) {
        return Err(too_much());
    }
    app.db.with(|c| c.execute("DELETE FROM roles WHERE id = ?1", [id]))?;
    Ok(old)
}

// ------------------------------------------------------------------- Users

pub fn list(app: &App) -> Result<Vec<Account>> {
    app.db.with(|c| {
        let mut query = c.prepare(
            "SELECT id, username, active, created_at, last_login_at, totp_active FROM users ORDER BY username",
        )?;
        let mut accounts = query
            .query_map([], |row| {
                Ok(Account {
                    id: row.get(0)?,
                    username: row.get(1)?,
                    active: row.get(2)?,
                    created_at: row.get(3)?,
                    last_login_at: row.get(4)?,
                    two_factor: row.get(5)?,
                    roles: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut query =
            c.prepare("SELECT role_id, server_id FROM role_assignments WHERE user_id = ?1 ORDER BY rowid")?;
        for account in &mut accounts {
            let rows = query.query_map([&account.id], |row| {
                let server: String = row.get(1)?;
                Ok(Assignment { role: row.get(0)?, server: (!server.is_empty()).then_some(server) })
            })?;
            account.roles = rows.collect::<rusqlite::Result<_>>()?;
        }
        Ok(accounts)
    })
}

pub fn get(app: &App, id: &str) -> Result<Account> {
    list(app)?.into_iter().find(|account| account.id == id).ok_or_else(|| Error::not_found("User"))
}

/// Whether the actor has everything these roles give, where they give it.
fn covers(app: &App, actor: &User, assignments: &[Assignment]) -> Result<bool> {
    let roles = roles(app)?;
    for assignment in assignments {
        let Some(role) = roles.iter().find(|role| role.id == assignment.role) else {
            return Err(Error::not_found("Role"));
        };
        let enough = match &assignment.server {
            None => role.permissions.is_subset(&actor.global),
            // What is not about servers has no effect there.
            Some(server) => role.permissions.iter().all(|name| !is_scoped(name) || actor.can(name, server)),
        };
        if !enough {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) fn check_roles(app: &App, actor: &User, assignments: &[Assignment]) -> Result<()> {
    for assignment in assignments {
        if let Some(server) = &assignment.server {
            servers::get(app, server)?;
            if assignment.role == ADMIN_ROLE {
                return Err(Error::invalid("bad_role", "The administrator role is for the whole panel"));
            }
        }
    }
    if covers(app, actor, assignments)? { Ok(()) } else { Err(too_much()) }
}

fn set_roles(c: &Connection, id: &str, assignments: &[Assignment]) -> rusqlite::Result<()> {
    c.execute("DELETE FROM role_assignments WHERE user_id = ?1", [id])?;
    for Assignment { role, server } in assignments {
        c.execute(
            "INSERT INTO role_assignments VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
            params![id, role, server.as_deref().unwrap_or("")],
        )?;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct NewUser {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub language: Option<String>,
    pub roles: Vec<Assignment>,
}

pub async fn create(app: &App, actor: &User, new: NewUser) -> Result<Account> {
    auth::check_username(&new.username)?;
    auth::check_password(&new.password)?;
    check_roles(app, actor, &new.roles)?;
    let language = new.language.filter(|language| matches!(language.as_str(), "es" | "en"));
    let language = language.as_deref().unwrap_or(&actor.language);
    let hash = auth::hash_password(new.password).await?;
    let roles: Vec<_> =
        new.roles.into_iter().map(|assignment| (assignment.role, assignment.server.unwrap_or_default())).collect();
    let id = auth::create_user(&app.db, &new.username, &hash, language, &roles)?;
    get(app, &id)
}

#[derive(Default, Deserialize)]
pub struct Change {
    pub username: Option<String>,
    pub password: Option<String>,
    pub active: Option<bool>,
    /// Only `false`: for whoever lost their phone.
    pub two_factor: Option<bool>,
    pub roles: Option<Vec<Assignment>>,
}

/// Change something, unless it would leave the panel without anybody able to
/// manage it.
fn keeping_an_admin(app: &App, change: impl FnOnce(&Connection) -> rusqlite::Result<()>) -> Result<()> {
    let kept = app.db.with(|c| {
        let tx = c.transaction()?;
        change(&tx)?;
        let admin: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM users u JOIN role_assignments a ON a.user_id = u.id
                 WHERE u.active = 1 AND a.role_id = ?1 AND a.server_id = '' LIMIT 1",
                [ADMIN_ROLE],
                |row| row.get(0),
            )
            .optional()?;
        if admin.is_some() {
            tx.commit()?;
        }
        Ok(admin.is_some())
    })?;
    if kept { Ok(()) } else { Err(Error::conflict("last_admin", "The panel needs an active administrator")) }
}

/// The account, if the actor may change it.
fn reach(app: &App, actor: &User, id: &str) -> Result<Account> {
    let account = get(app, id)?;
    if covers(app, actor, &account.roles)? { Ok(account) } else { Err(too_much()) }
}

pub async fn edit(app: &App, actor: &User, id: &str, change: Change) -> Result<Account> {
    let account = reach(app, actor, id)?;
    let own = id == actor.id;
    if own && (change.active == Some(false) || change.password.is_some() || change.two_factor.is_some()) {
        return Err(Error::conflict("yourself", "Use your own account page for that"));
    }
    if let Some(name) = &change.username {
        auth::check_username(name)?;
        let taken = |other: &Account| other.id != id && other.username.eq_ignore_ascii_case(name);
        if list(app)?.iter().any(taken) {
            return Err(Error::conflict("username_taken", "That user name already exists"));
        }
    }
    if let Some(roles) = change.roles.as_ref().filter(|roles| **roles != account.roles) {
        check_roles(app, actor, roles)?;
    }
    let hash = match change.password {
        Some(password) => {
            auth::check_password(&password)?;
            Some(auth::hash_password(password).await?)
        }
        None => None,
    };
    keeping_an_admin(app, |c| {
        if let Some(name) = &change.username {
            c.execute("UPDATE users SET username = ?2 WHERE id = ?1", params![id, name])?;
        }
        if let Some(active) = change.active {
            c.execute("UPDATE users SET active = ?2 WHERE id = ?1", params![id, active])?;
        }
        if let Some(hash) = &hash {
            c.execute("UPDATE users SET password_hash = ?2 WHERE id = ?1", params![id, hash])?;
        }
        if let Some(roles) = &change.roles {
            set_roles(c, id, roles)?;
        }
        Ok(())
    })?;
    if change.two_factor == Some(false) {
        auth::stop_two_factor(&app.db, id)?;
    }
    if hash.is_some() || change.active == Some(false) {
        auth::close_sessions(&app.db, id, None)?;
    }
    get(app, id)
}

pub fn delete(app: &App, actor: &User, id: &str) -> Result<Account> {
    let account = reach(app, actor, id)?;
    if id == actor.id {
        return Err(Error::conflict("yourself", "You cannot delete your own account"));
    }
    keeping_an_admin(app, |c| c.execute("DELETE FROM users WHERE id = ?1", [id]).map(|_| ()))?;
    Ok(account)
}

// ------------------------------------------------------------------- Audit

const KEEP_DAYS: i64 = 365;
const PAGE: usize = 50;

#[derive(Serialize)]
pub struct Entry {
    pub id: i64,
    pub at: i64,
    pub username: String,
    pub action: String,
    pub server: Option<String>,
    pub detail: String,
}

#[derive(Default, Deserialize)]
pub struct Filter {
    /// Entries older than this one.
    pub before: Option<i64>,
    pub username: Option<String>,
    pub server: Option<String>,
    /// First part of the action: `server`, `backup`...
    pub group: Option<String>,
}

/// Newest first, a page at a time.
pub fn audit_log(app: &App, filter: &Filter) -> Result<Vec<Entry>> {
    app.db.with(|c| {
        let mut query = c.prepare(
            "SELECT id, at, username, action, server_id, detail FROM audit_log
             WHERE (?1 IS NULL OR id < ?1) AND (?2 IS NULL OR username = ?2 COLLATE NOCASE)
               AND (?3 IS NULL OR server_id = ?3)
               AND (?4 IS NULL OR substr(action, 1, length(?4) + 1) = ?4 || '.')
             ORDER BY id DESC LIMIT ?5",
        )?;
        let rows = query.query_map(
            params![filter.before, filter.username, filter.server, filter.group, PAGE as i64],
            |row| {
                Ok(Entry {
                    id: row.get(0)?,
                    at: row.get(1)?,
                    username: row.get(2)?,
                    action: row.get(3)?,
                    server: row.get(4)?,
                    detail: row.get(5)?,
                })
            },
        )?;
        rows.collect()
    })
}

/// Everybody who appears in the log, also those who are gone.
pub fn audit_people(app: &App) -> Result<Vec<String>> {
    app.db.with(|c| {
        let mut query = c.prepare("SELECT DISTINCT username FROM audit_log WHERE user_id IS NOT NULL ORDER BY 1")?;
        query.query_map([], |row| row.get(0))?.collect()
    })
}

pub fn trim_audit_log(app: &App, now: i64) -> Result<()> {
    app.db.with(|c| c.execute("DELETE FROM audit_log WHERE at < ?1", [now - KEEP_DAYS * 86400]))?;
    Ok(())
}
