//! Servers and the shared game installation.

use super::{Body, Shared};
use crate::{
    app::App,
    auth::{User, audit},
    catalog,
    error::Result,
    game, monitor, ops,
    servers::{self, Change, Copy, New, Passwords, Server, View},
    update,
    way::{self, Network},
};
use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/catalog", get(catalogue))
        .route("/game", get(game_status))
        .route("/game/install", post(install))
        .route("/game/check", post(check))
        .route("/game/update", post(update))
        .route("/game/verify", post(verify))
        .route("/operations/{id}/cancel", post(cancel))
        .route("/operations", get(operations))
        .route("/servers", get(list).post(create))
        .route("/servers/{id}", get(show).patch(change).delete(remove))
        .route("/servers/{id}/copy", post(copy))
        .route("/servers/{id}/router", post(check_router))
        .route("/network", get(network))
        .route("/servers/{id}/passwords", get(passwords).put(set_passwords))
        .route("/servers/{id}/start", post(start))
        .route("/servers/{id}/stop", post(stop))
        .route("/servers/{id}/restart", post(restart))
        .route("/servers/{id}/kill", post(kill))
}

/// The server, if this user has the permission on it.
pub fn authorize(app: &App, user: &User, permission: &str, id: &str) -> Result<Server> {
    user.require_on(permission, id)?;
    servers::get(app, id)
}

async fn catalogue(_: User) -> Json<Value> {
    Json(json!({ "maps": catalog::MAPS, "settings": *catalog::SETTINGS }))
}

async fn game_status(app: Shared, _: User) -> Result<Json<game::Game>> {
    Ok(Json(game::status(&app).await?))
}

async fn install(app: Shared, user: User) -> Result<(StatusCode, Json<ops::Operation>)> {
    user.require("game.update")?;
    audit(&app.db, Some(&user), "game.install", None, "");
    Ok((StatusCode::ACCEPTED, Json(game::start_install(&app)?)))
}

async fn check(app: Shared, user: User) -> Result<Json<game::Game>> {
    user.require("game.update")?;
    update::check(&app).await?;
    Ok(Json(game::status(&app).await?))
}

/// Minutes of warning for the players.
#[derive(Default, Deserialize)]
struct Warning {
    #[serde(default)]
    minutes: u32,
}

async fn update(app: Shared, user: User, Body(warning): Body<Warning>) -> Accepted {
    user.require("game.update")?;
    let operation = update::start(&app, warning.minutes)?;
    audit(&app.db, Some(&user), "game.update", None, "");
    Ok((StatusCode::ACCEPTED, Json(operation)))
}

/// Check every file of the game, closing and opening the maps.
async fn verify(app: Shared, user: User, Body(warning): Body<Warning>) -> Accepted {
    user.require("game.update")?;
    let operation = update::start_verify(&app, warning.minutes)?;
    audit(&app.db, Some(&user), "game.verify", None, "");
    Ok((StatusCode::ACCEPTED, Json(operation)))
}

async fn cancel(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    let operation = app.ops.get(&id)?;
    match (&operation.server, operation.kind) {
        (Some(server), kind) if !matches!(kind, "update" | "verify") => user.require_on("servers.power", server)?,
        _ => user.require("game.update")?,
    }
    app.ops.cancel(&id)?;
    audit(&app.db, Some(&user), "operation.cancel", operation.server.as_deref(), operation.kind);
    Ok(StatusCode::NO_CONTENT)
}

/// Operations of the shared game are visible to everybody.
pub fn visible(user: &User, server: Option<&str>) -> bool {
    server.is_none_or(|id| user.can("servers.view", id))
}

async fn operations(app: Shared, user: User) -> Json<Vec<ops::Operation>> {
    let mut list = app.ops.list();
    list.retain(|operation| visible(&user, operation.server.as_deref()));
    Json(list)
}

async fn list(app: Shared, user: User) -> Result<Json<Vec<View>>> {
    let servers = servers::list(&app)?;
    let seen = servers.iter().filter(|server| user.can("servers.view", &server.id));
    Ok(Json(seen.map(|server| servers::view(&app, server)).collect()))
}

/// The way of the players to each map this user sees.
async fn network(app: Shared, user: User) -> Result<Json<Network>> {
    let mut servers = servers::list(&app)?;
    servers.retain(|server| user.can("servers.view", &server.id));
    if servers.is_empty() {
        user.require("servers.create")?;
    }
    Ok(Json(way::network(&app, &servers).await?))
}

async fn check_router(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    authorize(&app, &user, "servers.power", &id)?;
    way::check(&app, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn create(app: Shared, user: User, Body(new): Body<New>) -> Result<(StatusCode, Json<View>)> {
    user.require("servers.create")?;
    if new.cluster.is_some() {
        user.require("clusters.edit")?;
    }
    let server = servers::create(&app, new)?;
    audit(&app.db, Some(&user), "server.create", Some(&server.id), &server.config.name);
    Ok((StatusCode::CREATED, Json(servers::view(&app, &server))))
}

/// Make a server like this one.
async fn copy(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(new): Body<Copy>,
) -> Result<(StatusCode, Json<View>)> {
    user.require("servers.create")?;
    // It takes the passwords along.
    let source = authorize(&app, &user, "config.edit", &id)?;
    if source.config.cluster.is_some() && !new.world {
        user.require("clusters.edit")?;
    }
    for (wanted, permission) in [(new.world, "backups.create"), (new.lists, "servers.edit"), (new.tasks, "tasks.edit")]
    {
        if wanted {
            user.require_on(permission, &id)?;
        }
    }
    let server = servers::copy(&app, &id, new)?;
    audit(&app.db, Some(&user), "server.copy", Some(&server.id), &source.config.name);
    Ok((StatusCode::CREATED, Json(servers::view(&app, &server))))
}

async fn show(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<View>> {
    let server = authorize(&app, &user, "servers.view", &id)?;
    Ok(Json(servers::view(&app, &server)))
}

async fn change(app: Shared, user: User, Path(id): Path<String>, Body(change): Body<Change>) -> Result<Json<View>> {
    authorize(&app, &user, "servers.edit", &id)?;
    let server = servers::change(&app, &id, change)?;
    audit(&app.db, Some(&user), "server.edit", Some(&id), &server.config.name);
    Ok(Json(servers::view(&app, &server)))
}

async fn remove(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    let server = authorize(&app, &user, "servers.delete", &id)?;
    servers::delete(&app, &id).await?;
    audit(&app.db, Some(&user), "server.delete", Some(&id), &server.config.name);
    Ok(StatusCode::NO_CONTENT)
}

async fn passwords(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Passwords>> {
    authorize(&app, &user, "config.edit", &id)?;
    audit(&app.db, Some(&user), "server.show_passwords", Some(&id), "");
    Ok(Json(servers::passwords(&app, &id)?))
}

#[derive(Deserialize)]
struct NewPasswords {
    admin: Option<String>,
    join: Option<String>,
}

async fn set_passwords(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(new): Body<NewPasswords>,
) -> Result<StatusCode> {
    authorize(&app, &user, "config.edit", &id)?;
    servers::set_passwords(&app, &id, new.admin.as_deref(), new.join.as_deref())?;
    audit(&app.db, Some(&user), "server.set_passwords", Some(&id), "");
    Ok(StatusCode::NO_CONTENT)
}

type Accepted = Result<(StatusCode, Json<ops::Operation>)>;

fn power(
    app: &App,
    user: &User,
    id: &str,
    action: &'static str,
    run: impl FnOnce() -> Result<ops::Operation>,
) -> Accepted {
    authorize(app, user, "servers.power", id)?;
    let operation = run()?;
    audit(&app.db, Some(user), action, Some(id), "");
    Ok((StatusCode::ACCEPTED, Json(operation)))
}

async fn start(app: Shared, user: User, Path(id): Path<String>) -> Accepted {
    power(&app, &user, &id, "server.start", || servers::start(&app, &id, "start"))
}

async fn stop(app: Shared, user: User, Path(id): Path<String>, warning: Option<Json<Warning>>) -> Accepted {
    power(&app, &user, &id, "server.stop", || servers::stop(&app, &id, warning.unwrap_or_default().minutes))
}

async fn restart(app: Shared, user: User, Path(id): Path<String>, warning: Option<Json<Warning>>) -> Accepted {
    power(&app, &user, &id, "server.restart", || servers::restart(&app, &id, warning.unwrap_or_default().minutes))
}

async fn kill(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    let server = authorize(&app, &user, "servers.power", &id)?;
    audit(&app.db, Some(&user), "server.kill", Some(&id), "");
    servers::kill(&app, &id).await?;
    monitor::look(&app, &server).await;
    Ok(StatusCode::NO_CONTENT)
}
