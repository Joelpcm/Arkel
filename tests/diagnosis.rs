mod common;

use common::{Panel, code, create, panel, until};
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use std::io::{Cursor, Read};

/// Stands in for the sites that the check-up looks at.
async fn site(url: &str, answer: Value) {
    let listener = tokio::net::TcpListener::bind(url.strip_prefix("http://").unwrap()).await.unwrap();
    let router = axum::Router::new().fallback(move || {
        let answer = answer.clone();
        async { ([(header::DATE, "Mon, 01 Jan 2024 00:00:00 GMT")], axum::Json(answer)) }
    });
    tokio::spawn(async move { axum::serve(listener, router).await });
}

fn find<'a>(checks: &'a Value, id: &str) -> Option<(&'a str, &'a str)> {
    let check = checks.as_array().unwrap().iter().find(|check| check["id"] == id)?;
    Some((check["outcome"].as_str().unwrap(), check["says"].as_str().unwrap()))
}

async fn running(panel: &Panel, client: &common::Client) -> String {
    let id = create(client, json!({ "name": "Mi isla", "map": "TheIsland", "max_players": 5 })).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(client, &id, |view| view["phase"] == "running").await;
    // It has been open for a long time.
    panel.app.live.with(&id, |live| live.ready_at = Some(1));
    id
}

#[tokio::test]
async fn it_says_what_is_wrong() {
    let panel = panel().await;
    let client = panel.admin().await;
    let (_, checks) = client.get("/diagnosis").await;
    assert_eq!(find(&checks, "data"), Some(("ok", "fine")));
    assert_eq!(find(&checks, "game"), Some(("tip", "missing")));
    assert_eq!(find(&checks, "internet"), Some(("bad", "none")));
    assert_eq!(find(&checks, "listed"), None);

    let outside = &panel.app.config.outside;
    site(&outside.steam, json!({})).await;
    site(&outside.servers, json!([{ "Name": "Otro", "Port": 7777 }, { "Port": 1 }])).await;
    let id = running(&panel, &client).await;
    let (_, checks) = client.get("/diagnosis").await;
    assert_eq!(find(&checks, "internet"), None);
    assert_eq!(find(&checks, "epic"), Some(("warn", "silent")));
    assert_eq!(find(&checks, "clock"), Some(("warn", "off")));
    assert_eq!(find(&checks, "listed"), Some(("warn", "missing")));
    let map = checks.as_array().unwrap().iter().find(|check| check["id"] == "listed").unwrap();
    assert_eq!((&map["server"], &map["values"]), (&json!(id), &json!({ "name": "Mi isla", "port": 7777 })));

    // A week without copies.
    panel.app.db.with(|c| c.execute("UPDATE servers SET created_at = 1", [])).unwrap();
    let (_, checks) = client.get("/diagnosis").await;
    assert_eq!(find(&checks, "backup"), Some(("warn", "never")));
}

#[tokio::test]
async fn it_sees_a_map_in_the_list_of_the_game() {
    let panel = panel().await;
    let client = panel.admin().await;
    site(&panel.app.config.outside.servers, json!([{ "Name": "Mi isla", "Port": 7777, "IP": "1.2.3.4" }])).await;
    running(&panel, &client).await;
    assert_eq!(find(&client.get("/diagnosis").await.1, "listed"), Some(("ok", "there")));
}

#[tokio::test]
async fn the_support_file_has_no_secrets() {
    let panel = panel().await;
    let client = panel.admin().await;
    let webhook = "https://discord.com/api/webhooks/123456789012345678/abcdefghijklmnopqrstuvwxyz";
    let body = json!({ "webhook": webhook, "events": [], "language": "es" });
    assert_eq!(client.call(Method::PUT, "/settings/discord", body).await.0, StatusCode::NO_CONTENT);
    let id = running(&panel, &client).await;
    let change = json!({ "admin": "administrator1", "join": "abc" });
    client.call(Method::PUT, &format!("/servers/{id}/passwords"), change).await;
    let passwords = client.get(&format!("/servers/{id}/passwords")).await.1;
    let admin = passwords["admin"].as_str().unwrap().to_owned();
    panel.engine.print(&id, &format!("someone wrote {admin} from 83.45.1.2:5000 0002abcdef0123456789abcdef012345"));
    until(&client, &id, |_| panel.app.live.with(&id, |live| live.log.iter().any(|line| line.text.contains("wrote"))))
        .await;

    let answer = client.http.get(format!("{}/api/v1/support", panel.url)).header(header::COOKIE, &client.cookie);
    let answer = answer.send().await.unwrap();
    assert_eq!(answer.headers()[header::CONTENT_TYPE], "application/zip");
    let mut zip = zip::ZipArchive::new(Cursor::new(answer.bytes().await.unwrap())).unwrap();
    let (mut all, mut names) = (String::new(), Vec::new());
    for index in 0..zip.len() {
        let mut file = zip.by_index(index).unwrap();
        names.push(file.name().unwrap().into_owned());
        file.read_to_string(&mut all).unwrap();
    }
    for name in ["arkel.json", "diagnosis.json", "panel.log", &format!("servers/{id}/console.log")] {
        assert!(names.iter().any(|other| other == name), "{names:?}");
    }
    assert!(all.contains("Mi isla") && all.contains("wrote ******** from x.x.x.x:5000 0002ab…"), "{all}");
    for secret in [&admin, "ServerPassword=abc", "abcdefghijklmnopqrstuvwxyz", "83.45.1.2"] {
        assert!(!all.contains(secret), "{secret}");
    }

    let mut other = panel.client();
    client.post("/users", json!({ "username": "ana", "password": common::PASSWORD, "roles": [] })).await;
    other.sign_in("/auth/login", json!({ "username": "ana", "password": common::PASSWORD })).await;
    assert_eq!(code(&other.get("/support").await), "forbidden");
    assert_eq!(code(&other.get("/diagnosis").await), "forbidden");
}
