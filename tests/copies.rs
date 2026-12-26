mod common;

use arkel::{copies, panel_backup};
use common::{code, create, finished, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn files(root: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if entry.path().is_dir() { all.extend(files(&entry.path())) } else { all.push(entry.path()) }
    }
    all.sort();
    all
}

#[tokio::test]
async fn backups_are_also_kept_elsewhere() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "Isla ñ", "map": "TheIsland", "max_players": 5 })).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    let place = json!({ "name": "NAS", "place": { "kind": "folder" }, "enabled": true, "keep": 2 });
    assert_eq!(code(&client.post("/places", place.clone()).await), "folder_missing");
    let elsewhere = panel.dir.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    assert_eq!(client.post("/places", place.clone()).await.0, StatusCode::CREATED);
    assert_eq!(code(&client.post("/places", place).await), "folder_used");
    assert!(files(&elsewhere).is_empty(), "trying it leaves nothing");

    let backups = format!("/servers/{id}/backups");
    client.post(&backups, json!({ "note": "keep me" })).await;
    finished(&client).await;
    copies::turn(&panel.app).await.unwrap();
    let there = files(&elsewhere);
    assert_eq!(there.len(), 1, "the panel needs a recovery password: {there:?}");
    assert!(there[0].to_string_lossy().contains(&format!("Isla---{id}")) || there[0].to_string_lossy().contains(&id));
    let (_, list) = client.get(&backups).await;
    assert_eq!((&list[0]["here"], &list[0]["places"]), (&json!(true), &json!(["NAS"])));

    // Deleted here, it can come back.
    let backup = format!("{backups}/{}", list[0]["id"].as_str().unwrap());
    assert_eq!(client.call(Method::DELETE, &backup, Value::Null).await.0, StatusCode::NO_CONTENT);
    let (_, list) = client.get(&backups).await;
    assert_eq!((&list[0]["here"], &list[0]["note"]), (&json!(false), &json!("keep me")));
    client.post(&format!("{backup}/fetch"), Value::Null).await;
    assert_eq!(finished(&client).await["status"], "done");
    assert_eq!(client.get(&backups).await.1[0]["here"], true);

    // Damaged there, it does not.
    client.call(Method::DELETE, &backup, Value::Null).await;
    std::fs::write(&there[0], "nonsense").unwrap();
    client.post(&format!("{backup}/fetch"), Value::Null).await;
    assert_eq!(finished(&client).await["error"][0], "bad_archive");
    assert_eq!(client.get(&backups).await.1[0]["here"], false);
    // Deleting it again removes it from there too.
    assert_eq!(client.call(Method::DELETE, &backup, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert!(files(&elsewhere).is_empty());

    // A place that fails is noted and does not stop anything.
    std::fs::remove_dir_all(&elsewhere).unwrap();
    client.post(&backups, json!({})).await;
    finished(&client).await;
    copies::turn(&panel.app).await.unwrap();
    let (_, storage) = client.get("/places").await;
    assert_eq!(storage["places"][0]["last_error"], "folder_missing");
    assert_eq!(storage["places"][0]["pending"], 1);
}

#[tokio::test]
async fn the_panel_itself_can_be_brought_back() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    assert_eq!(code(&client.get("/panel-backup").await), "not_found");
    client.post("/panel-backup", Value::Null).await;
    assert_eq!(code(&client.get("/panel-backup").await), "no_recovery_password");
    let password = json!({ "password": "correct horse battery" });
    assert_eq!(client.call(Method::PUT, "/panel-backup/password", password).await.0, StatusCode::NO_CONTENT);
    let answer = client
        .http
        .get(format!("{}/api/v1/panel-backup", panel.url))
        .header("cookie", &client.cookie)
        .send()
        .await
        .unwrap();
    let raw = answer.bytes().await.unwrap();
    assert!(panel_backup::is_sealed(&raw));

    let dir = tempfile::tempdir().unwrap();
    let config = common::config(&dir);
    assert_eq!(panel_backup::restore(&config, &raw, "wrong").unwrap_err().code, "bad_credentials");
    assert!(files(dir.path()).is_empty());
    assert_eq!(panel_backup::restore(&config, &raw, "correct horse battery").unwrap(), None);
    let ini = format!("servers/{id}/config/GameUserSettings.ini");
    let read = |root: &Path| std::fs::read_to_string(root.join(&ini)).unwrap();
    assert_eq!(read(dir.path()), read(panel.dir.path()));
    let db = arkel::db::Db::open(&dir.path().join("arkel.db")).unwrap();
    let count = |table: &str| {
        db.with(|c| c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get::<_, i64>(0))).unwrap()
    };
    assert_eq!((count("users"), count("servers"), count("sessions")), (1, 1, 0));
    // Again, over something: it is moved aside.
    let aside = panel_backup::restore(&config, &raw, "correct horse battery").unwrap().unwrap();
    assert!(aside.join("arkel.db").exists() && aside.join(&ini).exists());
}

#[tokio::test]
async fn servers_can_be_copied() {
    let panel = panel().await;
    let client = panel.admin().await;
    let new = json!({ "name": "A", "map": "TheIsland", "max_players": 5, "settings": { "XPMultiplier": "3" } });
    let a = create(&client, new).await;
    client.post(&format!("/servers/{a}/start"), Value::Null).await;
    until(&client, &a, |view| view["phase"] == "running").await;
    let task = json!({ "action": { "kind": "backup" }, "schedule": "0 5 * * *", "timezone": "UTC" });
    client.post(&format!("/servers/{a}/tasks"), task).await;
    let eve = "0002ffffccddeeff0011223344556677";
    client.call(Method::PUT, &format!("/servers/{a}/players/{eve}"), json!({ "list": "banned", "on": true })).await;

    let world = |id: &str| panel.dir.path().join(format!("servers/{id}/saved/SavedArks/TheIsland_WP/TheIsland_WP.ark"));
    std::fs::create_dir_all(world(&a).parent().unwrap()).unwrap();
    rusqlite::Connection::open(world(&a))
        .unwrap()
        .execute_batch("CREATE TABLE game (x); INSERT INTO game VALUES (7)")
        .unwrap();

    let copy = format!("/servers/{a}/copy");
    let wrong = json!({ "name": "B", "map": "Ragnarok", "world": true });
    assert_eq!(code(&client.post(&copy, wrong).await), "other_map");
    let whole = json!({ "name": "B", "world": true, "lists": true, "tasks": true });
    let (status, b) = client.post(&copy, whole).await;
    assert_eq!(status, StatusCode::CREATED, "{b}");
    assert_eq!(finished(&client).await["status"], "done");
    let b = b["id"].as_str().unwrap();
    assert!(world(&a).exists() && world(b).exists());
    assert_eq!(client.get(&format!("/servers/{b}/settings")).await.1["XPMultiplier"], "3");
    assert_eq!(client.get(&format!("/servers/{b}/tasks")).await.1.as_array().unwrap().len(), 1);
    assert_eq!(client.get(&format!("/servers/{b}/players")).await.1["banned"], json!([eve]));
    let passwords = async |id: &str| client.get(&format!("/servers/{id}/passwords")).await.1;
    assert_eq!(passwords(&a).await, passwords(b).await);

    let (_, c) = client.post(&copy, json!({ "name": "C", "map": "Ragnarok" })).await;
    assert_eq!(c["map"], "Ragnarok");
    let c = c["id"].as_str().unwrap();
    assert!(client.get(&format!("/servers/{c}/tasks")).await.1.as_array().unwrap().is_empty());

    // The same settings for others, each with its own password and name.
    let new = json!({ "admin": "otherpassword", "join": "" });
    client.call(Method::PUT, &format!("/servers/{c}/passwords"), new.clone()).await;
    client.call(Method::PATCH, &format!("/servers/{a}/settings"), json!({ "XPMultiplier": "7" })).await;
    let rules = json!({ "PreventDinoTameClassNames": ["\"Rex_Character_BP_C\""] });
    client.call(Method::PATCH, &format!("/servers/{a}/rules"), rules.clone()).await;
    let to = json!({ "to": [c, a] });
    assert_eq!(client.post(&format!("/servers/{a}/settings/copy"), to).await.0, StatusCode::NO_CONTENT);
    assert_eq!(client.get(&format!("/servers/{c}/settings")).await.1["XPMultiplier"], "7");
    assert_eq!(client.get(&format!("/servers/{c}/rules")).await.1, rules);
    let (_, d) = client.post(&copy, json!({ "name": "D" })).await;
    assert_eq!(client.get(&format!("/servers/{}/rules", d["id"].as_str().unwrap())).await.1, rules);
    assert_eq!(passwords(c).await, new);
    assert_eq!(client.get(&format!("/servers/{c}")).await.1["name"], "C");
}
