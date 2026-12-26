mod common;

use common::{code, create, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

const BOB: &str = "0002aabbccddeeff0011223344556677";
const EVE: &str = "0002ffffccddeeff0011223344556677";

#[tokio::test]
async fn lists_are_kept_in_the_files_of_the_game() {
    let panel = panel().await;
    let client = panel.admin().await;
    let a = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let b = create(&client, json!({ "name": "B", "map": "TheIsland", "max_players": 5 })).await;
    let set = async |player: &str, list: &str, on: bool, everywhere: bool| {
        let body = json!({ "list": list, "on": on, "everywhere": everywhere });
        client.call(Method::PUT, &format!("/servers/{a}/players/{player}"), body).await
    };
    assert_eq!(code(&set("0002; DoExit", "banned", true, false).await), "bad_player");
    assert_eq!(set(BOB, "banned", true, true).await.1, json!({ "failed": [] }));
    let only = json!({ "extra_args": ["-exclusivejoin"] });
    let one = format!("/servers/{a}");
    assert_eq!(code(&client.call(Method::PATCH, &one, only.clone()).await), "nobody_allowed");
    set(EVE, "allowed", true, false).await;
    assert_eq!(client.call(Method::PATCH, &one, only).await.0, StatusCode::OK);
    let file = |id: &str, name: &str| std::fs::read_to_string(panel.dir.path().join(format!("servers/{id}/{name}")));
    assert_eq!(file(&a, "lists/BanList.txt").unwrap(), format!("{BOB},{BOB},0\r\n"));
    assert_eq!(file(&b, "lists/BanList.txt").unwrap(), format!("{BOB},{BOB},0\r\n"));
    assert_eq!(file(&a, "lists/PlayersJoinNoCheckList.txt").unwrap(), format!("{EVE}\r\n"));

    client.post(&format!("/servers/{a}/start"), Value::Null).await;
    until(&client, &a, |view| view["phase"] == "running").await;
    assert_eq!(file(&a, "lists/BanList.txt").unwrap(), format!("{BOB},{BOB},0\r\n"), "starting keeps it");
    set(BOB, "banned", false, false).await;
    assert_eq!(panel.engine.commands.lock().last().unwrap(), &format!("UnbanPlayer {BOB}"));
    assert_eq!(file(&a, "lists/BanList.txt").unwrap(), "");

    // The game reads its admins when it starts.
    assert_eq!(set(EVE, "admins", true, false).await.0, StatusCode::OK);
    assert_eq!(file(&a, "saved/AllowedCheaterAccountIDs.txt").unwrap(), format!("{EVE}\r\n"));
    until(&client, &a, |view| view["needs_restart"] == true).await;

    // The game could leave a link to a file of the panel.
    let path = panel.dir.path().join(format!("servers/{a}/saved/AllowedCheaterAccountIDs.txt"));
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(panel.dir.path().join("arkel.db"), &path).unwrap();
    assert_eq!(set(BOB, "admins", true, false).await.0, StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn players_are_remembered() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    *panel.engine.players.lock() = format!("0. Bob, {BOB}");
    let again = async || {
        panel.app.live.with(&id, |live| (live.players_at, live.players) = (0, Vec::new()));
        panel.app.live.wake();
        until(&client, &id, |view| view["players"][0]["name"] == "Bob").await;
        client.get(&format!("/servers/{id}/players")).await.1["known"][0].clone()
    };
    let shift = |seconds: i64| {
        panel.app.db.with(|c| c.execute("UPDATE players SET last_at = last_at - ?1", [seconds])).unwrap();
    };
    let first = again().await;
    assert_eq!((&first["id"], &first["visits"]), (&json!(BOB), &json!(1)));
    shift(60);
    let same = again().await;
    assert!(same["played"].as_i64().unwrap() >= 60 && same["visits"] == 1, "{same}");
    shift(3600);
    let later = again().await;
    assert!(later["played"].as_i64().unwrap() < 200 && later["visits"] == 2, "{later}");
}
