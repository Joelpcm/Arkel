//! The copies that are made on their own before something changes a world.
mod common;

use arkel::{events, mods};
use common::{Client, Panel, create, finished, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime},
};

fn world(panel: &Panel, id: &str) -> PathBuf {
    panel.dir.path().join(format!("servers/{id}/saved/SavedArks/TheIsland_WP/TheIsland_WP.ark"))
}

/// The game saves `later` seconds from now, so that no copy is newer.
fn play(panel: &Panel, id: &str, later: u64) {
    let path = world(panel, id);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    if !path.exists() {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE game (x); INSERT INTO game VALUES (1);").unwrap();
    }
    let at = SystemTime::now() + Duration::from_secs(later);
    fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
}

async fn act(client: &Client, id: &str, what: &str) -> Value {
    let answer = client.post(&format!("/servers/{id}/{what}"), json!({ "minutes": 0 })).await;
    assert_eq!(answer.0, StatusCode::ACCEPTED, "{answer:?}");
    let end = finished(client).await;
    if what != "stop" && end["status"] == "done" {
        until(client, id, |view| view["phase"] == "running").await;
    }
    end
}

async fn load(client: &Client, id: &str, mods: &[u64]) {
    let answer = client.call(Method::PUT, &format!("/servers/{id}/mods"), json!({ "mods": mods })).await;
    assert_eq!(answer.0, StatusCode::OK, "{answer:?}");
}

/// Reason and note of every copy, the newest first.
async fn copies(client: &Client, id: &str) -> Vec<(String, String)> {
    let (_, list) = client.get(&format!("/servers/{id}/backups")).await;
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    list.as_array().unwrap().iter().map(|backup| (text(&backup["reason"]), text(&backup["note"]))).collect()
}

fn copy(reason: &str, note: &str) -> (String, String) {
    (reason.into(), note.into())
}

async fn island(client: &Client) -> String {
    create(client, json!({ "name": "Isla", "map": "TheIsland", "max_players": 5 })).await
}

#[tokio::test]
async fn the_world_is_copied_before_other_mods() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = island(&client).await;
    act(&client, &id, "start").await;
    // Nothing changes: a restart is only a restart.
    play(&panel, &id, 0);
    assert_eq!(act(&client, &id, "restart").await["status"], "done");
    assert!(copies(&client, &id).await.is_empty());

    // Copied while it is open, and only once.
    load(&client, &id, &[7]).await;
    assert_eq!(act(&client, &id, "restart").await["status"], "done");
    assert_eq!(copies(&client, &id).await, [copy("before_mods", "Nuevos: 7")]);

    // Without a copy the map stays open as it was.
    load(&client, &id, &[9]).await;
    let since = panel.engine.containers.lock()[&id].state.started_at;
    *panel.engine.save_fails.lock() = true;
    let end = act(&client, &id, "restart").await;
    assert_eq!(end["error"][0], "save_failed", "{end}");
    assert_eq!(panel.engine.containers.lock()[&id].state.started_at, since);
    assert_eq!(client.get(&format!("/servers/{id}")).await.1["phase"], "running");
    *panel.engine.save_fails.lock() = false;

    // Closed by hand: copied when it starts, if the game saved something.
    act(&client, &id, "stop").await;
    play(&panel, &id, 5);
    act(&client, &id, "start").await;
    assert_eq!(copies(&client, &id).await[0], copy("before_mods", "Nuevos: 9. Quitados: 7"));
    act(&client, &id, "stop").await;
    act(&client, &id, "start").await;
    assert_eq!(copies(&client, &id).await.len(), 2);

    // Unless told not to.
    let settings = json!({ "auto": false, "minutes": 0, "backup": false, "hour": null, "timezone": "UTC" });
    client.call(Method::PUT, "/settings/updates", settings).await;
    load(&client, &id, &[]).await;
    act(&client, &id, "restart").await;
    assert_eq!(copies(&client, &id).await.len(), 2);
}

#[tokio::test]
async fn a_bad_world_does_not_start_with_other_mods() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = island(&client).await;
    act(&client, &id, "start").await;
    act(&client, &id, "stop").await;
    play(&panel, &id, 0);
    fs::write(world(&panel, &id), "not a world").unwrap();
    act(&client, &id, "start").await;
    act(&client, &id, "stop").await;
    load(&client, &id, &[5]).await;
    let end = act(&client, &id, "start").await;
    assert_eq!(end["status"], "failed", "{end}");
    assert!(!panel.engine.running(&id));
}

#[tokio::test]
async fn the_mods_of_an_event_count_too() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = island(&client).await;
    act(&client, &id, "start").await;
    play(&panel, &id, 0);
    tokio::spawn(events::run(panel.app.clone()));
    let now = chrono::Utc::now().timestamp();
    let event = json!({
        "name": "Navidad", "mods": [927090], "minutes": 0,
        "when": { "kind": "once", "start": now - 60, "end": now + 3600 },
    });
    client.post(&format!("/servers/{id}/events"), event).await;
    until(&client, &id, |view| {
        view["events"][0] == "Navidad" && view["needs_restart"] == false && view["phase"] == "running"
    })
    .await;
    let copies = copies(&client, &id).await;
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].0, "before_mods");
}

#[tokio::test]
async fn without_a_key_one_copy_a_day() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = island(&client).await;
    load(&client, &id, &[5]).await;
    act(&client, &id, "start").await;
    assert!(copies(&client, &id).await.is_empty(), "nothing to copy yet");
    play(&panel, &id, 0);
    assert!(!mods::configured(&panel.app).unwrap());
    let old = |days: i64| {
        let at = chrono::Utc::now().timestamp() - days * 86400;
        panel.app.db.with(|c| c.execute("UPDATE backups SET created_at = ?1", [at])).unwrap();
    };
    client.post(&format!("/servers/{id}/backups"), json!({ "note": "" })).await;
    finished(&client).await;
    act(&client, &id, "restart").await;
    assert_eq!(copies(&client, &id).await.len(), 1);
    old(2);
    act(&client, &id, "restart").await;
    assert_eq!(copies(&client, &id).await[0], copy("before_update", ""));
}
