mod common;

use arkel::events;
use common::{code, create, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

#[tokio::test]
async fn an_event_changes_the_running_map_and_leaves_no_trace() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(
        &client,
        json!({ "name": "A", "map": "TheIsland", "max_players": 5, "settings": { "XPMultiplier": "1.5" } }),
    )
    .await;
    let game = panel.dir.path().join(format!("servers/{id}/saved/Config/WindowsServer/GameUserSettings.ini"));
    let rate = || std::fs::read_to_string(&game).unwrap().lines().find(|l| l.starts_with("XP")).unwrap().to_owned();
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    assert_eq!(rate(), "XPMultiplier=1.5");
    tokio::spawn(events::run(panel.app.clone()));

    let path = format!("/servers/{id}/events");
    let now = chrono::Utc::now().timestamp();
    let mut event = json!({
        "name": "Fiesta", "effects": { "xp": 2, "breeding": 4 }, "minutes": 0,
        "when": { "kind": "once", "start": now - 60, "end": now + 3600 },
    });
    let mut bad = event.clone();
    bad["effects"] = json!({ "xp": 1 });
    assert_eq!(code(&client.post(&path, bad).await), "bad_effects");
    let mut bad = event.clone();
    bad["when"]["end"] = json!(now - 120);
    assert_eq!(code(&client.post(&path, bad).await), "bad_dates");

    let (status, made) = client.post(&path, event.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let on = |view: &Value| view["events"] == json!(["Fiesta"]) && view["needs_restart"] == false;
    until(&client, &id, |view| on(view) && view["phase"] == "running").await;
    assert_eq!(rate(), "XPMultiplier=3");
    // The server's own settings are the same as always.
    let (_, config) = client.get(&format!("/servers/{id}/settings")).await;
    assert!(config.to_string().contains("\"1.5\"") && !config.to_string().contains("BabyMature"), "{config}");
    let one = format!("{path}/{}", made["id"].as_str().unwrap());
    assert_eq!(code(&client.call(Method::DELETE, &one, Value::Null).await), "event_active");

    event["enabled"] = json!(false);
    assert_eq!(client.call(Method::PUT, &one, event).await.0, StatusCode::OK);
    let off = |view: &Value| view["events"] == json!([]) && view["needs_restart"] == false;
    until(&client, &id, |view| off(view) && view["phase"] == "running").await;
    assert_eq!(rate(), "XPMultiplier=1.5");
    assert_eq!(client.call(Method::DELETE, &one, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(client.get(&path).await.1, json!([]));
}

#[tokio::test]
async fn an_event_waits_for_a_stopped_map() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    tokio::spawn(events::run(panel.app.clone()));
    let now = chrono::Utc::now().timestamp();
    // Starts in five minutes and warns ten before.
    let event = json!({
        "name": "Fiesta", "effects": { "taming": 3 }, "minutes": 10,
        "when": { "kind": "once", "start": now + 300, "end": now + 3600 },
    });
    client.post(&format!("/servers/{id}/events"), event).await;
    until(&client, &id, |view| view["events"] == json!(["Fiesta"])).await;
    assert!(!panel.engine.running(&id));
}

#[tokio::test]
async fn wild_dinos_are_renewed_after_telling_the_players() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5, "language": "en" })).await;
    let wipe = format!("/servers/{id}/wipe-dinos");
    assert_eq!(code(&client.post(&wipe, Value::Null).await), "not_ready");
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    assert_eq!(client.post(&wipe, Value::Null).await.0, StatusCode::NO_CONTENT);
    let sent = panel.engine.commands.lock().clone();
    assert!(sent.iter().any(|text| text.starts_with("ServerChat Wild dinos")), "{sent:?}");
    assert_eq!(sent.last().unwrap(), "DestroyWildDinos");
}

#[tokio::test]
async fn the_players_are_told_once_about_the_event() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let now = chrono::Utc::now().timestamp();
    let event = json!({
        "name": "Fiesta", "effects": { "xp": 2, "harvest": 1.5 }, "minutes": 0,
        "when": { "kind": "once", "start": now - 60, "end": now + 5 * 3600 + 60 },
    });
    client.post(&format!("/servers/{id}/events"), event).await;
    tokio::spawn(events::run(panel.app.clone()));
    until(&client, &id, |view| view["events"] == json!(["Fiesta"])).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    *panel.engine.players.lock() = "0. Bob, 0002aabbccddeeff00112233445566".into();
    panel.app.live.with(&id, |live| (live.ready_at, live.players_at) = (Some(now - 100), 0));
    // Two turns.
    tokio::time::sleep(std::time::Duration::from_secs(12)).await;
    let sent = panel.engine.commands.lock().clone();
    let told: Vec<_> = sent.iter().filter(|text| text.contains("Fiesta")).collect();
    assert_eq!(told, ["ServerChat Fiesta: experiencia x2, recoleccion x1.5. Termina en 5 horas."], "{sent:?}");
}

#[tokio::test]
async fn an_event_brings_a_mod_and_keeps_what_it_left() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    client.call(Method::PUT, &format!("/servers/{id}/mods"), json!({ "mods": [7] })).await;
    let extra = json!({ "extra_args": ["-PassiveMods=5"] });
    assert_eq!(client.call(Method::PATCH, &format!("/servers/{id}"), extra).await.0, StatusCode::OK);
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    tokio::spawn(events::run(panel.app.clone()));
    let mods = || {
        let args = panel.engine.containers.lock()[&id].spec.args.clone();
        args.into_iter().filter(|arg| arg.to_lowercase().contains("mods=")).collect::<Vec<_>>()
    };
    assert_eq!(mods(), ["-mods=7", "-passivemods=5"]);

    let path = format!("/servers/{id}/events");
    let now = chrono::Utc::now().timestamp();
    let mut event = json!({
        "name": "Navidad", "mods": [927090, 7], "minutes": 0,
        "when": { "kind": "once", "start": now - 60, "end": now + 3600 },
    });
    let mut bad = event.clone();
    bad["mods"] = json!([]);
    assert_eq!(code(&client.post(&path, bad).await), "bad_effects");
    let mut bad = event.clone();
    bad["mods"] = json!((1..=11).collect::<Vec<u64>>());
    assert_eq!(code(&client.post(&path, bad).await), "too_many_event_mods");

    let (status, made) = client.post(&path, event.clone()).await;
    assert_eq!((status, &made["ran"], &made["keep"]), (StatusCode::CREATED, &json!(false), &json!(true)));
    let ready = |view: &Value, names: Value| {
        view["events"] == names && view["needs_restart"] == false && view["phase"] == "running"
    };
    until(&client, &id, |view| ready(view, json!(["Navidad"]))).await;
    assert_eq!(mods(), ["-mods=7,927090", "-passivemods=5"]);

    // Over: what it brought stays, unless told otherwise.
    let one = format!("{path}/{}", made["id"].as_str().unwrap());
    event["enabled"] = json!(false);
    assert_eq!(client.call(Method::PUT, &one, event.clone()).await.1["ran"], true);
    until(&client, &id, |view| ready(view, json!([]))).await;
    assert_eq!(mods(), ["-mods=7", "-passivemods=927090,5"]);
    event["keep"] = json!(false);
    client.call(Method::PUT, &one, event).await;
    until(&client, &id, |view| view["needs_restart"] == true).await;
}
