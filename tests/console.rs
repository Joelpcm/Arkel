mod common;

use common::{Client, Panel, code, panel};
use reqwest::StatusCode;
use serde_json::{Value, json};
use std::time::Duration;

async fn running(panel: &Panel, client: &Client) -> String {
    let body = json!({ "name": "A", "map": "TheIsland", "max_players": 5 });
    let id = client.post("/servers", body).await.1["id"].as_str().unwrap().to_owned();
    let answer = client.post(&format!("/servers/{id}/command"), json!({ "command": "ListPlayers" })).await;
    assert_eq!(code(&answer), "not_ready");
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    for _ in 0..100 {
        if client.get(&format!("/servers/{id}")).await.1["phase"] == "running" {
            return id;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("not running: {}", panel.url);
}

#[tokio::test]
async fn commands_reach_the_game_and_the_audit_log() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = running(&panel, &client).await;
    let path = format!("/servers/{id}/command");
    let answer = client.post(&path, json!({ "command": " ServerChat hola a todos " })).await;
    assert_eq!(answer, (StatusCode::OK, json!({ "answer": "" })));
    assert_eq!(*panel.engine.commands.lock(), ["ServerChat hola a todos"]);

    for (command, expected) in [
        ("DoExit", "use_stop"),
        ("cheat  doexit", "use_stop"),
        ("  ", "bad_command"),
        ("SaveWorld\nDoExit", "bad_command"),
    ] {
        assert_eq!(code(&client.post(&path, json!({ "command": command })).await), expected, "{command:?}");
    }
    assert_eq!(panel.engine.commands.lock().len(), 1);
    let logged: i64 = panel
        .app
        .db
        .with(|c| {
            c.query_row("SELECT count(*) FROM audit_log WHERE detail = 'ServerChat hola a todos'", [], |r| r.get(0))
        })
        .unwrap();
    assert_eq!(logged, 1);
    assert_eq!(client.post(&format!("/servers/{id}/save"), Value::Null).await.0, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn the_log_is_downloaded_without_following_links() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = running(&panel, &client).await;
    let logs = panel.dir.path().join(format!("servers/{id}/saved/Logs"));
    std::fs::create_dir_all(&logs).unwrap();
    let url = format!("{}/api/v1/servers/{id}/log", panel.url);
    let fetch = async || client.http.get(&url).header("cookie", &client.cookie).send().await.unwrap();
    assert_eq!(fetch().await.status(), StatusCode::NOT_FOUND);
    std::fs::write(logs.join("ShooterGame.log"), "hello").unwrap();
    assert_eq!(fetch().await.text().await.unwrap(), "hello");
    std::fs::remove_file(logs.join("ShooterGame.log")).unwrap();
    std::os::unix::fs::symlink(panel.dir.path().join("secret.key"), logs.join("ShooterGame.log")).unwrap();
    assert_eq!(fetch().await.status(), StatusCode::UNPROCESSABLE_ENTITY);
}
