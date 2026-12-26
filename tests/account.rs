mod common;

use common::{PASSWORD, code, panel};
use reqwest::{Method, StatusCode, header};
use serde_json::json;

#[tokio::test]
async fn first_start_needs_the_code_and_happens_once() {
    let panel = panel().await;
    let mut guest = panel.client();
    assert_eq!(guest.get("/status").await.1["setup_needed"], true);

    let body = |code: &str, password: &str| json!({ "code": code, "username": "admin", "password": password, "language": "es" });
    assert_eq!(code(&guest.sign_in("/setup", body("nope", PASSWORD)).await), "bad_setup_code");
    let right = panel.app.setup_code.lock().clone().unwrap();
    assert_eq!(code(&guest.sign_in("/setup", body(&right, "short")).await), "weak_password");

    let admin = panel.admin().await;
    assert_eq!(admin.get("/auth/me").await.1["username"], "admin");
    assert_eq!(guest.get("/status").await.1["setup_needed"], false);
    assert_eq!(code(&guest.sign_in("/setup", body(&right, PASSWORD)).await), "already_set_up");
}

#[tokio::test]
async fn login_logout_and_throttling() {
    let panel = panel().await;
    panel.admin().await;
    let mut user = panel.client();
    assert_eq!(user.get("/auth/me").await.0, StatusCode::UNAUTHORIZED);

    let login = |password: &str| json!({ "username": "Admin", "password": password });
    assert_eq!(user.sign_in("/auth/login", login(PASSWORD)).await.0, StatusCode::OK);
    assert_eq!(user.post("/auth/logout", json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(user.get("/auth/me").await.0, StatusCode::UNAUTHORIZED);

    for _ in 0..5 {
        assert_eq!(code(&user.sign_in("/auth/login", login("wrong")).await), "bad_login");
    }
    // Also the right password has to wait now.
    assert_eq!(user.sign_in("/auth/login", login(PASSWORD)).await.0, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn changing_the_password_closes_other_sessions() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let mut other = panel.client();
    other.sign_in("/auth/login", json!({ "username": "admin", "password": PASSWORD })).await;

    let change = |current: &str| json!({ "current_password": current, "new_password": "another password" });
    assert_eq!(code(&admin.call(Method::PATCH, "/auth/me", change("bad")).await), "bad_current_password");
    assert_eq!(admin.call(Method::PATCH, "/auth/me", change(PASSWORD)).await.0, StatusCode::OK);
    assert_eq!(admin.get("/auth/me").await.0, StatusCode::OK);
    assert_eq!(other.get("/auth/me").await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn changes_from_other_sites_are_refused() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let send = |origin: String| {
        admin
            .http
            .post(format!("{}/api/v1/auth/logout", panel.url))
            .header(header::COOKIE, &admin.cookie)
            .header(header::ORIGIN, origin)
            .send()
    };
    assert_eq!(send("http://evil.test".into()).await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(send(panel.url.clone()).await.unwrap().status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn unknown_routes_and_bodies_answer_with_json_errors() {
    let panel = panel().await;
    let admin = panel.admin().await;
    assert_eq!(code(&admin.get("/nothing").await), "not_found");
    assert_eq!(code(&admin.post("/auth/login", json!({ "user": 1 })).await), "bad_request");
}
