//! Events of each server, and what the panel does on its own to keep it healthy.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    care,
    error::Result,
    events::{self, GameEvent, NewEvent},
    mods,
};
use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    routing::{get, put},
};
use serde::Serialize;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/servers/{id}/events", get(list).post(create))
        .route("/servers/{id}/events/{event}", put(update).delete(remove))
        .route("/servers/{id}/care", get(read_care).put(save_care))
}

async fn read_care(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<care::Settings>> {
    authorize(&app, &user, "tasks.view", &id)?;
    Ok(Json(care::read(&app, &id)?))
}

/// The panel will restart the map on its own.
async fn save_care(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(body): Body<care::Settings>,
) -> Result<Json<care::Settings>> {
    authorize(&app, &user, "tasks.edit", &id)?;
    user.require_on("servers.power", &id)?;
    let saved = care::save(&app, &id, body)?;
    let on: Vec<_> = [(saved.idle, "idle"), (saved.memory, "memory"), (saved.slow, "slow")]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect();
    audit(&app.db, Some(&user), "server.care", Some(&id), &on.join(", "));
    Ok(Json(saved))
}

#[derive(Serialize)]
struct Listed {
    #[serde(flatten)]
    event: GameEvent,
    /// In the same order as the mods; the number of the unknown ones.
    mod_names: Vec<String>,
}

/// An event changes the settings and restarts the map.
fn allowed(app: &App, user: &User, id: &str) -> Result<()> {
    authorize(app, user, "tasks.edit", id)?;
    user.require_on("config.edit", id)?;
    user.require_on("servers.power", id)
}

async fn list(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Vec<Listed>>> {
    authorize(&app, &user, "tasks.view", &id)?;
    let named = |event: GameEvent| Listed { mod_names: mods::names(&app, &event.new.mods), event };
    Ok(Json(events::list(&app, &id)?.into_iter().map(named).collect()))
}

async fn create(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(new): Body<NewEvent>,
) -> Result<(StatusCode, Json<GameEvent>)> {
    allowed(&app, &user, &id)?;
    if !new.mods.is_empty() {
        user.require_on("mods.edit", &id)?;
    }
    let event = events::create(&app, &id, new)?;
    audit(&app.db, Some(&user), "event.create", Some(&id), &event.new.name);
    Ok((StatusCode::CREATED, Json(event)))
}

async fn update(
    app: Shared,
    user: User,
    Path((id, event)): Path<(String, String)>,
    Body(new): Body<NewEvent>,
) -> Result<Json<GameEvent>> {
    allowed(&app, &user, &id)?;
    if new.mods != events::get(&app, &id, &event)?.new.mods {
        user.require_on("mods.edit", &id)?;
    }
    let event = events::update(&app, &id, &event, new)?;
    audit(&app.db, Some(&user), "event.edit", Some(&id), &event.new.name);
    Ok(Json(event))
}

async fn remove(app: Shared, user: User, Path((id, event)): Path<(String, String)>) -> Result<StatusCode> {
    allowed(&app, &user, &id)?;
    let name = events::get(&app, &id, &event)?.new.name;
    events::delete(&app, &id, &event)?;
    audit(&app.db, Some(&user), "event.delete", Some(&id), &name);
    Ok(StatusCode::NO_CONTENT)
}
