mod common;

use arkel::{
    backup::{self, Reason},
    ops, tasks,
};
use common::{Client, Panel, code, create, finished, panel, until};
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::PathBuf,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// A world is a SQLite database.
fn world(mark: &str) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("w.ark");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(&format!("CREATE TABLE game (x); INSERT INTO game VALUES ('{mark}'), (zeroblob(20000));"))
        .unwrap();
    drop(db);
    fs::read(path).unwrap()
}

fn saved(panel: &Panel, id: &str) -> PathBuf {
    panel.dir.path().join(format!("servers/{id}/saved"))
}

fn put(panel: &Panel, id: &str, path: &str, content: &[u8]) {
    let path = saved(panel, id).join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

const ISLAND: &str = "SavedArks/TheIsland_WP/TheIsland_WP.ark";

async fn server(panel: &Panel, client: &Client) -> String {
    let body = json!({ "name": "Isla", "map": "TheIsland", "max_players": 20, "join_password": "entra",
                       "settings": { "XPMultiplier": "3" } });
    let id = create(client, body).await;
    put(panel, &id, ISLAND, &world("first"));
    put(panel, &id, "SavedArks/TheIsland_WP/0002abc.arkprofile", b"joel");
    put(panel, &id, "SavedArks/TheIsland_WP/TheIsland_WP_26.12.2026_04.52.34.ark", b"old");
    put(panel, &id, "SavedArks/TheIsland_WP/TheIsland_WP_AntiCorruptionBackup.bak", b"old");
    id
}

/// Start an operation, wait for it, and return how it ended.
async fn done(client: &Client, path: &str, body: Value) -> Value {
    let answer = client.post(path, body).await;
    assert_eq!(answer.0, StatusCode::ACCEPTED, "{answer:?}");
    finished(client).await
}

async fn upload(client: &Client, id: &str, content: Vec<u8>) -> (StatusCode, Value) {
    let url = format!("{}/api/v1/servers/{id}/imports", client.url);
    let answer = client.http.post(url).header(header::COOKIE, &client.cookie).body(content).send().await.unwrap();
    (answer.status(), answer.json().await.unwrap_or_default())
}

fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[tokio::test]
async fn backup_and_restore() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = server(&panel, &client).await;
    assert_eq!(client.post(&format!("/servers/{id}/start"), Value::Null).await.0, StatusCode::ACCEPTED);
    until(&client, &id, |view| view["phase"] == "running").await;
    finished(&client).await;

    assert_eq!(done(&client, &format!("/servers/{id}/backups"), json!({ "note": "antes" })).await["status"], "done");
    let (_, list) = client.get(&format!("/servers/{id}/backups")).await;
    let backup = &list[0];
    assert_eq!(
        (&backup["reason"], &backup["note"], &backup["map"]),
        (&json!("manual"), &json!("antes"), &json!("TheIsland"))
    );

    // What is inside.
    let url = format!("{}/api/v1/servers/{id}/backups/{}", client.url, backup["id"].as_str().unwrap());
    let answer = client.http.get(&url).header(header::COOKIE, &client.cookie).send().await.unwrap();
    assert!(answer.headers()[header::CONTENT_DISPOSITION].to_str().unwrap().contains("Isla_20"));
    let raw = answer.bytes().await.unwrap();
    assert_eq!(raw.len() as u64, backup["size"].as_u64().unwrap());
    let mut zip = ZipArchive::new(Cursor::new(raw.to_vec())).unwrap();
    let mut names: Vec<_> = zip.file_names().map(|name| name.unwrap().into_owned()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "Config/Game.ini",
            "Config/GameUserSettings.ini",
            "SavedArks/TheIsland_WP/0002abc.arkprofile",
            ISLAND,
            "arkel.json"
        ]
    );
    let mut user = String::new();
    zip.by_name("Config/GameUserSettings.ini").unwrap().read_to_string(&mut user).unwrap();
    assert!(user.contains("XPMultiplier=3") && !user.contains("entra") && !user.contains("AdminPassword"), "{user}");

    // Change everything and go back.
    put(&panel, &id, ISLAND, &world("second"));
    put(&panel, &id, "SavedArks/TheIsland_WP/new.arkprofile", b"new");
    let change = json!({ "XPMultiplier": "9" });
    assert_eq!(client.call(Method::PATCH, &format!("/servers/{id}/settings"), change).await.0, StatusCode::OK);
    let path = format!("/servers/{id}/backups/{}/restore", backup["id"].as_str().unwrap());
    let end = done(&client, &path, json!({ "settings": true })).await;
    assert_eq!(end["status"], "done", "{end}");
    assert_eq!(fs::read(saved(&panel, &id).join(ISLAND)).unwrap(), world("first"));
    assert!(!saved(&panel, &id).join("SavedArks/TheIsland_WP/new.arkprofile").exists());
    assert!(panel.engine.running(&id), "it was running before");
    let user = fs::read_to_string(saved(&panel, &id).join("Config/WindowsServer/GameUserSettings.ini")).unwrap();
    assert!(user.contains("XPMultiplier=3") && user.contains("ServerPassword=entra"), "{user}");
    let (_, list) = client.get(&format!("/servers/{id}/backups")).await;
    assert_eq!((list.as_array().unwrap().len(), &list[0]["reason"]), (2, &json!("before_restore")));

    // A file that changed on disk is refused, and nothing is touched.
    let file = panel.dir.path().join(format!("backups/{id}/{}.zip", backup["id"].as_str().unwrap()));
    let mut raw = fs::read(&file).unwrap();
    raw[200] ^= 1;
    fs::write(&file, raw).unwrap();
    let end = done(&client, &path, json!({})).await;
    assert_eq!((&end["status"], &end["error"][0]), (&json!("failed"), &json!("bad_archive")), "{end}");
    assert!(panel.engine.running(&id));

    // Deleting the server deletes its backups.
    done(&client, &format!("/servers/{id}/stop"), json!({})).await;
    assert_eq!(client.call(Method::DELETE, &format!("/servers/{id}"), Value::Null).await.0, StatusCode::NO_CONTENT);
    assert!(!panel.dir.path().join(format!("backups/{id}")).exists());
}

#[tokio::test]
async fn bad_worlds_and_failed_saves_leave_no_backup() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = server(&panel, &client).await;
    let path = format!("/servers/{id}/backups");

    let mut broken = world("x");
    broken[4096..].fill(0xaa);
    put(&panel, &id, ISLAND, &broken);
    assert_eq!(done(&client, &path, json!({})).await["error"][0], "damaged_world");

    put(&panel, &id, ISLAND, &world("x"));
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    finished(&client).await;
    *panel.engine.save_fails.lock() = true;
    assert_eq!(done(&client, &path, json!({})).await["status"], "failed");

    assert_eq!(client.get(&path).await.1, json!([]));
    assert_eq!(fs::read_dir(panel.dir.path().join(format!("backups/{id}"))).map_or(0, |dir| dir.count()), 0);
}

#[tokio::test]
async fn import_a_world() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = server(&panel, &client).await;
    let zip = archive(&[
        ("Saved/SavedArks/ScorchedEarth_WP/ScorchedEarth_WP.ark", &world("scorched")),
        ("Saved/SavedArks/ScorchedEarth_WP/0002.arkprofile", b"p"),
        ("Saved/SavedArks/ScorchedEarth_WP/12.arktribe", b"t"),
        ("Saved/SavedArks/ScorchedEarth_WP/evil.exe", b"no"),
        ("Saved/SavedArks/ScorchedEarth_WP/ScorchedEarth_WP_01.01.2026_00.00.00.ark", b"old"),
        (
            "Saved/Config/WindowsServer/GameUserSettings.ini",
            b"[ServerSettings]\nServerPassword=otra\nXPMultiplier=7\nRCONPort=1\n[SessionSettings]\nSessionName=Otro\n",
        ),
    ]);
    let (status, found) = upload(&client, &id, zip).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    let world_found = &found["worlds"][0];
    assert_eq!(found["worlds"].as_array().unwrap().len(), 1);
    assert_eq!(
        (&world_found["map"], &world_found["characters"], &world_found["tribes"]),
        (&json!("ScorchedEarth"), &json!(1), &json!(1))
    );

    let path = format!("/servers/{id}/imports/{}", found["id"].as_str().unwrap());
    let end = done(&client, &path, json!({ "world": world_found["path"], "settings": true })).await;
    assert_eq!(end["status"], "done", "{end}");
    let folder = saved(&panel, &id).join("SavedArks/ScorchedEarth_WP");
    assert_eq!(fs::read(folder.join("ScorchedEarth_WP.ark")).unwrap(), world("scorched"));
    assert!(folder.join("0002.arkprofile").exists() && !folder.join("evil.exe").exists());
    assert!(saved(&panel, &id).join(ISLAND).exists(), "other maps stay");
    let user = fs::read_to_string(panel.dir.path().join(format!("servers/{id}/config/GameUserSettings.ini"))).unwrap();
    for line in ["ServerPassword=entra", "XPMultiplier=7", "SessionName=Isla"] {
        assert!(user.lines().any(|l| l == line), "{line} not in\n{user}");
    }
    assert_eq!(client.get(&format!("/servers/{id}")).await.1["map"], "ScorchedEarth");
    assert_eq!(client.get(&format!("/servers/{id}/backups")).await.1[0]["reason"], "before_restore");
    assert_eq!(fs::read_dir(panel.dir.path().join("imports")).unwrap().count(), 0);

    // A lone world needs to be told its map.
    let (_, found) = upload(&client, &id, world("lone")).await;
    let path = format!("/servers/{id}/imports/{}", found["id"].as_str().unwrap());
    assert_eq!(code(&client.post(&path, json!({ "world": "" })).await), "bad_map");
    let end = done(&client, &path, json!({ "world": "", "map": "TheIsland" })).await;
    assert_eq!(end["status"], "done", "{end}");
    assert_eq!(fs::read(saved(&panel, &id).join(ISLAND)).unwrap(), world("lone"));
}

#[tokio::test]
async fn hostile_uploads_are_refused() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = server(&panel, &client).await;
    let good = world("x");
    let mut link = ZipWriter::new(Cursor::new(Vec::new()));
    link.start_file("TheIsland_WP.ark", SimpleFileOptions::default()).unwrap();
    link.write_all(&good).unwrap();
    link.add_symlink("a.arkprofile", "/etc/passwd", SimpleFileOptions::default()).unwrap();
    for (content, expected) in [
        (archive(&[("../../TheIsland_WP.ark", &good)]), "bad_archive"),
        (archive(&[("/TheIsland_WP.ark", &good)]), "bad_archive"),
        (link.finish().unwrap().into_inner(), "bad_archive"),
        (archive(&[("photo.png", b"x")]), "nothing_to_import"),
        (b"PK\x03\x04 but not really".to_vec(), "bad_archive"),
        (b"MZ program".to_vec(), "bad_upload"),
        (Vec::new(), "bad_upload"),
    ] {
        let answer = upload(&client, &id, content).await;
        assert_eq!(code(&answer), expected, "{answer:?}");
    }
    assert_eq!(fs::read_dir(panel.dir.path().join("imports")).unwrap().count(), 0);

    // A damaged world is found before replacing the good one.
    let (_, found) = upload(&client, &id, archive(&[("TheIsland_WP.ark", b"garbage, not a world")])).await;
    let path = format!("/servers/{id}/imports/{}", found["id"].as_str().unwrap());
    assert_eq!(done(&client, &path, json!({ "world": "TheIsland_WP.ark" })).await["error"][0], "damaged_world");
    assert_eq!(fs::read(saved(&panel, &id).join(ISLAND)).unwrap(), world("first"));
    let nobody = panel.client();
    assert_eq!(upload(&nobody, &id, good).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn scheduled_backups_run_and_old_ones_go() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = server(&panel, &client).await;
    let path = format!("/servers/{id}/tasks");
    let new =
        |schedule: &str| json!({ "action": { "kind": "backup" }, "schedule": schedule, "timezone": "Europe/Madrid" });
    assert_eq!(code(&client.post(&path, new("* * * * * *")).await), "bad_schedule");
    let (status, task) = client.post(&path, new("0 5 * * *")).await;
    assert_eq!(status, StatusCode::CREATED, "{task}");
    assert!(task["next_at"].as_i64().unwrap() > chrono::Utc::now().timestamp());

    done(&client, &format!("/servers/{id}/backups"), json!({ "note": "keep me" })).await;
    let config = json!({ "keep_backups": 2 });
    assert_eq!(client.call(Method::PATCH, &format!("/servers/{id}"), config).await.0, StatusCode::OK);
    let task = tasks::get(&panel.app, &id, task["id"].as_str().unwrap()).unwrap();
    let status = || tasks::get(&panel.app, &id, &task.id).unwrap().last_status;
    tasks::run_task(&panel.app, &task).await.unwrap();
    assert_eq!(status().as_deref(), Some("skipped"), "stopped and nothing new");
    for turn in 1..4 {
        put(&panel, &id, ISLAND, &world(&turn.to_string()));
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        fs::File::options().write(true).open(saved(&panel, &id).join(ISLAND)).unwrap().set_modified(later).unwrap();
        tasks::run_task(&panel.app, &task).await.unwrap();
        assert_eq!(status().as_deref(), Some("done"));
    }
    let (_, list) = client.get(&format!("/servers/{id}/backups")).await;
    let reasons: Vec<_> = list.as_array().unwrap().iter().map(|backup| backup["reason"].as_str().unwrap()).collect();
    assert_eq!(reasons, ["scheduled", "scheduled", "manual"]);

    // The ones made before a change count apart.
    let progress = |reason: Reason| {
        let (app, server) = (panel.app.clone(), id.clone());
        ops::run(&panel.app, "backup", Some(&id), move |progress| async move {
            backup::make(&app, &server, reason, "", &progress).await.map(drop)
        })
    };
    for reason in [Reason::BeforeMods, Reason::BeforeUpdate, Reason::BeforeMods, Reason::Scheduled] {
        progress(reason).await.unwrap();
    }
    let (_, list) = client.get(&format!("/servers/{id}/backups")).await;
    let count = |text: &str| list.as_array().unwrap().iter().filter(|backup| backup["reason"] == text).count();
    assert_eq!([count("manual"), count("scheduled"), count("before_mods") + count("before_update")], [1, 2, 2]);
}

/// The start of a file of the game with a name in it.
fn named(property: &str, name: &str) -> Vec<u8> {
    let word = |text: &str| [&(text.len() as u32 + 1).to_le_bytes()[..], text.as_bytes(), &[0]].concat();
    [word(property), word("StrProperty"), vec![0; 9], word(name)].concat()
}

#[tokio::test]
async fn one_player_or_tribe_comes_back() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = server(&panel, &client).await;
    let (ana, tribe) = ("SavedArks/TheIsland_WP/0002ana.arkprofile", "SavedArks/TheIsland_WP/77.arktribe");
    let (old, clan) = (named("PlayerCharacterName", "Ana"), named("TribeName", "Rexes"));
    put(&panel, &id, ana, &old);
    put(&panel, &id, tribe, &clan);
    assert_eq!(done(&client, &format!("/servers/{id}/backups"), json!({})).await["status"], "done");
    let backup = client.get(&format!("/servers/{id}/backups")).await.1[0]["id"].as_str().unwrap().to_owned();
    let path = format!("/servers/{id}/backups/{backup}");

    put(&panel, &id, ISLAND, &world("second"));
    put(&panel, &id, ana, b"level 1");
    put(&panel, &id, "SavedArks/TheIsland_WP/0002abc.arkprofile", b"later");
    fs::remove_file(saved(&panel, &id).join(tribe)).unwrap();
    let (_, people) = client.get(&format!("{path}/people")).await;
    let find = |id: &str| people.as_array().unwrap().iter().find(|one| one["id"] == id).unwrap().clone();
    assert_eq!(people.as_array().unwrap().len(), 3);
    assert_eq!(
        find("0002ana"),
        json!({ "kind": "player", "id": "0002ana", "name": "Ana", "player": null, "here": true })
    );
    assert_eq!(find("77"), json!({ "kind": "tribe", "id": "77", "name": "Rexes", "player": null, "here": false }));
    assert_eq!(find("0002abc")["name"], Value::Null);

    for (kind, one) in [("player", "0002ana"), ("tribe", "77")] {
        let end = done(&client, &format!("{path}/restore"), json!({ "only": { "kind": kind, "id": one } })).await;
        assert_eq!(end["status"], "done", "{end}");
    }
    let read = |path: &str| fs::read(saved(&panel, &id).join(path)).unwrap();
    assert_eq!((read(ana), read(tribe)), (old, clan));
    assert_eq!(read(ISLAND), world("second"), "the world stays");
    assert_eq!(read("SavedArks/TheIsland_WP/0002abc.arkprofile"), b"later");

    let nobody = json!({ "only": { "kind": "player", "id": "../../x" } });
    let end = done(&client, &format!("{path}/restore"), nobody).await;
    assert_eq!((&end["status"], &end["error"][0]), (&json!("failed"), &json!("not_found")));
    panel.app.db.with(|c| c.execute("UPDATE backups SET map = 'Ragnarok' WHERE id = ?1", [&backup])).unwrap();
    let answer = client.post(&format!("{path}/restore"), json!({ "only": { "kind": "tribe", "id": "77" } })).await;
    assert_eq!(code(&answer), "other_map");
}
