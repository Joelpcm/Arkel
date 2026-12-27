//! Players of each server and its lists.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    census::{self, Detail, Summary},
    error::{Error, Result},
    people::{self, Roster},
    players::{self, List, Players},
    servers, summary,
    tribes::{self, Log, Search},
};
use axum::{
    Json, Router,
    extract::{Path, Query},
    routing::{get, put},
};
use serde::{Deserialize, Serialize};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/servers/{id}/players", get(show))
        .route("/servers/{id}/players/{player}", put(change))
        .route("/servers/{id}/roster", get(roster))
        .route("/servers/{id}/summary", get(summary))
        .route("/servers/{id}/tribe-log", get(tribe_log))
        .route("/servers/{id}/census", get(census))
        .route("/servers/{id}/census/{class}", get(species))
}

async fn show(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Players>> {
    authorize(&app, &user, "servers.view", &id)?;
    Ok(Json(players::all(&app, &id)?))
}

#[derive(Deserialize)]
struct Days {
    days: Option<i64>,
}

async fn summary(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Query(days): Query<Days>,
) -> Result<Json<summary::Summary>> {
    authorize(&app, &user, "servers.view", &id)?;
    let days = days.days.unwrap_or(7);
    if !(1..=30).contains(&days) {
        return Err(Error::invalid("bad_days", "From 1 to 30 days"));
    }
    Ok(Json(summary::summary(&app, &id, days)?))
}

/// For the commands that ask for the number of a player or a tribe.
async fn roster(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Roster>> {
    authorize(&app, &user, "console.command", &id)?;
    let owned = app.0.clone();
    Ok(Json(tokio::task::spawn_blocking(move || people::roster(&owned, &id)).await??))
}

/// The console shows the same lines.
async fn tribe_log(app: Shared, user: User, Path(id): Path<String>, Query(search): Query<Search>) -> Result<Json<Log>> {
    authorize(&app, &user, "console.view", &id)?;
    Ok(Json(tribes::read(&app, &id, &search)?))
}

async fn census(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Option<Summary>>> {
    let server = authorize(&app, &user, "console.view", &id)?;
    Ok(Json(census::summary(&app, &server).await?))
}

async fn species(app: Shared, user: User, Path((id, class)): Path<(String, String)>) -> Result<Json<Detail>> {
    let server = authorize(&app, &user, "console.view", &id)?;
    let bases = user.can("console.command", &id);
    Ok(Json(census::detail(&app, &server, &class, bases).await?))
}

#[derive(Deserialize)]
struct Change {
    list: List,
    on: bool,
    /// In every server this user can do it on.
    #[serde(default)]
    everywhere: bool,
}

#[derive(Serialize)]
struct Changed {
    /// Names of the servers where it could not be done.
    failed: Vec<String>,
}

async fn change(
    app: Shared,
    user: User,
    Path((id, player)): Path<(String, String)>,
    Body(body): Body<Change>,
) -> Result<Json<Changed>> {
    // An admin of the game can do more than the console of the panel.
    let permission = if body.list == List::Admins { "servers.edit" } else { "console.command" };
    let server = authorize(&app, &user, permission, &id)?;
    let action = match (body.list, body.on) {
        (List::Banned, true) => "player.ban",
        (List::Banned, false) => "player.unban",
        (List::Allowed, true) => "player.allow",
        (List::Allowed, false) => "player.disallow",
        (List::Admins, true) => "player.admin",
        (List::Admins, false) => "player.unadmin",
    };
    players::set(&app, &server, body.list, &player, body.on).await?;
    audit(&app.db, Some(&user), action, Some(&id), &player);
    let mut failed = Vec::new();
    if body.everywhere {
        for other in servers::list(&app)?.into_iter().filter(|other| other.id != id) {
            if user.require_on(permission, &other.id).is_err() {
                continue;
            }
            match players::set(&app, &other, body.list, &player, body.on).await {
                Ok(()) => audit(&app.db, Some(&user), action, Some(&other.id), &player),
                Err(error) => {
                    tracing::warn!(server = other.id, "player list: {error}");
                    failed.push(other.config.name);
                }
            }
        }
    }
    Ok(Json(Changed { failed }))
}
