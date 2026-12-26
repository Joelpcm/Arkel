//! Mods of each server and the CurseForge search.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    error::{Error, Result},
    mods::{self, Entry, Found},
};
use axum::{
    Json, Router,
    extract::{Path, Query},
    routing::get,
};
use serde::{Deserialize, Serialize};

pub fn routes() -> Router<App> {
    Router::new().route("/servers/{id}/mods", get(list).put(set)).route("/mods/search", get(search))
}

#[derive(Serialize)]
struct Mods {
    mods: Vec<Entry>,
    /// Whether the search works: it needs a key.
    search: bool,
}

async fn list(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Mods>> {
    let server = authorize(&app, &user, "servers.view", &id)?;
    Ok(Json(Mods { mods: mods::list(&app, &server)?, search: mods::configured(&app)? }))
}

#[derive(Deserialize)]
struct NewMods {
    mods: Vec<u64>,
}

async fn set(app: Shared, user: User, Path(id): Path<String>, Body(new): Body<NewMods>) -> Result<Json<Mods>> {
    authorize(&app, &user, "mods.edit", &id)?;
    let server = mods::set(&app, &id, new.mods).await?;
    let list = mods::list(&app, &server)?;
    audit(&app.db, Some(&user), "mods.edit", Some(&id), &mods::names(&app, &server.config.mods).join(", "));
    Ok(Json(Mods { mods: list, search: mods::configured(&app)? }))
}

#[derive(Deserialize)]
struct Words {
    #[serde(default)]
    q: String,
    #[serde(default)]
    page: u64,
}

async fn search(app: Shared, user: User, Query(words): Query<Words>) -> Result<Json<Found>> {
    let somewhere = user.global.contains("mods.edit")
        || user.global.contains("servers.create")
        || user.servers.values().any(|names| names.contains("mods.edit") || names.contains("servers.edit"));
    if !somewhere {
        return Err(Error::forbidden());
    }
    Ok(Json(mods::search(&app, &words.q, words.page).await?))
}
