//! Events of each server.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    error::Result,
    events::{self, GameEvent, NewEvent},
};
use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    routing::{get, put},
};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/servers/{id}/events", get(list).post(create))
        .route("/servers/{id}/events/{event}", put(update).delete(remove))
}

/// An event changes the settings and restarts the map.
fn allowed(app: &App, user: &User, id: &str) -> Result<()> {
    authorize(app, user, "tasks.edit", id)?;
    user.require_on("config.edit", id)?;
    user.require_on("servers.power", id)
}

async fn list(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Vec<GameEvent>>> {
    authorize(&app, &user, "tasks.view", &id)?;
    Ok(Json(events::list(&app, &id)?))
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
