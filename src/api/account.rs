//! First start, sign in and the user's own account.

use super::{Body, COOKIE, Shared, token};
use crate::{
    app::App,
    auth::{self, ADMIN_ROLE, SESSION_DAYS, Session, User},
    db::now,
    error::{Error, Result},
    invitations::{self, Answer},
    two_factor::{self, Start, Status},
};
use axum::{
    Json, Router,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
    routing::{delete, get, post},
};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};
use std::net::{IpAddr, SocketAddr};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/status", get(status))
        .route("/setup", post(setup))
        .route("/auth/login", post(login))
        // The secret goes in the body, not in the address: those end up in logs.
        .route("/join/look", post(look_invitation))
        .route("/join", post(join))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me).patch(update_me))
        .route("/auth/two-factor", get(two_factor).post(start_two_factor))
        .route("/auth/two-factor/stop", post(stop_two_factor))
        .route("/auth/two-factor/confirm", post(confirm_two_factor))
        .route("/auth/sessions", get(sessions))
        .route("/auth/sessions/{id}", delete(close_session))
}

async fn status(State(app): Shared) -> Json<Value> {
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "setup_needed": app.setup_code.lock().is_some(),
    }))
}

fn client_address(app: &App, headers: &HeaderMap, peer: SocketAddr) -> String {
    // The last address is the one our own proxy added; the rest can be forged.
    let forwarded = app
        .config
        .trust_proxy
        .then(|| headers.get_all("x-forwarded-for").iter().next_back()?.to_str().ok()?.rsplit(',').next())
        .flatten()
        .map(|value| value.trim().to_owned());
    forwarded.unwrap_or_else(|| peer.ip().to_string())
}

/// Whoever has an IPv6 address has a whole /64 of them.
fn ip_key(address: &str) -> String {
    match address.parse::<IpAddr>().map(|address| address.to_canonical()) {
        Ok(IpAddr::V6(address)) => format!("ip:{:x}", u128::from(address) >> 64),
        Ok(address) => format!("ip:{address}"),
        Err(_) => format!("ip:{address}"),
    }
}

fn cookie(app: &App, value: &str, days: i64) -> String {
    let secure = if app.config.secure_cookies { "; Secure" } else { "" };
    format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{secure}", days * 86400)
}

fn signed_in(app: &App, user_id: &str, headers: &HeaderMap, address: &str) -> Result<impl IntoResponse + use<>> {
    let agent = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let token = auth::open_session(&app.db, user_id, agent)?;
    let user = auth::load_user(&app.db, user_id)?.ok_or_else(Error::unauthorized)?;
    auth::audit(&app.db, Some(&user), "auth.login", None, address);
    Ok(([(header::SET_COOKIE, cookie(app, &token, SESSION_DAYS))], Json(user)))
}

#[derive(Deserialize)]
struct Setup {
    code: String,
    username: String,
    password: String,
    language: String,
}

async fn setup(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Body(body): Body<Setup>,
) -> Result<impl IntoResponse> {
    let address = client_address(&app, &headers, peer);
    let keys = [ip_key(&address)];
    app.limiter.attempt(&keys)?;
    let code = app.setup_code.lock().clone();
    let Some(code) = code else {
        return Err(Error::conflict("already_set_up", "The panel already has an administrator"));
    };
    if body.code.trim() != code {
        return Err(Error::invalid("bad_setup_code", "Wrong setup code; it is in the panel log"));
    }
    app.limiter.clear(&keys);
    auth::check_username(&body.username)?;
    auth::check_password(&body.password)?;
    check_language(&body.language)?;
    let hash = auth::hash_password(body.password).await?;
    // Take the code only now, and only one request can.
    if app.setup_code.lock().take().is_none() {
        return Err(Error::conflict("already_set_up", "The panel already has an administrator"));
    }
    let roles = [(ADMIN_ROLE.to_owned(), String::new())];
    match auth::create_user(&app.db, &body.username, &hash, &body.language, &roles) {
        Ok(id) => signed_in(&app, &id, &headers, &address),
        Err(error) => {
            *app.setup_code.lock() = Some(code);
            Err(error)
        }
    }
}

#[derive(Deserialize)]
struct Login {
    username: String,
    password: String,
    /// From the app on the phone, for whoever turned it on.
    #[serde(default)]
    code: String,
}

async fn login(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Body(body): Body<Login>,
) -> Result<impl IntoResponse> {
    let address = client_address(&app, &headers, peer);
    let name: String = body.username.to_lowercase().chars().take(33).collect();
    let keys = [ip_key(&address), format!("user:{name}")];
    app.limiter.attempt(&keys)?;
    match auth::check_login(&app.db, &body.username, body.password).await? {
        Some(id) => {
            app.limiter.clear(&keys);
            if two_factor::is_active(&app, &id)? {
                if body.code.trim().is_empty() {
                    return Err(Error::new(StatusCode::UNAUTHORIZED, "code_needed", "Write the code of your app"));
                }
                // Whoever gets here knows the password: six digits need a
                // limit of their own.
                let keys = [format!("code:{id}")];
                app.limiter.attempt(&keys)?;
                if let Err(error) = two_factor::check(&app, &id, &body.code) {
                    auth::audit(&app.db, None, "auth.bad_code", None, &format!("{} ({address})", body.username));
                    return Err(error);
                }
                app.limiter.clear(&keys);
            }
            signed_in(&app, &id, &headers, &address)
        }
        None => {
            let name: String = body.username.chars().take(32).collect();
            auth::audit(&app.db, None, "auth.failed", None, &format!("{name} ({address})"));
            Err(Error::new(StatusCode::UNAUTHORIZED, "bad_login", "Wrong user or password"))
        }
    }
}

#[derive(Deserialize)]
struct Token {
    token: String,
}

async fn look_invitation(app: Shared, Body(Token { token }): Body<Token>) -> Result<Json<Value>> {
    Ok(Json(json!({ "by": invitations::host(&app, &token)? })))
}

async fn join(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Body(answer): Body<Answer>,
) -> Result<impl IntoResponse> {
    check_language(&answer.language)?;
    let (id, by) = invitations::accept(&app, answer).await?;
    let user = auth::load_user(&app.db, &id)?.ok_or_else(Error::unauthorized)?;
    auth::audit(&app.db, Some(&user), "user.join", None, &by);
    signed_in(&app, &id, &headers, &client_address(&app, &headers, peer))
}

async fn logout(State(app): Shared, headers: HeaderMap) -> Result<impl IntoResponse> {
    if let Some(token) = token(&headers) {
        auth::close_session(&app.db, token)?;
    }
    Ok(([(header::SET_COOKIE, cookie(&app, "", 0))], StatusCode::NO_CONTENT))
}

async fn me(user: User) -> Json<User> {
    Json(user)
}

async fn sessions(app: Shared, user: User, headers: HeaderMap) -> Result<Json<Vec<Session>>> {
    Ok(Json(auth::sessions(&app.db, &user.id, token(&headers).unwrap_or_default())?))
}

async fn close_session(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    auth::close_one_session(&app.db, &user.id, &id)?;
    Ok(StatusCode::NO_CONTENT)
}

fn check_language(language: &str) -> Result<()> {
    if matches!(language, "es" | "en") { Ok(()) } else { Err(Error::invalid("bad_language", "Unknown language")) }
}

async fn check_current(app: &App, user: &User, password: String) -> Result<()> {
    let keys = [format!("password:{}", user.id)];
    app.limiter.attempt(&keys)?;
    if auth::check_login(&app.db, &user.username, password).await?.is_none() {
        return Err(Error::invalid("bad_current_password", "The current password is not right"));
    }
    app.limiter.clear(&keys);
    Ok(())
}

async fn two_factor(app: Shared, user: User) -> Result<Json<Status>> {
    Ok(Json(two_factor::status(&app, &user.id)?))
}

#[derive(Deserialize)]
struct Password {
    password: String,
}

async fn start_two_factor(app: Shared, user: User, Body(body): Body<Password>) -> Result<Json<Start>> {
    check_current(&app, &user, body.password).await?;
    Ok(Json(two_factor::start(&app, &user)?))
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

async fn confirm_two_factor(
    app: Shared,
    user: User,
    headers: HeaderMap,
    Body(body): Body<Code>,
) -> Result<Json<Vec<String>>> {
    let codes = two_factor::confirm(&app, &user, &body.code, token(&headers))?;
    auth::audit(&app.db, Some(&user), "auth.two_factor_on", None, "");
    Ok(Json(codes))
}

async fn stop_two_factor(app: Shared, user: User, Body(body): Body<Password>) -> Result<StatusCode> {
    check_current(&app, &user, body.password).await?;
    auth::stop_two_factor(&app.db, &user.id)?;
    auth::audit(&app.db, Some(&user), "auth.two_factor_off", None, "");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct UpdateMe {
    language: Option<String>,
    current_password: Option<String>,
    new_password: Option<String>,
}

async fn update_me(
    State(app): Shared,
    user: User,
    headers: HeaderMap,
    Body(body): Body<UpdateMe>,
) -> Result<Json<User>> {
    if let Some(language) = &body.language {
        check_language(language)?;
        app.db.with(|c| c.execute("UPDATE users SET language = ?2 WHERE id = ?1", params![user.id, language]))?;
    }
    if let Some(password) = body.new_password {
        auth::check_password(&password)?;
        check_current(&app, &user, body.current_password.unwrap_or_default()).await?;
        let hash = auth::hash_password(password).await?;
        app.db.with(|c| {
            c.execute(
                "UPDATE users SET password_hash = ?2, last_login_at = ?3 WHERE id = ?1",
                params![user.id, hash, now()],
            )
        })?;
        auth::close_sessions(&app.db, &user.id, token(&headers))?;
        auth::audit(&app.db, Some(&user), "auth.password", None, "");
    }
    auth::load_user(&app.db, &user.id)?.map(Json).ok_or_else(Error::unauthorized)
}

#[cfg(test)]
mod tests {
    use super::ip_key;

    #[test]
    fn neighbours_share_their_attempts() {
        assert_eq!(ip_key("2001:db8:1:2::1"), ip_key("2001:db8:1:2:ffff::9"));
        assert_ne!(ip_key("2001:db8:1:2::1"), ip_key("2001:db8:1:3::1"));
        assert_eq!(ip_key("::ffff:10.0.0.1"), ip_key("10.0.0.1"));
        assert_ne!(ip_key("10.0.0.1"), ip_key("10.0.0.2"));
    }
}
