mod common;

use arkel::{news, panel_backup, panel_update};
use common::{code, discord, panel};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

#[tokio::test]
async fn it_tells_about_new_versions_of_the_panel() {
    let panel = panel().await;
    let client = panel.admin().await;
    let seen = discord(&panel).await;
    let webhook = "https://discord.com/api/webhooks/123456789012345678/abcdefghijklmnopqrstuvwxyz";
    let body = json!({ "webhook": webhook, "events": ["update"], "language": "es" });
    client.call(Method::PUT, "/settings/discord", body).await;

    assert_eq!(client.get("/game").await.1["panel"], Value::Null);
    let (_, before) = client.get("/news").await;
    assert_eq!((&before["watched"], &before["newer"]), (&json!(false), &json!([])));
    assert_eq!(before["older"][0]["version"], before["version"]);
    news::look(&panel.app).unwrap();

    assert!(news::receive(&panel.app.config, "hola".as_bytes()).is_err());
    let text = "## 999.0.0\n### Español\n- <b>Dinos</b>.\n### English\n- Dinos.\n## 0.0.1\n### Español\n- Nada.\n";
    news::receive(&panel.app.config, text.as_bytes()).unwrap();
    for _ in 0..2 {
        news::look(&panel.app).unwrap();
    }
    assert_eq!(client.get("/game").await.1["panel"], "999.0.0");
    let (_, after) = client.get("/news").await;
    assert_eq!(after["newer"], json!([{ "version": "999.0.0", "es": ["<b>Dinos</b>."], "en": ["Dinos."] }]));
    assert_eq!((&after["watched"], &after["source"]), (&json!(true), &json!("/home/ark/Arkel")));
    tokio::time::sleep(Duration::from_millis(200)).await;
    let texts: Vec<_> = seen.lock().iter().map(|(_, body)| body["content"].as_str().unwrap().to_owned()).collect();
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert!(texts[0].contains("999\\.0\\.0"));
    assert_eq!(panel.client().get("/news").await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_panel_asks_the_machine_to_update_it() {
    let panel = panel().await;
    let client = panel.admin().await;
    let ask = |want: &str| client.post("/news/update", json!({ "want": want }));
    let folder = panel.dir.path().join("update");
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    let state = async || client.get("/news").await.1["update"].clone();
    assert_eq!(state().await, Value::Null);
    assert_eq!(code(&ask("install").await), "panel_up_to_date");
    assert_eq!(ask("rm -rf /").await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(!folder.exists());

    assert_eq!(ask("check").await.0, StatusCode::ACCEPTED);
    assert_eq!(std::fs::read_to_string(folder.join("request")).unwrap(), "check");
    assert_eq!(code(&ask("check").await), "already_updating");
    std::fs::remove_file(folder.join("request")).unwrap();
    news::receive(&panel.app.config, "## 999.0.0\n### Español\n- Uno.\n### English\n- One.\n".as_bytes()).unwrap();
    write("state", "check 1000\ndone\n");
    assert_eq!(state().await["status"], "done");

    // A copy of the panel goes first.
    assert!(panel_backup::newest(&panel.app).is_none());
    assert_eq!(ask("install").await.0, StatusCode::ACCEPTED);
    assert!(panel_backup::newest(&panel.app).is_some());
    assert_eq!(std::fs::read_to_string(folder.join("request")).unwrap(), "install");
    let pending = state().await;
    assert_eq!((&pending["status"], &pending["step"]), (&json!("running"), &Value::Null));

    // Nobody takes it.
    let old = std::time::SystemTime::now() - Duration::from_secs(120);
    std::fs::File::options().write(true).open(folder.join("request")).unwrap().set_modified(old).unwrap();
    assert_eq!(state().await["error"], "no_answer");
    std::fs::remove_file(folder.join("request")).unwrap();
    write("state", "install 1000\nstep download\nstep build\n");
    assert_eq!((&state().await["status"], &state().await["step"]), (&json!("running"), &json!("build")));
    assert_eq!(code(&ask("install").await), "already_updating");
    write("state", "install 1000\nstep build\nfailed build\n");
    write("log", &format!("{}\nthe end\n", "x".repeat(20_000)));
    assert_eq!(state().await["error"], "build");
    assert_eq!(client.get("/news/log").await.1, "the end\n");

    panel_update::started(&panel.app).unwrap();
    panel.app.db.set_setting("panel.version", Some("0.0.1")).unwrap();
    for _ in 0..2 {
        panel_update::started(&panel.app).unwrap();
    }
    let (_, log) = client.get("/audit?group=settings").await;
    let actions: Vec<_> = log.as_array().unwrap().iter().map(|entry| entry["action"].as_str().unwrap()).collect();
    assert_eq!(actions, ["settings.panel_updated", "settings.update_panel"], "{log}");
    assert_eq!(panel.client().post("/news/update", json!({ "want": "check" })).await.0, StatusCode::UNAUTHORIZED);
}
