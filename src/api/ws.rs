//! Live updates: a snapshot on connection and then every change.

use super::{Shared, servers::visible, token};
use crate::{
    app::App,
    auth::{self, User},
    clusters,
    error::{Error, Result},
    game,
    live::{Event, Line},
    servers,
};
use axum::{
    Router,
    extract::{
        WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::HeaderMap,
    response::Response,
    routing::get,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

pub fn routes() -> Router<App> {
    Router::new().route("/ws", get(connect))
}

/// What a browser can ask for: the console of one server at a time.
#[derive(Deserialize)]
struct Request {
    console: Option<String>,
}

async fn connect(app: Shared, headers: HeaderMap, user: User, upgrade: WebSocketUpgrade) -> Result<Response> {
    let token = token(&headers).ok_or_else(Error::unauthorized)?.to_owned();
    Ok(upgrade.max_message_size(4096).on_upgrade(async move |socket| {
        // Ends when the browser leaves or the session is closed.
        let _ = serve(app.0, socket, user, token).await;
    }))
}

async fn send(socket: &mut WebSocket, value: &Value) -> Result<(), axum::Error> {
    socket.send(Message::text(value.to_string())).await
}

async fn snapshot(app: &App, user: &User) -> Result<Value> {
    let servers = servers::list(app)?;
    let servers: Vec<_> = servers
        .iter()
        .filter(|server| user.can("servers.view", &server.id))
        .map(|server| servers::view(app, server))
        .collect();
    let mut operations = app.ops.list();
    operations.retain(|operation| visible(user, operation.server.as_deref()));
    let game = game::status(app).await?;
    let clusters = clusters::list(app)?;
    let cores = app.live.cores();
    let data = json!({ "servers": servers, "operations": operations, "game": game, "clusters": clusters,
        "cores": cores, "user": user });
    Ok(json!({ "type": "snapshot", "data": data }))
}

fn console(app: &App, id: &str) -> Value {
    let lines: Vec<Line> = app.live.with(id, |live| live.log.iter().cloned().collect());
    json!({ "type": "console", "data": { "server": id, "lines": lines } })
}

async fn serve(app: App, mut socket: WebSocket, mut user: User, token: String) -> Result<(), axum::Error> {
    let mut events = app.live.subscribe();
    let mut watching: Option<String> = None;
    let mut check = tokio::time::interval(Duration::from_secs(20));
    let mut fresh = true;
    loop {
        if std::mem::take(&mut fresh) {
            if let Ok(value) = snapshot(&app, &user).await {
                send(&mut socket, &value).await?;
            }
            if let Some(id) = &watching {
                send(&mut socket, &console(&app, id)).await?;
            }
        }
        tokio::select! {
            event = events.recv() => match event {
                Ok(event) => {
                    let wanted = match &*event {
                        Event::Server(view) => user.can("servers.view", &view.id),
                        Event::Removed(_) | Event::Game(_) | Event::Clusters(_) | Event::Cores(_) => true,
                        Event::Operation(operation) => visible(&user, operation.server.as_deref()),
                        Event::Chat { server, .. } => user.can("console.view", server),
                        Event::Log { server, .. } => watching.as_ref() == Some(server),
                    };
                    if wanted {
                        socket.send(Message::text(serde_json::to_string(&*event).unwrap_or_default())).await?;
                    }
                }
                // Too slow to follow: start again from the current state.
                Err(RecvError::Lagged(_)) => fresh = true,
                Err(RecvError::Closed) => return Ok(()),
            },
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    if let Ok(request) = serde_json::from_str::<Request>(&text) {
                        watching = request.console.filter(|id| user.can("console.view", id));
                        if let Some(id) = &watching {
                            send(&mut socket, &console(&app, id)).await?;
                        }
                    }
                }
                Some(Ok(Message::Close(_))) | None => return Ok(()),
                Some(Ok(_)) => {}
                Some(Err(error)) => return Err(error),
            },
            _ = check.tick() => {
                // Permissions can change and sessions can be closed.
                match auth::session_user(&app.db, &token) {
                    Ok(Some(now)) => {
                        fresh = now.global != user.global || now.servers != user.servers;
                        user = now;
                        watching = watching.filter(|id| user.can("console.view", id));
                    }
                    _ => return Ok(()),
                }
                socket.send(Message::Ping(Default::default())).await?;
            }
        }
    }
}
