//! Backups, imports and scheduled tasks.

use super::{Body, Shared, servers::authorize};
use crate::{
    app::App,
    auth::{User, audit},
    backup::{self, Choice, Import, Reason, Upload},
    copies::{self, Entry},
    crypto,
    error::{Error, Result},
    game, ops,
    people::Person,
    tasks::{self, NewTask, Task},
};
use axum::{
    Json, Router,
    body::Body as Raw,
    extract::{DefaultBodyLimit, Path},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use futures_util::StreamExt;
use serde::Deserialize;
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/servers/{id}/backups", get(list).post(create))
        .route("/servers/{id}/backups/{backup}", get(download).patch(note).delete(remove))
        .route("/servers/{id}/backups/{backup}/restore", post(restore))
        .route("/servers/{id}/backups/{backup}/people", get(people))
        .route("/servers/{id}/imports", post(upload).layer(DefaultBodyLimit::disable()))
        .route("/servers/{id}/imports/{upload}", post(import).delete(discard))
        .route("/servers/{id}/tasks", get(list_tasks).post(create_task))
        .route("/servers/{id}/tasks/{task}", put(update_task).delete(remove_task))
        .route("/servers/{id}/tasks/{task}/run", post(run_task))
}

type Accepted = Result<(StatusCode, Json<ops::Operation>)>;

async fn list(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Vec<Entry>>> {
    authorize(&app, &user, "backups.view", &id)?;
    Ok(Json(copies::list(&app, &id)?))
}

#[derive(Deserialize)]
struct Note {
    #[serde(default)]
    note: String,
}

async fn create(app: Shared, user: User, Path(id): Path<String>, Body(body): Body<Note>) -> Accepted {
    authorize(&app, &user, "backups.create", &id)?;
    let note = body.note.chars().filter(|c| !c.is_control()).take(200).collect();
    let operation = backup::start(&app, &id, Reason::Manual, note)?;
    audit(&app.db, Some(&user), "backup.create", Some(&id), "");
    Ok((StatusCode::ACCEPTED, Json(operation)))
}

async fn download(app: Shared, user: User, Path((id, backup)): Path<(String, String)>) -> Result<Response> {
    let server = authorize(&app, &user, "backups.download", &id)?;
    let backup = backup::get(&app, &id, &backup)?;
    let file = tokio::fs::File::open(backup::path(&app, &backup)).await.map_err(|_| Error::not_found("Backup file"))?;
    audit(&app.db, Some(&user), "backup.download", Some(&id), &backup.id);
    let day = chrono::DateTime::from_timestamp(backup.created_at, 0).unwrap_or_default().format("%Y-%m-%d_%H-%M");
    let name: String = server.config.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let headers = [
        (header::CONTENT_TYPE, "application/zip".to_owned()),
        (header::CONTENT_LENGTH, file.metadata().await?.len().to_string()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}_{day}.zip\"")),
    ];
    Ok((headers, Raw::from_stream(ReaderStream::with_capacity(file, 1 << 16))).into_response())
}

async fn note(
    app: Shared,
    user: User,
    Path((id, backup)): Path<(String, String)>,
    Body(body): Body<Note>,
) -> Result<StatusCode> {
    authorize(&app, &user, "backups.create", &id)?;
    backup::set_note(&app, &id, &backup, &body.note)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(app: Shared, user: User, Path((id, backup)): Path<(String, String)>) -> Result<StatusCode> {
    authorize(&app, &user, "backups.delete", &id)?;
    if app.ops.busy(Some(&id)) {
        return Err(Error::conflict("busy", "Another operation is running, wait for it to end"));
    }
    // First the one here; what is elsewhere goes when there is nothing else.
    match backup::delete(&app, &id, &backup) {
        Err(error) if error.code == "not_found" => copies::delete(&app, &id, &backup).await?,
        result => result?,
    }
    audit(&app.db, Some(&user), "backup.delete", Some(&id), &backup);
    Ok(StatusCode::NO_CONTENT)
}

/// The characters and tribes in it.
async fn people(app: Shared, user: User, Path((id, backup)): Path<(String, String)>) -> Result<Json<Vec<Person>>> {
    let server = authorize(&app, &user, "backups.restore", &id)?;
    let app = app.clone();
    Ok(Json(tokio::task::spawn_blocking(move || backup::people(&app, &server, &backup)).await??))
}

async fn restore(
    app: Shared,
    user: User,
    Path((id, backup)): Path<(String, String)>,
    Body(body): Body<Choice>,
) -> Accepted {
    authorize(&app, &user, "backups.restore", &id)?;
    let detail = body.only.as_ref().map_or_else(|| backup.clone(), |only| format!("{backup}: {}", only.id));
    let operation = backup::restore(&app, &id, &backup, body)?;
    audit(&app.db, Some(&user), "backup.restore", Some(&id), &detail);
    Ok((StatusCode::ACCEPTED, Json(operation)))
}

/// Free space left alone when receiving a file.
const RESERVE: u64 = 2 << 30;

async fn upload(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Raw,
) -> Result<Json<Upload>> {
    authorize(&app, &user, "backups.restore", &id)?;
    let room = game::disk_free(&app).saturating_sub(RESERVE);
    let declared = headers.get(header::CONTENT_LENGTH).and_then(|size| size.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|size| size > room) {
        return Err(Error::disk_full());
    }
    let folder = backup::uploads(&app);
    std::fs::create_dir_all(&folder)?;
    let upload = crypto::new_id();
    let path = folder.join(&upload);
    // Also when the browser goes away and nobody is left to finish this.
    let unfinished = Unfinished(Some(path.clone()));
    let receive = async {
        let mut file = tokio::fs::File::create_new(&path).await?;
        let (mut body, mut received) = (body.into_data_stream(), 0);
        while let Some(chunk) = body.next().await {
            let chunk = chunk.map_err(|_| Error::invalid("bad_upload", "The upload was cut"))?;
            received += chunk.len() as u64;
            if received > room {
                return Err(Error::disk_full());
            }
            file.write_all(&chunk).await?;
        }
        file.sync_all().await?;
        let (owned, upload) = (app.0.clone(), upload.clone());
        tokio::task::spawn_blocking(move || backup::analyze(&owned, &upload)).await?
    };
    let result = receive.await?;
    unfinished.keep();
    Ok(Json(result))
}

/// Deletes the file unless told otherwise.
struct Unfinished(Option<PathBuf>);

impl Unfinished {
    fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if let Some(path) = &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

async fn import(
    app: Shared,
    user: User,
    Path((id, upload)): Path<(String, String)>,
    Body(choice): Body<Import>,
) -> Accepted {
    authorize(&app, &user, "backups.restore", &id)?;
    let detail = choice.world.clone().unwrap_or_default();
    let (owned, server) = (app.0.clone(), id.clone());
    // Looks at the file again, which can take a while.
    let operation = tokio::task::spawn_blocking(move || backup::import(&owned, &server, &upload, choice)).await??;
    audit(&app.db, Some(&user), "server.import", Some(&id), &detail);
    Ok((StatusCode::ACCEPTED, Json(operation)))
}

async fn discard(app: Shared, user: User, Path((id, upload)): Path<(String, String)>) -> Result<StatusCode> {
    authorize(&app, &user, "backups.restore", &id)?;
    if app.ops.busy(Some(&id)) {
        return Err(Error::conflict("busy", "Another operation is running, wait for it to end"));
    }
    backup::discard(&app, &upload)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_tasks(app: Shared, user: User, Path(id): Path<String>) -> Result<Json<Vec<Task>>> {
    authorize(&app, &user, "tasks.view", &id)?;
    Ok(Json(tasks::list(&app, &id)?))
}

async fn create_task(
    app: Shared,
    user: User,
    Path(id): Path<String>,
    Body(new): Body<NewTask>,
) -> Result<(StatusCode, Json<Task>)> {
    authorize(&app, &user, "tasks.edit", &id)?;
    user.require_on(new.action.permission(), &id)?;
    let task = tasks::create(&app, &id, new)?;
    audit(&app.db, Some(&user), "task.create", Some(&id), &task.schedule);
    Ok((StatusCode::CREATED, Json(task)))
}

async fn update_task(
    app: Shared,
    user: User,
    Path((id, task)): Path<(String, String)>,
    Body(new): Body<NewTask>,
) -> Result<Json<Task>> {
    authorize(&app, &user, "tasks.edit", &id)?;
    user.require_on(new.action.permission(), &id)?;
    let task = tasks::update(&app, &id, &task, new)?;
    audit(&app.db, Some(&user), "task.edit", Some(&id), &task.schedule);
    Ok(Json(task))
}

async fn remove_task(app: Shared, user: User, Path((id, task)): Path<(String, String)>) -> Result<StatusCode> {
    authorize(&app, &user, "tasks.edit", &id)?;
    tasks::delete(&app, &id, &task)?;
    audit(&app.db, Some(&user), "task.delete", Some(&id), "");
    Ok(StatusCode::NO_CONTENT)
}

/// Run a task now, to try it.
async fn run_task(app: Shared, user: User, Path((id, task)): Path<(String, String)>) -> Result<StatusCode> {
    authorize(&app, &user, "tasks.edit", &id)?;
    let task = tasks::get(&app, &id, &task)?;
    user.require_on(task.action.permission(), &id)?;
    audit(&app.db, Some(&user), "task.run", Some(&id), "");
    let owned = app.0.clone();
    tokio::spawn(async move {
        if let Err(error) = tasks::run_task(&owned, &Task { next_at: None, ..task }).await {
            tracing::error!("task: {error}");
        }
    });
    Ok(StatusCode::ACCEPTED)
}
