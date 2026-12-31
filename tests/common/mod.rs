//! Runs the whole panel on a free port with a temporary data directory and a
//! container engine that only exists in memory.
#![allow(dead_code)]

pub mod engine;

use arkel::{
    api,
    app::{self, App},
    config::{Config, NetworkMode, Outside},
    monitor, notify,
};
use engine::FakeEngine;
use parking_lot::Mutex;
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tempfile::TempDir;

pub struct Panel {
    pub app: App,
    pub url: String,
    pub dir: TempDir,
    pub engine: Arc<FakeEngine>,
}

pub fn config(dir: &TempDir) -> Config {
    Config {
        listen: "127.0.0.1:0".parse().unwrap(),
        data_dir: dir.path().into(),
        host_data_dir: dir.path().into(),
        podman_socket: "/nonexistent.sock".into(),
        image: "test".into(),
        network: NetworkMode::Host,
        https: true,
        secure_cookies: false,
        trust_proxy: false,
        game_user: None,
        install_space: 0,
        // Not there until a test creates it.
        backup_dir: Some(dir.path().join("elsewhere")),
        source_dir: Some("/home/ark/Arkel".into()),
        updates: true,
        discord: format!("http://127.0.0.1:{}", free_port()),
        curseforge: format!("http://127.0.0.1:{}", free_port()),
        outside: {
            let nowhere = || format!("http://127.0.0.1:{}", free_port());
            Outside { steam: nowhere(), epic: nowhere(), servers: nowhere(), address: nowhere() }
        },
    }
}

/// A port nobody is listening on.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

pub async fn panel() -> Panel {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(FakeEngine::new(dir.path()).await);
    let app = app::build(config(&dir), engine.clone()).unwrap();
    tokio::spawn(monitor::run(app.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let router = api::router(app.clone()).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, router).await });
    Panel { app, url, dir, engine }
}

pub const PASSWORD: &str = "a long password";

impl Panel {
    pub fn client(&self) -> Client {
        Client { http: reqwest::Client::new(), url: self.url.clone(), cookie: String::new() }
    }

    /// Create the first administrator and return a signed-in client.
    pub async fn admin(&self) -> Client {
        let code = self.app.setup_code.lock().clone().unwrap();
        let mut client = self.client();
        let body = json!({ "code": code, "username": "admin", "password": PASSWORD, "language": "es" });
        assert_eq!(client.sign_in("/setup", body).await.0, StatusCode::OK);
        client
    }
}

pub struct Client {
    pub http: reqwest::Client,
    pub url: String,
    pub cookie: String,
}

impl Client {
    pub async fn sign_in(&mut self, path: &str, body: Value) -> (StatusCode, Value) {
        let answer = self.http.post(format!("{}/api/v1{path}", self.url)).json(&body).send().await.unwrap();
        if let Some(cookie) = answer.headers().get(header::SET_COOKIE) {
            let cookie = cookie.to_str().unwrap();
            assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
            self.cookie = cookie.split(';').next().unwrap().into();
        }
        (answer.status(), answer.json().await.unwrap_or_default())
    }

    pub async fn call(&self, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
        let mut request =
            self.http.request(method, format!("{}/api/v1{path}", self.url)).header(header::COOKIE, &self.cookie);
        if !body.is_null() {
            request = request.json(&body);
        }
        let answer = request.send().await.unwrap();
        (answer.status(), answer.json().await.unwrap_or_default())
    }

    pub async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.call(Method::GET, path, Value::Null).await
    }
    pub async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::POST, path, body).await
    }
}

pub fn code(answer: &(StatusCode, Value)) -> &str {
    answer.1["error"]["code"].as_str().unwrap_or("")
}

pub async fn create(client: &Client, body: Value) -> String {
    let answer = client.post("/servers", body).await;
    assert_eq!(answer.0, StatusCode::CREATED, "{answer:?}");
    answer.1["id"].as_str().unwrap().into()
}

/// How long a wait in a test can last. GitHub's machines are much slower than
/// a desk and vary a lot: a few seconds were not always enough.
const PATIENCE: Duration = Duration::from_secs(30);

/// Wait until the server looks as expected.
pub async fn until(client: &Client, id: &str, what: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end {
        let (_, view) = client.get(&format!("/servers/{id}")).await;
        if what(&view) {
            return view;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never happened: {:#?}", client.get(&format!("/servers/{id}")).await);
}

/// Wait for the last operation to end and return it.
pub async fn finished(client: &Client) -> Value {
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end {
        let (_, list) = client.get("/operations").await;
        let last = list.as_array().unwrap().last().unwrap().clone();
        if last["status"] != "running" {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    // Which one, and in which step: a slow machine and a stuck operation look alike.
    panic!("operation never ended: {:#}", client.get("/operations").await.1);
}

/// Stands in for Discord.
pub async fn discord(panel: &Panel) -> Arc<Mutex<Vec<(String, Value)>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let copy = seen.clone();
    let listener =
        tokio::net::TcpListener::bind(panel.app.config.discord.strip_prefix("http://").unwrap()).await.unwrap();
    let router = axum::Router::new().fallback(move |uri: axum::http::Uri, axum::Json(body): axum::Json<Value>| {
        copy.lock().push((uri.path().to_owned(), body));
        async { StatusCode::NO_CONTENT }
    });
    tokio::spawn(async move { axum::serve(listener, router).await });
    tokio::spawn(notify::run(panel.app.clone()));
    seen
}
