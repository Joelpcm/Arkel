//! Settings of the panel itself.

use super::{Body, Shared};
use crate::{
    app::App,
    auth::{User, audit},
    error::{Error, Result},
    notify, update,
};
use axum::{
    Json, Router,
    http::StatusCode,
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/settings", get(show))
        .route("/settings/updates", put(set_updates))
        .route("/settings/discord", put(set_discord))
        .route("/settings/discord/test", post(test_discord))
}

#[derive(Serialize)]
struct Discord {
    /// The address itself is never sent back.
    configured: bool,
    #[serde(flatten)]
    settings: notify::Settings,
}

#[derive(Serialize)]
struct Settings {
    updates: update::Settings,
    discord: Discord,
}

async fn show(app: Shared, user: User) -> Result<Json<Settings>> {
    user.require("settings.manage")?;
    let discord = Discord { configured: notify::configured(&app)?, settings: notify::settings(&app)? };
    Ok(Json(Settings { updates: update::settings(&app)?, discord }))
}

async fn set_updates(app: Shared, user: User, Body(new): Body<update::Settings>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    update::save(&app, &new)?;
    audit(&app.db, Some(&user), "settings.updates", None, "");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct NewDiscord {
    /// Missing: leave it as it is. Empty: remove it.
    webhook: Option<String>,
    #[serde(flatten)]
    settings: notify::Settings,
}

async fn set_discord(app: Shared, user: User, Body(new): Body<NewDiscord>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    if !matches!(new.settings.language.as_str(), "es" | "en") {
        return Err(Error::invalid("bad_language", "Unknown language"));
    }
    notify::save(&app, &new.settings, new.webhook.as_deref())?;
    audit(&app.db, Some(&user), "settings.discord", None, "");
    Ok(StatusCode::NO_CONTENT)
}

async fn test_discord(app: Shared, user: User) -> Result<StatusCode> {
    user.require("settings.manage")?;
    notify::test(&app).await?;
    Ok(StatusCode::NO_CONTENT)
}
