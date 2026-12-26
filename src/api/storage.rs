//! Other places for the backups, and copies of the panel itself.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    copies::{self, Edit, View},
    error::{Error, Result},
    ops, panel_backup, place,
};
use axum::{
    Json, Router,
    extract::Path,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/places", get(show).post(create))
        .route("/places/{id}", put(edit).delete(remove))
        .route("/panel-backup", get(download).post(make))
        .route("/panel-backup/password", put(set_password))
        .route("/servers/{id}/backups/{backup}/fetch", post(fetch))
}

#[derive(Serialize)]
struct Folder {
    /// Somebody set it up on the machine and it is there.
    available: bool,
    same_disk: bool,
}

#[derive(Serialize)]
struct Panel {
    /// When the last copy was made.
    at: Option<i64>,
    /// Whether there is a recovery password.
    password: bool,
}

#[derive(Serialize)]
struct Storage {
    places: Vec<View>,
    folder: Folder,
    panel: Panel,
}

async fn show(app: Shared, user: User) -> Result<Json<Storage>> {
    user.require("settings.manage")?;
    Ok(Json(Storage {
        places: copies::views(&app)?,
        folder: Folder { available: place::folder(&app).is_ok(), same_disk: place::same_disk(&app) },
        panel: Panel { at: panel_backup::newest(&app).map(|(_, at)| at), password: panel_backup::has_password(&app)? },
    }))
}

async fn create(app: Shared, user: User, Body(new): Body<Edit>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    let name = new.name.clone();
    copies::save(&app, None, new).await?;
    audit(&app.db, Some(&user), "place.create", None, &name);
    Ok(StatusCode::CREATED)
}

async fn edit(app: Shared, user: User, Path(id): Path<String>, Body(change): Body<Edit>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    let name = change.name.clone();
    copies::save(&app, Some(&id), change).await?;
    audit(&app.db, Some(&user), "place.edit", None, &name);
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    let name = copies::forget(&app, &id)?;
    audit(&app.db, Some(&user), "place.delete", None, &name);
    Ok(StatusCode::NO_CONTENT)
}

async fn make(app: Shared, user: User) -> Result<StatusCode> {
    user.require("settings.manage")?;
    panel_backup::make(&app).await?;
    audit(&app.db, Some(&user), "panel.backup", None, "");
    Ok(StatusCode::NO_CONTENT)
}

/// Always encrypted: it holds every password and key.
async fn download(app: Shared, user: User) -> Result<Response> {
    user.require("settings.manage")?;
    let (id, at) = panel_backup::newest(&app).ok_or_else(|| Error::not_found("Backup"))?;
    let file = panel_backup::sealed(&app, &id)
        .await?
        .ok_or_else(|| Error::conflict("no_recovery_password", "Choose a recovery password first"))?;
    audit(&app.db, Some(&user), "panel.download", None, "");
    let day = chrono::DateTime::from_timestamp(at, 0).unwrap_or_default().format("%Y-%m-%d");
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename=\"panel_{day}.arkel\"")),
    ];
    Ok((headers, std::fs::read(file.path())?).into_response())
}

#[derive(Deserialize)]
struct Password {
    password: String,
}

async fn set_password(app: Shared, user: User, Body(new): Body<Password>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    panel_backup::set_password(&app, &new.password)?;
    // The copies already sent open with the old one: send a new one.
    panel_backup::make(&app).await?;
    audit(&app.db, Some(&user), "panel.password", None, "");
    Ok(StatusCode::NO_CONTENT)
}

/// Bring back a backup that is only in another place.
async fn fetch(
    app: Shared,
    user: User,
    Path((id, backup)): Path<(String, String)>,
) -> Result<(StatusCode, Json<ops::Operation>)> {
    authorize(&app, &user, "backups.restore", &id)?;
    let operation = copies::fetch(&app, &id, &backup)?;
    audit(&app.db, Some(&user), "backup.fetch", Some(&id), &backup);
    Ok((StatusCode::ACCEPTED, Json(operation)))
}
