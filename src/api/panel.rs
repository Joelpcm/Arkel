//! Settings of the panel itself.

use super::{Body, Shared};
use crate::{
    app::App,
    auth::{User, audit},
    diagnosis, disk,
    error::{Error, Result},
    game, mods, news, notify, panel_update,
    status::{self, Shown},
    support, update,
};
use axum::{
    Json, Router,
    extract::Path,
    http::{HeaderName, StatusCode, header},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/settings", get(show))
        .route("/settings/updates", put(set_updates))
        .route("/settings/discord", put(set_discord))
        .route("/settings/curseforge", put(set_curseforge))
        .route("/settings/discord/test", post(test_discord))
        .route("/settings/disk", put(set_disk))
        .route("/disk", get(disk_usage))
        .route("/diagnosis", get(diagnose))
        .route("/support", get(support_file))
        .route("/news", get(show_news))
        .route("/news/log", get(show_update_log))
        .route("/news/update", post(update_panel))
        .route("/settings/status", put(set_status))
        .route("/settings/status/link", post(renew_link))
        .route("/status/{link}", get(public_status))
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
    disk: disk::Settings,
    /// Whether there is a key: it is never sent back.
    curseforge: bool,
    status: status::Settings,
}

async fn show(app: Shared, user: User) -> Result<Json<Settings>> {
    user.require("settings.manage")?;
    let discord = Discord { configured: notify::configured(&app)?, settings: notify::settings(&app)? };
    Ok(Json(Settings {
        updates: update::settings(&app)?,
        discord,
        disk: disk::settings(&app)?,
        curseforge: mods::configured(&app)?,
        status: status::settings(&app)?,
    }))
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
    if new.settings.timezone.parse::<chrono_tz::Tz>().is_err() {
        return Err(Error::invalid("bad_timezone", "Unknown time zone"));
    }
    notify::save(&app, &new.settings, new.webhook.as_deref())?;
    audit(&app.db, Some(&user), "settings.discord", None, "");
    Ok(StatusCode::NO_CONTENT)
}

async fn set_disk(app: Shared, user: User, Body(new): Body<disk::Settings>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    disk::save(&app, &new)?;
    game::announce(&app).await;
    audit(&app.db, Some(&user), "settings.disk", None, "");
    Ok(StatusCode::NO_CONTENT)
}

async fn disk_usage(app: Shared, user: User) -> Result<Json<disk::Usage>> {
    user.require("settings.manage")?;
    Ok(Json(disk::usage(&app).await?))
}

async fn diagnose(app: Shared, user: User) -> Result<Json<Vec<diagnosis::Check>>> {
    user.require("settings.manage")?;
    Ok(Json(diagnosis::run(&app).await?))
}

async fn support_file(app: Shared, user: User) -> Result<([(HeaderName, String); 3], Vec<u8>)> {
    user.require("settings.manage")?;
    let raw = support::build(&app).await?;
    audit(&app.db, Some(&user), "settings.support", None, "");
    let name = format!("arkel-{}.zip", chrono::Utc::now().format("%Y-%m-%d-%H%M"));
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip".into()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
            (header::CACHE_CONTROL, "no-store".into()),
        ],
        raw,
    ))
}

async fn show_news(app: Shared, user: User) -> Result<Json<news::News>> {
    user.require("settings.manage")?;
    Ok(Json(news::read(&app)))
}

async fn show_update_log(app: Shared, user: User) -> Result<Json<String>> {
    user.require("settings.manage")?;
    Ok(Json(panel_update::log(&app)?))
}

#[derive(Deserialize)]
struct Wanted {
    want: panel_update::Want,
}

async fn update_panel(app: Shared, user: User, Body(Wanted { want }): Body<Wanted>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    panel_update::ask(&app, want).await?;
    if want == panel_update::Want::Install {
        let version = news::latest(&app).unwrap_or_default();
        audit(&app.db, Some(&user), "settings.update_panel", None, &version);
    }
    Ok(StatusCode::ACCEPTED)
}

async fn test_discord(app: Shared, user: User) -> Result<StatusCode> {
    user.require("settings.manage")?;
    notify::test(&app).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Key {
    /// Empty: remove it.
    key: String,
}

async fn set_curseforge(app: Shared, user: User, Body(new): Body<Key>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    mods::set_key(&app, &new.key).await?;
    audit(&app.db, Some(&user), "settings.curseforge", None, "");
    Ok(StatusCode::NO_CONTENT)
}

async fn set_status(app: Shared, user: User, Body(new): Body<status::Settings>) -> Result<StatusCode> {
    user.require("settings.manage")?;
    status::save(&app, new)?;
    audit(&app.db, Some(&user), "settings.status", None, "");
    Ok(StatusCode::NO_CONTENT)
}

async fn renew_link(app: Shared, user: User) -> Result<StatusCode> {
    user.require("settings.manage")?;
    status::renew(&app)?;
    audit(&app.db, Some(&user), "settings.status_link", None, "");
    Ok(StatusCode::NO_CONTENT)
}

/// The only thing the panel tells to somebody without an account.
async fn public_status(
    app: Shared,
    Path(link): Path<String>,
) -> Result<([(HeaderName, &'static str); 1], Json<Vec<Shown>>)> {
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(status::page(&app, &link)?)))
}
