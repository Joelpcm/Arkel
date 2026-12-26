//! Templates of settings, shared by everybody who changes a server.

use super::{Body, Shared};
use crate::{
    auth::{User, audit},
    error::{Error, Result},
    templates::{self, New, Template},
};
use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    routing::{delete, get},
};

pub fn routes() -> Router<crate::app::App> {
    Router::new().route("/templates", get(list).post(create)).route("/templates/{id}", delete(remove))
}

/// They belong to no server, so it is enough to change the settings of one.
fn allowed(user: &User) -> Result<()> {
    let name = "config.edit";
    let somewhere = user.global.contains(name) || user.servers.values().any(|names| names.contains(name));
    if somewhere { Ok(()) } else { Err(Error::forbidden()) }
}

async fn list(app: Shared, user: User) -> Result<Json<Vec<Template>>> {
    allowed(&user)?;
    Ok(Json(templates::list(&app)?))
}

async fn create(app: Shared, user: User, Body(new): Body<New>) -> Result<(StatusCode, Json<String>)> {
    allowed(&user)?;
    let name = new.name.trim().to_owned();
    let id = templates::create(&app, &user, new)?;
    audit(&app.db, Some(&user), "template.create", None, &name);
    Ok((StatusCode::CREATED, Json(id)))
}

async fn remove(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    allowed(&user)?;
    let name = templates::delete(&app, &user, &id)?;
    audit(&app.db, Some(&user), "template.delete", None, &name);
    Ok(StatusCode::NO_CONTENT)
}
