mod common;

use arkel::disk::Watch;
use common::{code, create, discord, panel};
use reqwest::{Method, StatusCode};
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn it_warns_before_the_disk_is_full() {
    let panel = panel().await;
    let client = panel.admin().await;
    let seen = discord(&panel).await;
    let webhook = "https://discord.com/api/webhooks/123456789012345678/abcdefghijklmnopqrstuvwxyz";
    let body = json!({ "webhook": webhook, "events": ["disk"], "language": "es" });
    client.call(Method::PUT, "/settings/discord", body).await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let world = panel.dir.path().join(format!("servers/{id}/saved/SavedArks/x.ark"));
    std::fs::create_dir_all(world.parent().unwrap()).unwrap();
    std::fs::write(world, vec![1; 5000]).unwrap();

    let warn = async |gb: u32| client.call(Method::PUT, "/settings/disk", json!({ "warn_gb": gb })).await;
    assert_eq!(code(&warn(0).await), "bad_setting");
    assert_eq!(warn(1).await.0, StatusCode::NO_CONTENT);
    assert_eq!(client.get("/game").await.1["disk"], "fine");
    Watch::new(&panel.app).look(&panel.app).unwrap();
    // More than the disk of any machine that runs this.
    warn(100_000).await;
    assert_eq!(client.get("/settings").await.1["disk"]["warn_gb"], 100_000);
    assert_ne!(client.get("/game").await.1["disk"], "fine");
    // Nor does it say it again after a restart of the panel.
    for _ in 0..2 {
        Watch::new(&panel.app).look(&panel.app).unwrap();
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let seen = seen.lock().clone();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert!(seen[0].1["content"].as_str().unwrap().contains("sitio en el disco"));

    let (_, usage) = client.get("/disk").await;
    assert_eq!((&usage["servers"][0]["name"], &usage["servers"][0]["backups"]), (&json!("A"), &json!(0)));
    assert!(usage["servers"][0]["world"].as_u64().unwrap() >= 5000);
    assert!(usage["total"].as_u64() > usage["free"].as_u64());
}
