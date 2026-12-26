//! Console: commands, saving and the log file.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    error::{Error, Result},
    files, ops, servers,
};
use axum::{
    Json, Router,
    body::Body as Raw,
    extract::Path,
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
        .route("/servers/{id}/save", post(save))
        .route("/servers/{id}/log", get(log))
}

#[derive(Deserialize)]
struct Command {
    command: String,
}

/// These close the map behind the panel's back, which would start it again.
const FORBIDDEN: [&str; 3] = ["doexit", "exit", "quit"];

async fn command(app: Shared, user: User, Path(id): Path<String>, Body(body): Body<Command>) -> Result<Json<Value>> {
    authorize(&app, &user, "console.command", &id)?;
    let command = body.command.trim();
    if command.is_empty() || command.len() > 1000 {
        return Err(Error::invalid("bad_command", "Write a command of up to 1000 characters"));
    }
    // "cheat DoExit" and "admincheat DoExit" are the same command.
    let name = command.split_whitespace().map(str::to_lowercase).find(|word| word != "cheat" && word != "admincheat");
    if name.is_some_and(|name| FORBIDDEN.contains(&name.as_str())) {
        return Err(Error::invalid("use_stop", "Use the stop button: it saves the world first"));
    }
    audit(&app.db, Some(&user), "console.command", Some(&id), command);
    let answer = servers::command(&app, &id, command).await?;
    Ok(Json(json!({ "answer": answer })))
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

async fn log(app: Shared, user: User, Path(id): Path<String>) -> Result<Response> {
    authorize(&app, &user, "console.view", &id)?;
    let saved = app.config.data_dir.join(servers::folder(&id)).join("saved");
    let path = files::no_links(&saved, std::path::Path::new("Logs/ShooterGame.log"))?;
    let file = tokio::fs::File::open(path).await.map_err(|_| Error::not_found("Log"))?;
    let headers = [
        (header::CONTENT_TYPE, "text/plain; charset=utf-8".to_owned()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename=\"arkel-{id}.log\"")),
    ];
    Ok((headers, Raw::from_stream(ReaderStream::new(file))).into_response())
}
