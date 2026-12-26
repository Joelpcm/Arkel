mod common;

use common::{Client, PASSWORD, Panel, code, create, panel};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

async fn sign_in(panel: &Panel, name: &str) -> Client {
    let mut client = panel.client();
    let body = json!({ "username": name, "password": PASSWORD });
    assert_eq!(client.sign_in("/auth/login", body).await.0, StatusCode::OK);
    client
}

async fn user(admin: &Client, name: &str, roles: Value) -> String {
    let (status, body) = admin.post("/users", json!({ "username": name, "password": PASSWORD, "roles": roles })).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn roles_reach_only_their_servers() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let a = create(&admin, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let b = create(&admin, json!({ "name": "B", "map": "Ragnarok", "max_players": 5 })).await;
    let id = user(&admin, "ana", json!([{ "role": "operator", "server": a }, { "role": "viewer", "server": b }])).await;
    let ana = sign_in(&panel, "ana").await;

    assert_eq!(ana.get("/servers").await.1.as_array().unwrap().len(), 2);
    let task = json!({ "action": { "kind": "restart", "minutes": 0 }, "schedule": "0 5 * * *", "timezone": "UTC" });
    for (method, path, body, on_a, on_b) in [
        (Method::POST, "backups", json!({}), 202, 403),
        (Method::GET, "backups", Value::Null, 200, 200),
        (Method::GET, "passwords", Value::Null, 403, 403),
        (Method::PATCH, "settings", json!({}), 403, 403),
        (Method::POST, "tasks", task, 403, 403),
        (Method::POST, "imports", json!({}), 403, 403),
        (Method::DELETE, "", Value::Null, 403, 403),
    ] {
        for (server, expected) in [(&a, on_a), (&b, on_b)] {
            let path = format!("/servers/{server}/{path}");
            let answer = ana.call(method.clone(), path.trim_end_matches('/'), body.clone()).await;
            assert_eq!(answer.0.as_u16(), expected, "{method} {path} {answer:?}");
        }
    }
    for path in ["/users", "/roles", "/audit", "/settings"] {
        assert_eq!(ana.get(path).await.0, StatusCode::FORBIDDEN, "{path}");
    }
    assert_eq!(ana.post("/clusters", json!({ "name": "x", "servers": [] })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(ana.post("/game/update", json!({})).await.0, StatusCode::FORBIDDEN);

    // Changes apply to sessions that are already open.
    let change = json!({ "roles": [{ "role": "viewer", "server": b }] });
    assert_eq!(admin.call(Method::PATCH, &format!("/users/{id}"), change).await.0, StatusCode::OK);
    assert_eq!(ana.get(&format!("/servers/{a}")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(admin.call(Method::PATCH, &format!("/users/{id}"), json!({ "active": false })).await.0, StatusCode::OK);
    assert_eq!(ana.get("/servers").await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn nobody_gives_more_than_they_have() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let me = admin.get("/auth/me").await.1["id"].as_str().unwrap().to_owned();
    let role = json!({ "name": "Encargado", "permissions": ["users.manage", "servers.power"] });
    let (status, role) = admin.post("/roles", role).await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(role["permissions"].to_string().contains("servers.view"), "implied");
    let role = role["id"].as_str().unwrap();
    let boss = user(&admin, "boss", json!([{ "role": role, "server": null }])).await;
    let client = sign_in(&panel, "boss").await;

    let everything = json!([{ "role": "admin", "server": null }]);
    let new = json!({ "username": "mole", "password": PASSWORD, "roles": everything });
    assert_eq!(code(&client.post("/users", new).await), "more_than_you");
    let own = format!("/users/{boss}");
    assert_eq!(code(&client.call(Method::PATCH, &own, json!({ "roles": everything })).await), "more_than_you");
    let admin_path = format!("/users/{me}");
    let takeover = json!({ "password": "stolen password" });
    assert_eq!(code(&client.call(Method::PATCH, &admin_path, takeover).await), "more_than_you");
    assert_eq!(code(&client.call(Method::DELETE, &admin_path, Value::Null).await), "more_than_you");
    let grow = json!({ "name": "Encargado", "permissions": ["users.manage", "audit.view"] });
    assert_eq!(code(&client.call(Method::PUT, &format!("/roles/{role}"), grow).await), "more_than_you");
    assert_eq!(
        code(&client.call(Method::PUT, "/roles/operator", json!({ "name": "x", "permissions": [] })).await),
        "more_than_you"
    );
    assert_eq!(
        code(&client.call(Method::PUT, "/roles/admin", json!({ "name": "x", "permissions": [] })).await),
        "fixed_role"
    );
    // What they do have, they can give.
    user(&client, "helper", json!([{ "role": role, "server": null }])).await;

    // The last administrator stays.
    assert_eq!(code(&admin.call(Method::PATCH, &admin_path, json!({ "roles": [] })).await), "last_admin");
    assert_eq!(code(&admin.call(Method::PATCH, &admin_path, json!({ "active": false })).await), "yourself");
    assert_eq!(code(&admin.call(Method::DELETE, &admin_path, Value::Null).await), "yourself");

    assert_eq!(admin.call(Method::DELETE, &own, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(client.get("/servers").await.0, StatusCode::UNAUTHORIZED);
    let (_, log) = admin.get("/audit?group=user").await;
    assert_eq!((&log[0]["action"], &log[0]["detail"]), (&json!("user.delete"), &json!("boss")));
    let (_, log) = admin.get("/audit?username=BOSS").await;
    assert_eq!((log.as_array().unwrap().len(), &log[1]["action"]), (2, &json!("auth.login")));
    let before = log[0]["id"].as_i64().unwrap();
    assert_eq!(admin.get(&format!("/audit?username=boss&before={before}")).await.1.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn sessions_can_be_closed() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let other = sign_in(&panel, "admin").await;
    let (_, list) = admin.get("/auth/sessions").await;
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 2);
    let away = list.iter().find(|session| session["current"] == false).unwrap()["id"].as_str().unwrap();
    assert_eq!(code(&admin.call(Method::DELETE, "/auth/sessions/%25", Value::Null).await), "");
    assert_eq!(other.get("/auth/me").await.0, StatusCode::OK);
    admin.call(Method::DELETE, &format!("/auth/sessions/{away}"), Value::Null).await;
    assert_eq!(other.get("/auth/me").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(admin.get("/auth/me").await.0, StatusCode::OK);
}

#[tokio::test]
async fn an_event_with_mods_needs_the_mods_permission() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let id = create(&admin, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let role = json!({ "name": "Eventos", "permissions": ["tasks.edit", "config.edit", "servers.power"] });
    let role = admin.post("/roles", role).await.1["id"].clone();
    user(&admin, "ana", json!([{ "role": role, "server": id }])).await;
    let ana = sign_in(&panel, "ana").await;
    let path = format!("/servers/{id}/events");
    let event = |mods: Value| {
        json!({
            "name": "Navidad", "effects": { "xp": 2 }, "mods": mods, "minutes": 5,
            "when": { "kind": "once", "start": 4_000_000_000_i64, "end": 4_000_100_000_i64 },
        })
    };
    assert_eq!(ana.post(&path, event(json!([1]))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(ana.post(&path, event(json!([]))).await.0, StatusCode::CREATED);
    let made = admin.post(&path, event(json!([1]))).await.1;
    let one = format!("{path}/{}", made["id"].as_str().unwrap());
    assert_eq!(ana.call(Method::PUT, &one, event(json!([1]))).await.0, StatusCode::OK, "the mods stay as they were");
    assert_eq!(ana.call(Method::PUT, &one, event(json!([1, 2]))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(ana.get(&format!("/servers/{id}/tribe-log")).await.0, StatusCode::FORBIDDEN);
}
