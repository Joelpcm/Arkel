//! HTTP routes under `/api/v1` and the embedded interface.

mod account;
mod backups;
mod clusters;
mod console;
mod events;
mod history;
mod mods;
mod panel;
mod players;
mod servers;
mod settings;
mod storage;
mod templates;
mod users;
mod web;
mod ws;

use crate::{
    app::App,
    auth::{self, User},
    error::{Error, Result},
};
use axum::{
    Router,
    extract::{FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use tower_http::compression::CompressionLayer;

pub const COOKIE: &str = "arkel_session";

pub fn router(app: App) -> Router {
    let api = Router::new()
        .merge(account::routes())
        .merge(servers::routes())
        .merge(console::routes())
        .merge(settings::routes())
        .merge(storage::routes())
        .merge(backups::routes())
        .merge(clusters::routes())
        .merge(events::routes())
        .merge(history::routes())
        .merge(templates::routes())
        .merge(mods::routes())
        .merge(panel::routes())
        .merge(players::routes())
        .merge(users::routes())
        .merge(ws::routes())
        .fallback(|| async { Error::not_found("Route") })
        .layer(middleware::from_fn(same_origin));
    Router::new()
        .nest("/api/v1", api)
        .fallback(web::serve)
        .layer(middleware::from_fn(security_headers))
        .layer(CompressionLayer::new())
        .with_state(app)
}

/// Refuse changes sent from other sites. `SameSite=Strict` already stops the
/// cookie; this also covers sibling subdomains and WebSockets.
async fn same_origin(request: Request, next: Next) -> Response {
    let headers = request.headers();
    let upgrades = headers.contains_key(header::UPGRADE);
    if (upgrades || !matches!(*request.method(), Method::GET | Method::HEAD)) && !origin_matches(headers) {
        return Error::new(StatusCode::FORBIDDEN, "bad_origin", "Request from another site").into_response();
    }
    next.run(request).await
}

fn origin_matches(headers: &HeaderMap) -> bool {
    // Programs such as curl send no Origin; browsers always do here.
    let Some(origin) = headers.get(header::ORIGIN) else { return true };
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or_default();
    origin.to_str().ok().and_then(|o| o.split_once("://")).is_some_and(|(_, authority)| authority == host)
}

async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::REFERRER_POLICY, "same-origin"),
        // The page itself says which scripts it runs: see `csp` in svelte.config.js.
        (header::CONTENT_SECURITY_POLICY, "frame-ancestors 'none'"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

/// The session token, when the request carries one.
pub fn token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| value)
}

impl FromRequestParts<App> for User {
    type Rejection = Error;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self> {
        let token = token(&parts.headers).ok_or_else(Error::unauthorized)?;
        auth::session_user(&app.db, token)?.ok_or_else(Error::unauthorized)
    }
}

/// Like `axum::Json`, but bad bodies answer with the panel's error format.
pub struct Body<T>(pub T);

impl<T: serde::de::DeserializeOwned> axum::extract::FromRequest<App> for Body<T> {
    type Rejection = Error;
    async fn from_request(request: Request, app: &App) -> Result<Self> {
        match axum::Json::<T>::from_request(request, app).await {
            Ok(axum::Json(value)) => Ok(Self(value)),
            Err(rejection) => Err(Error::invalid("bad_request", rejection.body_text())),
        }
    }
}

pub type Shared = State<App>;
