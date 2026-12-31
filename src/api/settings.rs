//! Game settings, as a form and as files.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    catalog::IniFile,
    classes::{self, Classes},
    error::Result,
    extras::{self, Extra},
    mods,
    rules::{self, Rules},
    servers::{self, FileText},
    versions::{self, Version},
};
use axum::{
    Json, Router,
    extract::{Path, Query},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use std::collections::BTreeMap;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/servers/{id}/settings", get(read).patch(write))
        .route("/servers/{id}/settings/copy", post(copy))
        .route("/servers/{id}/rules", get(read_rules).patch(write_rules))
        .route("/servers/{id}/extras", get(read_extras).patch(write_extras))
        .route("/servers/{id}/classes", get(list_classes))
        .route("/servers/{id}/versions", get(list_versions))
        .route("/servers/{id}/versions/{version}/restore", post(restore))
        .route("/servers/{id}/files/{file}", get(read_file).put(write_file))
}

async fn read(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<BTreeMap<String, String>>> {
    authorize(&app, &user, "config.view", &id)?;
    Ok(Json(servers::read_files(&app, &id)?.settings()))
}

async fn write(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(changes): Body<BTreeMap<String, Option<String>>>,
) -> Result<Json<BTreeMap<String, String>>> {
    authorize(&app, &user, "config.edit", &id)?;
    servers::change_settings(&app, &id, &changes)?;
    versions::sign(&app, &id, &user)?;
    let detail: Vec<String> =
        changes.iter().map(|(key, value)| format!("{key}={}", value.as_deref().unwrap_or(""))).collect();
    audit(&app.db, Some(&user), "config.edit", Some(&id), &detail.join(", "));
    Ok(Json(servers::read_files(&app, &id)?.settings()))
}

async fn read_rules(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Rules>> {
    authorize(&app, &user, "config.view", &id)?;
    Ok(Json(rules::read(&servers::read_files(&app, &id)?)))
}

async fn write_rules(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(changes): Body<Rules>,
) -> Result<Json<Rules>> {
    authorize(&app, &user, "config.edit", &id)?;
    let rules = rules::change(&app, &id, &changes)?;
    versions::sign(&app, &id, &user)?;
    // The lines can be very long.
    let detail: Vec<String> = changes.iter().map(|(key, values)| format!("{key} ({})", values.len())).collect();
    audit(&app.db, Some(&user), "config.edit", Some(&id), &detail.join(", "));
    Ok(Json(rules))
}

async fn read_extras(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Vec<Extra>>> {
    authorize(&app, &user, "config.view", &id)?;
    Ok(Json(extras::read(&servers::read_files(&app, &id)?)))
}

async fn write_extras(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(changes): Body<Vec<Extra>>,
) -> Result<Json<Vec<Extra>>> {
    authorize(&app, &user, "config.edit", &id)?;
    let extras = extras::change(&app, &id, &changes)?;
    versions::sign(&app, &id, &user)?;
    let detail: Vec<String> =
        changes.iter().map(|change| format!("{}={}", change.key, change.value.as_deref().unwrap_or(""))).collect();
    audit(&app.db, Some(&user), "config.edit", Some(&id), &detail.join(", "));
    Ok(Json(extras))
}

async fn list_versions(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Vec<Version>>> {
    authorize(&app, &user, "config.view", &id)?;
    Ok(Json(versions::list(&app, &id)?))
}

async fn restore(app: Shared, user: User, Path((id, version)): Path<(String, i64)>) -> Result<StatusCode> {
    authorize(&app, &user, "config.edit", &id)?;
    versions::restore(&app, &id, version)?;
    versions::sign(&app, &id, &user)?;
    audit(&app.db, Some(&user), "config.restore", Some(&id), "");
    Ok(StatusCode::NO_CONTENT)
}

/// Everything there is in the game this server has, to choose from.
async fn list_classes(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Classes>> {
    authorize(&app, &user, "config.view", &id)?;
    let app = App::clone(&app);
    let classes = tokio::task::spawn_blocking(move || classes::all(&app, &id)).await;
    Ok(Json(classes.map_err(|error| crate::error::Error::from(std::io::Error::other(error)))??))
}

#[derive(Deserialize)]
struct Targets {
    to: Vec<String>,
    /// The list of mods too.
    #[serde(default)]
    mods: bool,
}

/// Leave other servers with the same settings as this one.
async fn copy(app: Shared, user: User, Path(id): Path<String>, Body(body): Body<Targets>) -> Result<StatusCode> {
    let source = authorize(&app, &user, "config.view", &id)?;
    // All or nothing: check everything first.
    for to in &body.to {
        authorize(&app, &user, "config.edit", to)?;
        if body.mods {
            user.require_on("mods.edit", to)?;
        }
    }
    for to in body.to.iter().filter(|to| **to != id) {
        servers::copy_settings(&app, &id, to)?;
        versions::sign(&app, to, &user)?;
        if body.mods {
            mods::set(&app, to, source.config.mods.clone()).await?;
        }
        audit(&app.db, Some(&user), "config.copy", Some(to), &source.config.name);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Source {
    /// Read the copy the game is using instead of the panel's.
    #[serde(default)]
    live: bool,
}

async fn read_file(
    app: Shared,
    user: User,
    Path((id, file)): Path<(String, IniFile)>,
    Query(source): Query<Source>,
) -> Result<Json<FileText>> {
    authorize(&app, &user, "config.view", &id)?;
    let text = if source.live { servers::read_live_file } else { servers::read_file };
    Ok(Json(text(&app, &id, file)?))
}

#[derive(Deserialize)]
struct NewFile {
    content: String,
    revision: String,
}

async fn write_file(
    app: Shared,
    user: User,
    Path((id, file)): Path<(String, IniFile)>,
    Body(new): Body<NewFile>,
) -> Result<Json<FileText>> {
    authorize(&app, &user, "config.edit", &id)?;
    servers::write_file(&app, &id, file, &new.content, &new.revision)?;
    versions::sign(&app, &id, &user)?;
    audit(&app.db, Some(&user), "config.edit_file", Some(&id), file.name());
    Ok(Json(servers::read_file(&app, &id, file)?))
}
