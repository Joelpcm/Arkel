//! Runs the whole panel on a free port with a temporary data directory and a
//! container engine that only exists in memory.
#![allow(dead_code)]

pub mod engine;

use arkel::{
    api,
    app::{self, App},
    config::{Config, NetworkMode},
    monitor,
};
use engine::FakeEngine;
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use std::{net::SocketAddr, sync::Arc};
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
        secure_cookies: false,
        trust_proxy: false,
        game_user: None,
        install_space: 0,
    }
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
