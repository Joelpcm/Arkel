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

/// What the app on the phone shows for a secret written in base 32.
fn app_code(secret: &str, ago: i64) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    let bits: String =
        secret.bytes().map(|c| format!("{:05b}", if c < b'A' { c - b'2' + 26 } else { c - b'A' })).collect();
    let key: Vec<u8> =
        (0..bits.len() / 8).map(|at| u8::from_str_radix(&bits[at * 8..at * 8 + 8], 2).unwrap()).collect();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let mut mac = Hmac::<sha1::Sha1>::new_from_slice(&key).unwrap();
    mac.update(&(now / 30 - ago).to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let at = (hash[19] & 15) as usize;
    let number = u32::from_be_bytes(hash[at..at + 4].try_into().unwrap()) & 0x7fff_ffff;
    format!("{:06}", number % 1_000_000)
}

#[tokio::test]
async fn signing_in_with_a_second_step() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let mut other = panel.client();
    let login = |extra: &str| json!({ "username": "admin", "password": PASSWORD, "code": extra });
    assert_eq!(other.sign_in("/auth/login", login("")).await.0, StatusCode::OK);

    assert_eq!(code(&admin.post("/auth/two-factor", json!({ "password": "bad" })).await), "bad_current_password");
    let (status, start) = admin.post("/auth/two-factor", json!({ "password": PASSWORD })).await;
    assert_eq!(status, StatusCode::OK);
    assert!(start["path"].as_str().unwrap().starts_with("M0 0h1v1"));
    let secret = start["secret"].as_str().unwrap();
    // Nothing changes until the app is known to work.
    assert_eq!(code(&admin.post("/auth/two-factor/confirm", json!({ "code": "abc" })).await), "bad_code");
    assert_eq!(panel.client().sign_in("/auth/login", login("")).await.0, StatusCode::OK);
    let first = app_code(secret, 1);
    let (status, recovery) = admin.post("/auth/two-factor/confirm", json!({ "code": first })).await;
    assert_eq!((status, recovery.as_array().unwrap().len()), (StatusCode::OK, 10));
    assert_eq!(other.get("/auth/me").await.0, StatusCode::UNAUTHORIZED, "the other sessions are closed");
    assert_eq!(admin.get("/auth/two-factor").await.1, json!({ "active": true, "recovery_left": 10 }));
    assert_eq!(code(&admin.post("/auth/two-factor", json!({ "password": PASSWORD })).await), "two_factor_active");

    assert_eq!(code(&other.sign_in("/auth/login", login("")).await), "code_needed");
    assert_eq!(code(&other.sign_in("/auth/login", login(&first)).await), "bad_code", "each one works once");
    let spaced = app_code(secret, 0);
    let spaced = format!("{} {}", &spaced[..3], &spaced[3..]);
    assert_eq!(other.sign_in("/auth/login", login(&spaced)).await.0, StatusCode::OK);
    let lost = recovery[3].as_str().unwrap().to_lowercase();
    assert_eq!(other.sign_in("/auth/login", login(&lost)).await.0, StatusCode::OK);
    assert_eq!(code(&other.sign_in("/auth/login", login(&lost)).await), "bad_code");
    assert_eq!(admin.get("/auth/two-factor").await.1["recovery_left"], 9);

    // Knowing the password is not enough to keep guessing.
    for _ in 0..4 {
        other.sign_in("/auth/login", login("000000")).await;
    }
    let blocked = other.sign_in("/auth/login", login(recovery[4].as_str().unwrap())).await;
    assert_eq!(blocked.0, StatusCode::TOO_MANY_REQUESTS);

    let stop = admin.post("/auth/two-factor/stop", json!({ "password": PASSWORD })).await;
    assert_eq!(stop.0, StatusCode::NO_CONTENT);
    assert_eq!(other.sign_in("/auth/login", login("")).await.0, StatusCode::OK);
}

#[tokio::test]
async fn somebody_who_lost_the_phone() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let new = json!({ "username": "maria", "password": PASSWORD, "roles": [{ "role": "viewer", "server": null }] });
    let id = admin.post("/users", new).await.1["id"].as_str().unwrap().to_owned();
    let mut maria = panel.client();
    let login = json!({ "username": "maria", "password": PASSWORD });
    maria.sign_in("/auth/login", login.clone()).await;
    let turn_on = async |maria: &common::Client| {
        let secret = maria.post("/auth/two-factor", json!({ "password": PASSWORD })).await.1;
        let first = app_code(secret["secret"].as_str().unwrap(), 0);
        // The last period used is kept: the next one is only valid later.
        panel.app.db.with(|c| c.execute("UPDATE users SET totp_step = 0", [])).unwrap();
        assert_eq!(maria.post("/auth/two-factor/confirm", json!({ "code": first })).await.0, StatusCode::OK);
    };
    turn_on(&maria).await;
    assert_eq!(code(&maria.sign_in("/auth/login", login.clone()).await), "code_needed");
    let (_, list) = admin.get("/users").await;
    assert_eq!((&list[0]["two_factor"], &list[1]["two_factor"]), (&json!(false), &json!(true)));
    let off = json!({ "two_factor": false });
    assert_eq!(admin.call(Method::PATCH, &format!("/users/{id}"), off).await.0, StatusCode::OK);
    assert_eq!(maria.sign_in("/auth/login", login).await.0, StatusCode::OK);

    turn_on(&maria).await;
    arkel::auth::reset_password(&panel.app.db, "maria", "another password").await.unwrap();
    let login = json!({ "username": "maria", "password": "another password" });
    assert_eq!(maria.sign_in("/auth/login", login).await.0, StatusCode::OK);
}
