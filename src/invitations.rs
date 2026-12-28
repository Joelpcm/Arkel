//! Links with which somebody makes their own account, once, with the roles
//! that whoever invites them chose.

use crate::{
    app::App,
    auth::{self, User},
    crypto,
    db::now,
    error::{Error, Result},
    users::{self, Assignment},
};
use axum::http::StatusCode;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

const MOST_DAYS: i64 = 30;

#[derive(Serialize)]
pub struct Invitation {
    pub id: String,
    /// Who made it.
    pub by: String,
    pub roles: Vec<Assignment>,
    pub created_at: i64,
    pub expires_at: i64,
}

#[derive(Deserialize)]
pub struct New {
    pub roles: Vec<Assignment>,
    pub days: i64,
}

fn gone() -> Error {
    Error::new(StatusCode::NOT_FOUND, "bad_invitation", "This invitation was already used, has expired or was removed")
}

/// Those that can still be used, newest first.
pub fn list(app: &App) -> Result<Vec<Invitation>> {
    app.db.with(|c| {
        c.execute("DELETE FROM invitations WHERE expires_at <= ?1", [now()])?;
        let mut query = c.prepare(
            "SELECT i.id, u.username, i.roles, i.created_at, i.expires_at
             FROM invitations i JOIN users u ON u.id = i.created_by ORDER BY i.rowid DESC",
        )?;
        let rows = query.query_map([], |row| {
            Ok(Invitation {
                id: row.get(0)?,
                by: row.get(1)?,
                roles: serde_json::from_str(&row.get::<_, String>(2)?).unwrap_or_default(),
                created_at: row.get(3)?,
                expires_at: row.get(4)?,
            })
        })?;
        rows.collect()
    })
}

/// The secret part of the link. It is not kept: it can only be seen now.
pub fn create(app: &App, actor: &User, new: &New) -> Result<String> {
    if !(1..=MOST_DAYS).contains(&new.days) {
        return Err(Error::invalid("bad_setting", "That number is out of range"));
    }
    users::check_roles(app, actor, &new.roles)?;
    let token = crypto::new_token();
    let roles = serde_json::to_string(&new.roles)?;
    app.db.with(|c| {
        c.execute(
            "INSERT INTO invitations (id, token_hash, created_by, roles, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![crypto::new_id(), crypto::sha256_hex(&token), actor.id, roles, now(), now() + new.days * 86400],
        )
    })?;
    Ok(token)
}

pub fn delete(app: &App, id: &str) -> Result<()> {
    match app.db.with(|c| c.execute("DELETE FROM invitations WHERE id = ?1", [id]))? {
        0 => Err(Error::not_found("Invitation")),
        _ => Ok(()),
    }
}

/// What a link gives, and who made it.
fn find(app: &App, token: &str) -> Result<(User, Vec<Assignment>)> {
    let found: Option<(String, String)> = app.db.with(|c| {
        c.query_row(
            "SELECT created_by, roles FROM invitations WHERE token_hash = ?1 AND expires_at > ?2",
            params![crypto::sha256_hex(token), now()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
    })?;
    let (by, roles) = found.ok_or_else(gone)?;
    let by = auth::load_user(&app.db, &by)?.ok_or_else(gone)?;
    let roles: Vec<Assignment> = serde_json::from_str(&roles)?;
    // They may have lost those permissions since then, or a role may be gone.
    if by.require("users.manage").and_then(|()| users::check_roles(app, &by, &roles)).is_err() {
        return Err(gone());
    }
    Ok((by, roles))
}

/// Who invites, for whoever opens the link.
pub fn host(app: &App, token: &str) -> Result<String> {
    Ok(find(app, token)?.0.username)
}

#[derive(Deserialize)]
pub struct Answer {
    pub token: String,
    pub username: String,
    pub password: String,
    pub language: String,
}

/// Make the account. The link is worth nothing afterwards. Returns the id of
/// the account and who invited it.
pub async fn accept(app: &App, answer: Answer) -> Result<(String, String)> {
    find(app, &answer.token)?;
    auth::check_username(&answer.username)?;
    auth::check_password(&answer.password)?;
    let hash = auth::hash_password(answer.password).await?;
    // Again: hashing takes a while.
    let (by, roles) = find(app, &answer.token)?;
    let roles: Vec<_> = roles.into_iter().map(|one| (one.role, one.server.unwrap_or_default())).collect();
    let id = crypto::new_id();
    let (used, added) = app.db.with(|c| {
        let tx = c.transaction()?;
        let used = tx.execute("DELETE FROM invitations WHERE token_hash = ?1", [crypto::sha256_hex(&answer.token)])?;
        let added = used == 1 && auth::insert_user(&tx, &id, &answer.username, &hash, &answer.language, &roles)?;
        // With a name that is taken, the link is still good.
        if added {
            tx.commit()?;
        }
        Ok((used == 1, added))
    })?;
    match (used, added) {
        (false, _) => Err(gone()),
        (true, false) => Err(auth::name_taken()),
        _ => Ok((id, by.username)),
    }
}
