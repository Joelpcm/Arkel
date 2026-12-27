mod common;

use common::{Client, Panel, code, create, finished, panel, until};
use futures_util::{SinkExt, StreamExt};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

fn island() -> Value {
    json!({ "name": "Isla ñ", "map": "TheIsland", "max_players": 20, "join_password": "entra",
            "settings": { "XPMultiplier": "3", "ServerPVE": "True", "MatingIntervalMultiplier": "0.5" } })
}

async fn started(panel: &Panel, client: &Client) -> String {
    let id = create(client, island()).await;
    assert_eq!(client.post(&format!("/servers/{id}/start"), Value::Null).await.0, StatusCode::ACCEPTED);
    until(client, &id, |view| view["phase"] == "running").await;
    assert!(panel.engine.running(&id));
    id
}

#[tokio::test]
async fn create_installs_configures_and_starts() {
    let panel = panel().await;
    let client = panel.admin().await;
    *panel.engine.players.lock() = "0. Joel, 0002abc".into();
    let id = started(&panel, &client).await;

    assert_eq!(finished(&client).await["status"], "done");
    assert_eq!(*panel.engine.jobs.lock(), ["install install"]);
    let view = until(&client, &id, |view| view["players"][0]["name"] == "Joel" && view["cpu"] == 42.0).await;
    assert_eq!((&view["version"], &view["needs_restart"]), (&json!("104.13"), &json!(false)));

    let live = panel.dir.path().join(format!("servers/{id}/saved/Config/WindowsServer"));
    let user = std::fs::read_to_string(live.join("GameUserSettings.ini")).unwrap();
    let lines = ["SessionName=Isla ñ", "ServerPassword=entra", "XPMultiplier=3", "ServerPVE=True", "RCONEnabled=True"];
    // Without it the server did not show in the list of unofficial servers.
    for line in lines.into_iter().chain(["[Internationalization]", "Culture=en"]) {
        assert!(user.lines().any(|l| l == line), "{line} not in\n{user}");
    }
    assert!(std::fs::read_to_string(live.join("Game.ini")).unwrap().contains("MatingIntervalMultiplier=0.5"));

    // Passwords reach the game only through its files.
    let (_, secrets) = client.get(&format!("/servers/{id}/passwords")).await;
    let admin = secrets["admin"].as_str().unwrap();
    assert!(admin.len() >= 16 && user.contains(admin));
    let spec = panel.engine.containers.lock()[&id].spec.clone();
    assert!(!format!("{spec:?}").contains(admin) && !format!("{spec:?}").contains("entra"));
    assert!(!view.to_string().contains("entra"));
    assert_eq!(spec.args[..2], ["TheIsland_WP?listen", "-port=7777"]);
    assert!(spec.mounts[0].read_only && spec.mounts[1..].iter().all(|mount| !mount.read_only));

    // A second map shares the installation and gets its own ports.
    let other = create(&client, island()).await;
    let (_, other) = client.get(&format!("/servers/{other}")).await;
    assert_eq!((&other["game_port"], &other["rcon_port"]), (&json!(7779), &json!(27022)));
}

#[tokio::test]
async fn stop_saves_first_and_refuses_to_lose_the_world() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = started(&panel, &client).await;
    let stop = format!("/servers/{id}/stop");

    *panel.engine.save_fails.lock() = true;
    client.post(&stop, Value::Null).await;
    assert_eq!(finished(&client).await["error"][0], "save_failed");
    assert!(panel.engine.running(&id));
    until(&client, &id, |view| view["phase"] == "running").await;

    *panel.engine.save_fails.lock() = false;
    client.post(&stop, Value::Null).await;
    let view = until(&client, &id, |view| view["phase"] == "stopped").await;
    assert_eq!((&view["failure"], &view["players"]), (&Value::Null, &json!([])));
    assert_eq!(finished(&client).await["status"], "done");

    // Restart, edit while running, and force.
    client.post(&format!("/servers/{id}/restart"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    let changed = client.call(Method::PATCH, &format!("/servers/{id}"), json!({ "max_players": 5 })).await;
    assert_eq!((&changed.1["max_players"], &changed.1["needs_restart"]), (&json!(5), &json!(true)));
    assert_eq!(client.post(&format!("/servers/{id}/kill"), Value::Null).await.0, StatusCode::NO_CONTENT);
    let view = until(&client, &id, |view| view["phase"] == "stopped").await;
    assert_eq!(view["failure"], Value::Null);
}

#[tokio::test]
async fn a_map_that_is_loading_can_be_stopped() {
    let panel = panel().await;
    let client = panel.admin().await;
    *panel.engine.hangs.lock() = true;
    *panel.engine.save_fails.lock() = true;
    let id = create(&client, island()).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "starting").await;
    finished(&client).await;
    client.post(&format!("/servers/{id}/stop"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "stopped").await;
}

#[tokio::test]
async fn crashes_are_noticed_and_scheduled_again() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = started(&panel, &client).await;
    // Asking to start it twice does not stop the panel from watching it.
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    assert_eq!(finished(&client).await["error"][0], "already_running");
    panel.engine.end(&id, 10);
    panel.app.live.wake();
    let view = until(&client, &id, |view| view["phase"] == "crashed").await;
    assert_eq!(view["failure"]["reason"], "ended");
    let wait = view["failure"]["retry_at"].as_i64().unwrap() - view["failure"]["at"].as_i64().unwrap();
    assert_eq!(wait, 10);
    // Stopping cancels the retry.
    client.post(&format!("/servers/{id}/stop"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "stopped" && view["failure"].is_null()).await;

    client.call(Method::PATCH, &format!("/servers/{id}"), json!({ "auto_restart": false })).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    panel.engine.end(&id, 10);
    panel.app.live.wake();
    let view = until(&client, &id, |view| view["phase"] == "crashed").await;
    assert_eq!(view["failure"]["retry_at"], Value::Null);
}

#[tokio::test]
async fn a_failed_download_says_why() {
    let panel = panel().await;
    let client = panel.admin().await;
    *panel.engine.job_log.lock() = vec!["ERROR! Failed to install app '2430930' (Disk write failure)"];
    let id = create(&client, island()).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    let end = finished(&client).await;
    assert_eq!(end["error"][0], "engine");
    assert!(end["error"][1].as_str().unwrap().contains("Disk write failure"));
    until(&client, &id, |view| view["phase"] == "stopped").await;
}

#[tokio::test]
async fn invalid_servers_are_refused() {
    let panel = panel().await;
    let client = panel.admin().await;
    for (change, expected) in [
        (json!({ "name": " " }), "bad_name"),
        (json!({ "name": "a\nb" }), "bad_name"),
        (json!({ "map": "../../etc" }), "bad_map"),
        (json!({ "max_players": 0 }), "bad_players"),
        (json!({ "memory_mb": 512 }), "bad_memory"),
        (json!({ "cpu_limit": 20 }), "bad_cpu"),
        (json!({ "game_port": 80 }), "bad_port"),
        (json!({ "admin_password": "a?b=c d\"" }), "bad_password"),
        (json!({ "settings": { "ServerAdminPassword": "x" } }), "unknown_setting"),
        (json!({ "settings": { "XPMultiplier": "3\n[X]" } }), "bad_setting"),
        (json!({ "settings": { "XPMultiplier": "0" } }), "out_of_range"),
        (json!({ "settings": { "PerLevelStatsMultiplier_DinoWild[0]": "0" } }), "out_of_range"),
    ] {
        let mut body = island();
        body.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        assert_eq!(code(&client.post("/servers", body).await), expected, "{change}");
    }
    assert_eq!(client.get("/servers").await.1, json!([]));

    let id = create(&client, island()).await;
    let path = format!("/servers/{id}");
    let mut body = island();
    body["game_port"] = json!(7777);
    assert_eq!(code(&client.post("/servers", body).await), "port_taken");
    for arg in ["-port=1", "-NoBattlEye", "no-dash", "-x;reboot", "-a b"] {
        let answer = client.call(Method::PATCH, &path, json!({ "extra_args": [arg] })).await;
        assert_eq!(code(&answer), "bad_argument", "{arg}");
    }
    let answer = client.call(Method::PATCH, &path, json!({ "extra_args": ["-ForceRespawnDinos"] })).await;
    assert_eq!(answer.0, StatusCode::OK);
}

#[tokio::test]
async fn deleting_needs_a_stopped_server() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = started(&panel, &client).await;
    finished(&client).await;
    let path = format!("/servers/{id}");
    assert_eq!(code(&client.call(Method::DELETE, &path, Value::Null).await), "running");
    client.post(&format!("{path}/kill"), Value::Null).await;
    assert_eq!(client.call(Method::DELETE, &path, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert!(!panel.dir.path().join("servers").join(&id).exists());
    assert_eq!(client.get(&path).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_socket_sends_a_snapshot_changes_and_the_console() {
    use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
    let panel = panel().await;
    let client = panel.admin().await;
    let url = format!("{}/api/v1/ws", panel.url.replace("http", "ws"));
    assert!(tokio_tungstenite::connect_async(url.as_str()).await.is_err());
    let request = |origin: &str| {
        let mut request = url.as_str().into_client_request().unwrap();
        request.headers_mut().insert("cookie", client.cookie.parse().unwrap());
        request.headers_mut().insert("origin", origin.parse().unwrap());
        request
    };
    assert!(tokio_tungstenite::connect_async(request("http://evil.example")).await.is_err());
    let (mut socket, _) = tokio_tungstenite::connect_async(request(&panel.url)).await.unwrap();

    let mut next = async |kind: &str| loop {
        let message = tokio::time::timeout(Duration::from_secs(10), socket.next()).await.expect(kind).unwrap().unwrap();
        let Message::Text(text) = message else { continue };
        let value: Value = serde_json::from_str(&text).unwrap();
        if value["type"] == kind {
            break value["data"].clone();
        }
    };
    let snapshot = next("snapshot").await;
    assert_eq!(snapshot["servers"], json!([]));
    // The cores of the machine come every few seconds; none yet.
    assert_eq!(snapshot["cores"], json!([]));
    let id = started(&panel, &client).await;
    assert_eq!(next("server").await["id"], json!(id));
    assert_eq!(next("operation").await["kind"], "start");
    drop(next);
    socket.send(Message::text(json!({ "console": id }).to_string())).await.unwrap();
    let mut got = String::new();
    while !got.contains("\"line\"") {
        got = socket.next().await.unwrap().unwrap().to_string();
        if got.contains("\"console\"") {
            assert!(got.contains("[arkel] starting"));
            panel.engine.print(&id, "hello");
        }
    }
    assert!(got.contains("hello"));
}

#[tokio::test]
async fn a_map_can_use_only_some_cores() {
    let panel = panel().await;
    let client = panel.admin().await;
    let mut body = island();
    body["cpu_limit"] = json!(150);
    let id = create(&client, body).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    let view = until(&client, &id, |view| view["phase"] == "running").await;
    assert_eq!(view["cpu_limit"], 150);
    assert_eq!(panel.engine.containers.lock()[&id].spec.cpu_limit, 150);
    let changed = client.call(Method::PATCH, &format!("/servers/{id}"), json!({ "cpu_limit": 0 })).await;
    assert_eq!((&changed.1["cpu_limit"], &changed.1["needs_restart"]), (&json!(0), &json!(true)));
    assert!(client.get("/game").await.1["cpus"].as_u64().unwrap() >= 1);
}
