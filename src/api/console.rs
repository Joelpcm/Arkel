//! Console: commands, saving and the log file.

use super::{Body, Shared, servers::authorize};
use crate::{
    announce,
    app::App,
    auth::{User, audit},
    chat,
    error::{Error, Result},
    files, ops, replies, servers, welcome,
};
use axum::{
    Json, Router,
    body::Body as Raw,
    extract::{Path, Query},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_util::io::ReaderStream;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/servers/{id}/command", post(command))
        .route("/servers/{id}/chat", get(read_chat).post(say))
        .route("/servers/{id}/welcome", get(read_welcome).put(save_welcome).post(try_welcome))
        .route("/servers/{id}/replies", get(read_replies).put(save_replies))
        .route("/servers/{id}/announcements", get(read_announcements).put(save_announcements).post(try_announcement))
        .route("/servers/{id}/save", post(save))
        .route("/servers/{id}/wipe-dinos", post(wipe_dinos))
        .route("/servers/{id}/log", get(log))
}

#[derive(Deserialize)]
struct Command {
    command: String,
}

async fn command(app: Shared, user: User, Path(id): Path<String>, Body(body): Body<Command>) -> Result<Json<Value>> {
    authorize(&app, &user, "console.command", &id)?;
    let command = body.command.trim();
    servers::check_command(command)?;
    audit(&app.db, Some(&user), "console.command", Some(&id), command);
    let answer = servers::command(&app, &id, command).await?;
    Ok(Json(json!({ "answer": answer })))
}

async fn read_chat(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Query(search): Query<chat::Search>,
) -> Result<Json<chat::Page>> {
    authorize(&app, &user, "console.view", &id)?;
    Ok(Json(chat::list(&app, &id, &search)?))
}

#[derive(Deserialize)]
struct Words {
    text: String,
}

async fn say(app: Shared, user: User, Path(id): Path<String>, Body(body): Body<Words>) -> Result<StatusCode> {
    authorize(&app, &user, "console.command", &id)?;
    let text = body.text.trim();
    servers::check_command(&if text.is_empty() { String::new() } else { format!("ServerChat {text}") })?;
    audit(&app.db, Some(&user), "console.chat", Some(&id), text);
    chat::say(&app, &id, &user.username, text).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn read_welcome(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<welcome::Settings>> {
    authorize(&app, &user, "console.view", &id)?;
    Ok(Json(welcome::read(&app, &id)?))
}

async fn save_welcome(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(body): Body<welcome::Settings>,
) -> Result<Json<welcome::Settings>> {
    authorize(&app, &user, "console.command", &id)?;
    let saved = welcome::save(&app, &id, body)?;
    audit(&app.db, Some(&user), "server.welcome", Some(&id), if saved.enabled { "on" } else { "off" });
    Ok(Json(saved))
}

async fn try_welcome(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(body): Body<welcome::Settings>,
) -> Result<StatusCode> {
    let server = authorize(&app, &user, "console.command", &id)?;
    welcome::test(&app, &server, body, &user.username).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn read_replies(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<replies::Settings>> {
    authorize(&app, &user, "console.view", &id)?;
    Ok(Json(replies::read(&app, &id)?))
}

async fn save_replies(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(body): Body<replies::Settings>,
) -> Result<Json<replies::Settings>> {
    authorize(&app, &user, "console.command", &id)?;
    let saved = replies::save(&app, &id, body)?;
    audit(&app.db, Some(&user), "server.replies", Some(&id), if saved.enabled { "on" } else { "off" });
    Ok(Json(saved))
}

async fn read_announcements(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<announce::Settings>> {
    authorize(&app, &user, "console.view", &id)?;
    Ok(Json(announce::read(&app, &id)?))
}

async fn save_announcements(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(body): Body<announce::Settings>,
) -> Result<Json<announce::Settings>> {
    authorize(&app, &user, "console.command", &id)?;
    let saved = announce::save(&app, &id, body)?;
    audit(&app.db, Some(&user), "server.announcements", Some(&id), if saved.enabled { "on" } else { "off" });
    Ok(Json(saved))
}

#[derive(Deserialize)]
struct Trial {
    text: String,
    #[serde(default)]
    big: bool,
}

async fn try_announcement(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(body): Body<Trial>,
) -> Result<StatusCode> {
    let server = authorize(&app, &user, "console.command", &id)?;
    announce::test(&app, &server, &body.text, body.big).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn save(app: Shared, user: User, Path(id): Path<String>) -> Result<(StatusCode, Json<ops::Operation>)> {
    authorize(&app, &user, "servers.power", &id)?;
    let (owned, server) = (app.0.clone(), id.clone());
    let operation = ops::start(&app, "save", Some(&id), |progress| async move {
        progress.step("save");
        servers::save_world(&owned, &server).await
    })?;
    audit(&app.db, Some(&user), "server.save", Some(&id), "");
    Ok((StatusCode::ACCEPTED, Json(operation)))
}

async fn wipe_dinos(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    authorize(&app, &user, "console.command", &id)?;
    servers::wipe_dinos(&app, &id).await?;
    audit(&app.db, Some(&user), "server.wipe_dinos", Some(&id), "");
    Ok(StatusCode::NO_CONTENT)
}

async fn log(app: Shared, user: User, Path(id): Path<String>) -> Result<Response> {
    authorize(&app, &user, "console.view", &id)?;
    let saved = app.config.data_dir.join(servers::folder(&id)).join("saved");
    let file = files::open(&saved, std::path::Path::new("Logs/ShooterGame.log")).map_err(|error| match error.code {
        "internal" => Error::not_found("Log"),
        _ => error,
    })?;
    let file = tokio::fs::File::from_std(file);
    let headers = [
        (header::CONTENT_TYPE, "text/plain; charset=utf-8".to_owned()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename=\"arkel-{id}.log\"")),
    ];
    Ok((headers, Raw::from_stream(ReaderStream::new(file))).into_response())
}
