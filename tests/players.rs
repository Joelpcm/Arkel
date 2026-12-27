mod common;

use common::{code, create, panel, until};
use reqwest::{Method, StatusCode};
use rusqlite::params;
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

#[tokio::test]
async fn the_roster_gives_the_numbers_of_the_saved_characters() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let roster = format!("/servers/{id}/roster");
    assert_eq!(client.get(&roster).await.1, json!({ "players": [], "tribes": [] }), "nobody has played");

    let word = |text: &str| [&(text.len() as u32 + 1).to_le_bytes(), text.as_bytes(), &[0][..]].concat();
    let property = |name: &str, kind: &str, value: &[u8]| {
        let size = (value.len() as u32).to_le_bytes();
        [word(name), word(kind), size.to_vec(), vec![0; 5], value.to_vec()].concat()
    };
    let folder = panel.dir.path().join(format!("servers/{id}/saved/SavedArks/TheIsland_WP"));
    std::fs::create_dir_all(&folder).unwrap();
    let bob = [
        property("PlayerCharacterName", "StrProperty", &word("Bob")),
        property("PlayerDataID", "UInt64Property", &987_654_321_u64.to_le_bytes()),
        property("TribeID", "IntProperty", &1_500_000_000_u32.to_le_bytes()),
    ]
    .concat();
    std::fs::write(folder.join(format!("{BOB}.arkprofile")), bob).unwrap();
    std::fs::write(folder.join(format!("{EVE}.arkprofile")), b"not saved yet").unwrap();
    std::fs::write(folder.join("1500000000.arktribe"), property("TribeName", "StrProperty", &word("Los Nus"))).unwrap();
    std::fs::write(folder.join("evil.arkprofile"), b"x").unwrap();
    std::os::unix::fs::symlink(panel.dir.path().join("arkel.db"), folder.join("7.arktribe")).unwrap();
    // Seen by the panel, but not saved by the game yet.
    let ana = "0002000000000000000000000000000a";
    panel
        .app
        .db
        .with(|c| {
            c.execute(
                "INSERT INTO players (server_id, player_id, name, first_at, last_at, played, visits)
         VALUES (?1, ?2, 'Ana', 1, 1, 0, 1)",
                [&id, ana],
            )
        })
        .unwrap();
    let players = json!([
        { "id": ana, "name": null, "number": null, "tribe": null, "player": "Ana" },
        { "id": BOB, "name": "Bob", "number": 987_654_321_u64, "tribe": 1_500_000_000_u64, "player": null },
        { "id": EVE, "name": null, "number": null, "tribe": null, "player": null }
    ]);
    let tribes = json!([{ "id": 1_500_000_000_u64, "name": "Los Nus" }]);
    assert_eq!(client.get(&roster).await.1, json!({ "players": players, "tribes": tribes }));
}

#[tokio::test]
async fn the_summary_tells_how_a_server_was_played() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "Isla *ñ*", "map": "TheIsland", "max_players": 5 })).await;
    create(&client, json!({ "name": "Vacío", "map": "TheIsland", "max_players": 5 })).await;
    let now = chrono::Utc::now().timestamp();
    let (today, day) = (now / 86_400, 86_400);

    // Two looks within the same visit count as time played today.
    let bob = arkel::rcon::Player { name: "Bob".into(), id: BOB.into() };
    arkel::players::seen(&panel.app, &id, std::slice::from_ref(&bob)).unwrap();
    let back = "UPDATE players SET last_at = last_at - 60, first_at = first_at - 2 * 86400";
    panel.app.db.with(|c| c.execute(back, [])).unwrap();
    arkel::players::seen(&panel.app, &id, &[bob]).unwrap();
    let sql = "INSERT INTO players (server_id, player_id, name, first_at, last_at, played, visits)
               VALUES (?1, ?2, ?3, ?4, ?5, 0, 1)";
    panel.app.db.with(|c| c.execute(sql, params![id, EVE, "Eve", now - 60 * day, now - day])).unwrap();
    let old = "0002000000000000000000000000000f";
    panel.app.db.with(|c| c.execute(sql, params![id, old, "Old", now - 90 * day, now - 20 * day])).unwrap();
    let play = "INSERT INTO play VALUES (?1, ?2, ?3, ?4)";
    for (player, when, seconds) in [(BOB, today - 1, 1800), (EVE, today - 2, 600), (BOB, today - 9, 7200)] {
        panel.app.db.with(|c| c.execute(play, params![id, player, when, seconds])).unwrap();
    }
    let usage = "INSERT INTO usage (server_id, at, cpu, memory, players) VALUES (?1, ?2, 1, 1, ?3)";
    for (at, players) in [(now - 3 * day, 2), (now - day, 2), (now - 600, 1), (now - 10 * day, 5)] {
        panel.app.db.with(|c| c.execute(usage, params![id, at, players])).unwrap();
    }

    let (_, week) = client.get(&format!("/servers/{id}/summary")).await;
    let expected = json!({
        "days": 7, "players": 2, "new": 1, "seconds": 2460, "seconds_before": 7200, "peak": 2,
        "peak_at": now - day,
        "top": [{ "id": BOB, "name": "Bob", "seconds": 1860 }, { "id": EVE, "name": "Eve", "seconds": 600 }]
    });
    assert_eq!(week, expected);
    let (_, month) = client.get(&format!("/servers/{id}/summary?days=30")).await;
    assert_eq!((&month["players"], &month["seconds"], &month["peak"]), (&json!(3), &json!(9660), &json!(5)));
    assert_eq!(code(&client.get(&format!("/servers/{id}/summary?days=31")).await), "bad_days");

    let [es, en] = arkel::summary::notice(&panel.app).unwrap();
    assert!(es.contains("**Isla \\*ñ\\***: 2 jugadores (1 nuevo), 41 min de juego, hasta 2 a la vez. Más activos: Bob (31 min), Eve (10 min)."), "{es}");
    assert!(es.contains("**Vacío**: nadie ha jugado."), "{es}");
    assert!(en.contains("2 players (1 new), 41 min played, up to 2 at once. Most active: Bob (31 min)"), "{en}");
}
