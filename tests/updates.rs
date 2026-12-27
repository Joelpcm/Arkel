mod common;

use arkel::{tasks, update};
use common::{Client, code, create, discord, finished, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

async fn started(client: &Client, name: &str) -> String {
    let id = create(client, json!({ "name": name, "map": "TheIsland", "max_players": 5 })).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(client, &id, |view| view["phase"] == "running").await;
    id
}

/// Wait for the last operation of the shared game.
async fn update_ended(client: &Client) -> Value {
    ended(client, "update").await
}

async fn ended(client: &Client, kind: &str) -> Value {
    for _ in 0..400 {
        let (_, list) = client.get("/operations").await;
        let last = list.as_array().unwrap().iter().rfind(|op| op["kind"] == kind && op["server"].is_null()).cloned();
        if let Some(last) = last.filter(|op| op["status"] != "running") {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("never ended: {:#}", client.get("/operations").await.1);
}

#[tokio::test]
async fn update_closes_saves_and_reopens_every_map() {
    let panel = panel().await;
    let client = panel.admin().await;
    let seen = discord(&panel).await;
    let token = "abcdefghijklmnopqrstuvwxyz0123456789";
    let webhook = format!("https://discord.com/api/webhooks/123456789012345678/{token}");
    let body = json!({ "webhook": webhook, "events": ["update", "join", "down"], "language": "en" });
    assert_eq!(client.call(Method::PUT, "/settings/discord", body).await.0, StatusCode::NO_CONTENT);
    assert_eq!(client.post("/settings/discord/test", json!({})).await.0, StatusCode::NO_CONTENT);
    let shown = client.get("/settings").await.1;
    assert_eq!(shown["discord"]["configured"], true);
    assert!(!shown.to_string().contains(token));
    let stored = panel.app.db.setting("discord.webhook").unwrap().unwrap();
    assert!(!stored.contains(token), "encrypted at rest");

    assert_eq!(code(&client.post("/game/update", json!({})).await), "not_installed");
    let (a, b) = (started(&client, "A").await, started(&client, "B *1*").await);
    let stopped = create(&client, json!({ "name": "C", "map": "Ragnarok", "max_players": 5 })).await;
    let old = client.get("/game").await.1["build"].clone();
    client.post("/game/update", json!({})).await;
    assert_eq!(update_ended(&client).await["error"][0], "up_to_date");

    *panel.engine.build.lock() += 1;
    let (_, game) = client.post("/game/check", json!({})).await;
    assert_ne!(game["latest"], game["build"]);
    panel.engine.print(&b, "[2020.12.26-04.20.01:000][216]x: Old [UniqueNetId:1 Platform:None] joined this ARK!");
    let now = chrono::Utc::now().format("[%Y.%m.%d-%H.%M.%S:000][216]");
    panel.engine.print(&b, &format!("{now}x: @everyone [UniqueNetId:1 Platform:None] joined this ARK!"));

    assert_eq!(client.post("/game/update", json!({ "minutes": 5 })).await.0, StatusCode::ACCEPTED);
    let end = update_ended(&client).await;
    assert_eq!(end["status"], "done", "{end}");
    let (_, game) = client.get("/game").await;
    assert!(game["build"] == game["latest"] && game["build"] != old);
    for id in [&a, &b] {
        assert!(panel.engine.running(id));
        assert_eq!(client.get(&format!("/servers/{id}/backups")).await.1[0]["reason"], "before_update");
    }
    assert!(!panel.engine.running(&stopped));

    tokio::time::sleep(Duration::from_millis(300)).await;
    let seen = seen.lock().clone();
    let texts: Vec<_> = seen.iter().map(|(_, body)| body["content"].as_str().unwrap()).collect();
    assert_eq!(texts.len(), 4, "{texts:?}");
    assert!(texts[1].contains("new version") && texts[3].contains("ARK updated"));
    assert_eq!(texts[2], "🟢 **\\@everyone** joined **B \\*1\\***");
    assert!(
        seen.iter().all(|(path, body)| path.ends_with(token) && body["allowed_mentions"] == json!({ "parse": [] }))
    );
}

#[tokio::test]
async fn nothing_changes_when_a_map_cannot_save() {
    let panel = panel().await;
    let client = panel.admin().await;
    let (a, b) = (started(&client, "A").await, started(&client, "B").await);
    let old = client.get("/game").await.1["build"].clone();
    *panel.engine.build.lock() += 1;
    *panel.engine.save_fails.lock() = true;
    client.post("/game/update", json!({})).await;
    let end = update_ended(&client).await;
    assert_eq!(end["error"][0], "save_failed", "{end}");
    assert_eq!(client.get("/game").await.1["build"], old);
    assert!(panel.engine.running(&a) && panel.engine.running(&b));

    // Automatic updates do not insist with the same version.
    let settings = json!({ "auto": true, "minutes": 0, "backup": false, "hour": null, "timezone": "UTC" });
    assert_eq!(client.call(Method::PUT, "/settings/updates", settings).await.0, StatusCode::NO_CONTENT);
    *panel.engine.save_fails.lock() = false;
    update::turn(&panel.app).await.unwrap();
    assert!(!panel.app.ops.busy(None));
    *panel.engine.build.lock() += 1;
    client.post("/game/check", json!({})).await;
    update::turn(&panel.app).await.unwrap();
    let end = update_ended(&client).await;
    assert_eq!(end["status"], "done", "{end}");
}

#[tokio::test]
async fn the_files_are_checked_with_the_maps_closed() {
    let panel = panel().await;
    let client = panel.admin().await;
    let seen = discord(&panel).await;
    let webhook = "https://discord.com/api/webhooks/123456789012345678/abcdefghijklmnopqrstuvwxyz0123456789";
    let body = json!({ "webhook": webhook, "events": ["update", "failed"], "language": "es" });
    client.call(Method::PUT, "/settings/discord", body).await;
    assert_eq!(code(&client.post("/game/verify", json!({})).await), "not_installed");
    let id = started(&client, "A").await;
    let stopped = create(&client, json!({ "name": "C", "map": "Ragnarok", "max_players": 5 })).await;
    // Downloading it all from scratch is as good as checking it.
    assert!(client.get("/game").await.1["verified_at"].is_number());
    panel.app.db.set_setting("game.verified_at", None).unwrap();

    assert_eq!(code(&client.post("/game/verify", json!({ "minutes": 61 })).await), "bad_minutes");
    assert_eq!(client.post("/game/verify", json!({ "minutes": 0 })).await.0, StatusCode::ACCEPTED);
    let end = ended(&client, "verify").await;
    assert_eq!(end["status"], "done", "{end}");
    assert_eq!(panel.engine.jobs.lock().last().unwrap(), "install install validate");
    assert!(panel.engine.running(&id) && !panel.engine.running(&stopped));
    assert_eq!(client.get(&format!("/servers/{id}/backups")).await.1[0]["reason"], "before_verify");
    assert!(client.get("/game").await.1["verified_at"].is_number());
    let audit = client.get("/audit").await.1;
    assert!(audit.to_string().contains("game.verify"), "{audit}");

    // Nothing to download: all was fine, and nobody is told.
    *panel.engine.job_log.lock() = vec![
        "Update state (0x5) verifying install, progress: 50.00 (4 / 9)",
        "Success! App '2430930' fully installed.",
    ];
    client.post("/game/verify", json!({})).await;
    assert_eq!(ended(&client, "verify").await["status"], "done");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let texts: Vec<_> = seen.lock().iter().map(|(_, body)| body["content"].as_str().unwrap().to_owned()).collect();
    assert_eq!(texts, ["🔧 Se comprobaron los archivos de ARK y se volvieron a descargar los que estaban mal."]);

    // On its own: as often as chosen, and never with a version waiting.
    let settings = json!({ "auto": false, "minutes": 0, "backup": false, "hour": null, "timezone": "UTC",
        "verify": "weekly", "verify_after": true });
    assert_eq!(client.call(Method::PUT, "/settings/updates", settings).await.0, StatusCode::NO_CONTENT);
    update::turn(&panel.app).await.unwrap();
    assert!(!panel.app.ops.busy(None), "checked a moment ago");
    let old = (chrono::Utc::now().timestamp() - 8 * 86_400).to_string();
    panel.app.db.set_setting("game.verified_at", Some(&old)).unwrap();
    *panel.engine.build.lock() += 1;
    client.post("/game/check", json!({})).await;
    update::turn(&panel.app).await.unwrap();
    assert!(!panel.app.ops.busy(None), "a new version is waiting");
    *panel.engine.build.lock() -= 1;
    client.post("/game/check", json!({})).await;
    update::turn(&panel.app).await.unwrap();
    assert_eq!(ended(&client, "verify").await["status"], "done");
    assert_eq!(client.get("/settings").await.1["updates"]["verify"], "weekly");
}

#[tokio::test]
async fn players_are_warned_and_it_can_be_cancelled() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = started(&client, "A").await;
    *panel.engine.players.lock() = "0. Joel, 0002abc".into();
    let restart = format!("/servers/{id}/restart");
    assert_eq!(code(&client.post(&restart, json!({ "minutes": 61 })).await), "bad_minutes");
    let (_, operation) = client.post(&restart, json!({ "minutes": 5 })).await;
    let cancel = format!("/operations/{}/cancel", operation["id"].as_str().unwrap());
    for _ in 0..100 {
        if panel.engine.commands.lock().len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        *panel.engine.commands.lock(),
        ["ServerChat El servidor se reiniciara en 5 minutos.", "Broadcast El servidor se reiniciara en 5 minutos."]
    );
    assert_eq!(client.post(&cancel, Value::Null).await.0, StatusCode::NO_CONTENT);
    let end = finished(&client).await;
    assert_eq!((&end["kind"], &end["status"]), (&json!("restart"), &json!("cancelled")));
    assert!(panel.engine.running(&id));
    assert_eq!(code(&client.post(&cancel, Value::Null).await), "too_late");

    // Nobody left: no reason to wait.
    client.post(&restart, json!({ "minutes": 5 })).await;
    *panel.engine.players.lock() = "No Players Connected".into();
    panel.engine.print(&id, "[2026.12.26-04.20.01:000][216]x: Joel [UniqueNetId:1 Platform:None] left this ARK!");
    let end = finished(&client).await;
    assert_eq!(end["status"], "done", "{end}");
}

#[tokio::test]
async fn tasks_do_other_things() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = started(&client, "A").await;
    finished(&client).await;
    let path = format!("/servers/{id}/tasks");
    let add = async |action: Value| {
        let body = json!({ "action": action, "schedule": "0 5 * * *", "timezone": "UTC" });
        client.post(&path, body).await
    };
    assert_eq!(code(&add(json!({ "kind": "command", "command": "DoExit" })).await), "use_stop");
    let mut last = Vec::new();
    for action in [
        json!({ "kind": "message", "text": "Hola" }),
        json!({ "kind": "start" }),
        json!({ "kind": "restart", "minutes": 5 }),
        json!({ "kind": "stop", "minutes": 0 }),
        json!({ "kind": "restart", "minutes": 0 }),
    ] {
        let (status, task) = add(action).await;
        assert_eq!(status, StatusCode::CREATED, "{task}");
        until(&client, &id, |view| view["phase"] != "starting").await;
        let task = tasks::get(&panel.app, &id, task["id"].as_str().unwrap()).unwrap();
        tasks::run_task(&panel.app, &task).await.unwrap();
        last.push(tasks::get(&panel.app, &id, &task.id).unwrap().last_status.unwrap());
    }
    assert_eq!(last, ["done", "skipped", "done", "done", "skipped"]);
    assert_eq!(*panel.engine.commands.lock(), ["ServerChat Hola"]);
    assert!(!panel.engine.running(&id));
}

/// With a full disk nothing can be written down: a restart must not come
/// every ten seconds.
#[tokio::test]
async fn a_task_that_cannot_be_put_off_is_not_done() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = started(&client, "A").await;
    finished(&client).await;
    until(&client, &id, |view| view["phase"] != "starting").await;
    let new = |action: Value| json!({ "action": action, "schedule": "0 5 * * *", "timezone": "UTC" });
    let path = format!("/servers/{id}/tasks");
    let (_, message) = client.post(&path, new(json!({ "kind": "message", "text": "Hola" }))).await;
    let (_, stop) = client.post(&path, new(json!({ "kind": "stop", "minutes": 0 }))).await;
    let due = chrono::Utc::now().timestamp() - 5;
    panel.app.db.with(|c| c.execute("UPDATE tasks SET next_at = ?1", [due])).unwrap();
    let get = |task: &Value| tasks::get(&panel.app, &id, task["id"].as_str().unwrap()).unwrap();

    let full = "CREATE TRIGGER full BEFORE UPDATE ON tasks BEGIN SELECT RAISE(ABORT, 'full'); END";
    panel.app.db.with(|c| c.execute_batch(full)).unwrap();
    assert!(tasks::run_task(&panel.app, &get(&message)).await.is_err());
    assert!(panel.engine.commands.lock().is_empty());
    panel.app.db.with(|c| c.execute_batch("DROP TRIGGER full")).unwrap();
    tasks::run_task(&panel.app, &get(&message)).await.unwrap();
    assert_eq!(*panel.engine.commands.lock(), ["ServerChat Hola"]);
    assert!(get(&message).next_at.unwrap() > due + 5);

    // While something else is going on it waits for its turn.
    arkel::ops::start(&panel.app, "backup", Some(&id), |_| std::future::pending()).unwrap();
    tasks::run_task(&panel.app, &get(&stop)).await.unwrap();
    assert_eq!((get(&stop).next_at, get(&stop).last_status), (Some(due), None));
}
