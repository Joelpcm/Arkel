//! Game settings, as a form and as files.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    catalog::IniFile,
    error::Result,
    servers::{self, FileText},
};
use axum::{
    Json, Router,
    extract::{Path, Query},
    routing::get,
};
use serde::Deserialize;
use std::collections::BTreeMap;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/servers/{id}/settings", get(read).patch(write))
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
    let detail: Vec<String> =
        changes.iter().map(|(key, value)| format!("{key}={}", value.as_deref().unwrap_or(""))).collect();
    audit(&app.db, Some(&user), "config.edit", Some(&id), &detail.join(", "));
    Ok(Json(servers::read_files(&app, &id)?.settings()))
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
    audit(&app.db, Some(&user), "config.edit_file", Some(&id), file.name());
    Ok(Json(servers::read_file(&app, &id, file)?))
}
