mod common;

use common::{Client, PASSWORD, Panel, code, create, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

const JOEL: &str = "0002fa4e000000000000000000000001";
const ANA: &str = "0002fa4e000000000000000000000002";

fn joins(panel: &Panel, id: &str, name: &str, player: &str, seconds: i64) {
    let at = chrono::Utc::now() - chrono::TimeDelta::seconds(seconds);
    let at = (at.format("%Y.%m.%d-%H.%M.%S"), at.format("%Y.%m.%d_%H.%M.%S"));
    let line = format!("[{}:000][216]{}: {name} [UniqueNetId:{player} Platform:None] joined this ARK!", at.0, at.1);
    panel.engine.print(id, &line);
}

/// What the panel has said since the last time.
async fn said(panel: &Panel, count: usize) -> Vec<String> {
    if count == 0 {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    for _ in 0..60 {
        if panel.engine.commands.lock().len() >= count {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let all = std::mem::take(&mut *panel.engine.commands.lock());
    all.iter().filter_map(|command| command.strip_prefix("ServerChat ")).map(str::to_owned).collect()
}

async fn save(client: &Client, id: &str, settings: Value) -> (StatusCode, Value) {
    client.call(Method::PUT, &format!("/servers/{id}/welcome"), settings).await
}

#[tokio::test]
async fn players_are_greeted_when_they_come_in() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "Isla ñ", "map": "TheIsland", "max_players": 5 })).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    let path = format!("/servers/{id}/welcome");
    let (_, off) = client.get(&path).await;
    assert_eq!((&off["enabled"], &off["daily"], &off["delay"]), (&json!(false), &json!(true), &json!(20)));

    // Ana was here before the welcome existed.
    let known = "INSERT INTO players (server_id, player_id, name, first_at, last_at, played, visits)
                 VALUES (?1, ?2, 'Ana', 1, 1, 0, 3)";
    panel.app.db.with(|c| c.execute(known, [&id, ANA])).unwrap();
    let settings = json!({
        "enabled": true, "daily": true, "delay": 0,
        "known": ["Hola otra vez, {jugador}"],
        "new": ["¡Bienvenido a {servidor} ({mapa}), {player}!", " ", "Somos {conectados}.", "Reinicio en {reinicio}."],
    });
    let (status, saved) = save(&client, &id, settings.clone()).await;
    assert_eq!((status, saved["new"].as_array().unwrap().len()), (StatusCode::OK, 3));

    panel.engine.commands.lock().clear();
    *panel.engine.players.lock() = format!("0. {{mapa}} Joel, {JOEL}");
    joins(&panel, &id, "{mapa} Joel", JOEL, 0);
    // There is no restart planned: that line has nothing to say.
    assert_eq!(said(&panel, 2).await, ["Bienvenido a Isla n (The Island), {mapa} Joel!", "Somos 1."]);
    // The connection went down and came back.
    joins(&panel, &id, "{mapa} Joel", JOEL, 0);
    assert_eq!(said(&panel, 0).await, [""; 0]);

    *panel.engine.players.lock() = format!("0. Joel, {JOEL}\n1. Ana, {ANA}");
    joins(&panel, &id, "Ana", ANA, 0);
    assert_eq!(said(&panel, 1).await, ["Hola otra vez, Ana"]);
    // A line from before the panel was opened.
    let clear = || panel.app.db.with(|c| c.execute("UPDATE players SET greeted_at = NULL", [])).unwrap();
    clear();
    joins(&panel, &id, "Ana", ANA, 600);
    assert_eq!(said(&panel, 0).await, [""; 0]);

    let off = json!({ "enabled": false, "daily": true, "delay": 0, "known": ["x"], "new": [] });
    save(&client, &id, off).await;
    joins(&panel, &id, "Ana", ANA, 0);
    assert_eq!(said(&panel, 0).await, [""; 0]);

    // To see it before saving it.
    assert_eq!(client.post(&path, settings).await.0, StatusCode::NO_CONTENT);
    assert_eq!(said(&panel, 2).await[0], "Bienvenido a Isla n (The Island), admin!");
}

#[tokio::test]
async fn what_the_welcome_says_is_checked() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let with = |known: Value| json!({ "enabled": true, "daily": false, "delay": 5, "known": known, "new": [] });
    assert_eq!(code(&save(&client, &id, with(json!([" "]))).await), "empty_welcome");
    assert_eq!(code(&save(&client, &id, with(json!(["a\nDoExit"]))).await), "bad_welcome");
    assert_eq!(save(&client, &id, with(json!(["Hola"]))).await.0, StatusCode::OK);
    // The map is closed.
    assert!(client.post(&format!("/servers/{id}/welcome"), with(json!(["a"]))).await.0.is_client_error());

    let copy = json!({ "name": "B", "tasks": true });
    let (status, other) = client.post(&format!("/servers/{id}/copy"), copy).await;
    assert!(status.is_success(), "{other}");
    let (_, copied) = client.get(&format!("/servers/{}/welcome", other["id"].as_str().unwrap())).await;
    assert_eq!((&copied["enabled"], &copied["known"]), (&json!(true), &json!(["Hola"])));

    let body = json!({ "username": "mira", "password": PASSWORD, "roles": [{ "role": "viewer", "server": null }] });
    assert!(client.post("/users", body).await.0.is_success());
    let mut other = panel.client();
    other.sign_in("/auth/login", json!({ "username": "mira", "password": PASSWORD })).await;
    assert_eq!(save(&other, &id, with(json!(["Hola"]))).await.0, StatusCode::FORBIDDEN);
}
