//! What each server has used over time.

use super::{Shared, servers::authorize};
use crate::{
    app::App,
    auth::User,
    error::Result,
    history::{self, History},
};
use axum::{
    Json, Router,
    extract::{Path, Query},
    routing::get,
};
use serde::Deserialize;

pub fn routes() -> Router<App> {
    Router::new().route("/servers/{id}/history", get(show))
}

#[derive(Deserialize)]
struct Range {
    #[serde(default = "day")]
    hours: i64,
}

fn day() -> i64 {
    24
}

async fn show(app: Shared, user: User, Path(id): Path<String>, Query(range): Query<Range>) -> Result<Json<History>> {
    authorize(&app, &user, "servers.view", &id)?;
    Ok(Json(history::read(&app, &id, range.hours)?))
}
