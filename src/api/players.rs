//! Players of each server and its lists.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    error::Result,
    players::{self, List, Players},
    servers,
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
        .route("/servers/{id}/tribe-log", get(tribe_log))
}

async fn show(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Players>> {
    authorize(&app, &user, "servers.view", &id)?;
    Ok(Json(players::all(&app, &id)?))
}

/// The console shows the same lines.
async fn tribe_log(app: Shared, user: User, Path(id): Path<String>, Query(search): Query<Search>) -> Result<Json<Log>> {
    authorize(&app, &user, "console.view", &id)?;
    Ok(Json(tribes::read(&app, &id, &search)?))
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
