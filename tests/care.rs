mod common;

use arkel::care::{self, Decision, Look, Reason};
use common::{code, create, discord, finished, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

#[tokio::test]
async fn the_panel_restarts_a_map_on_its_own_and_it_is_no_crash() {
    let panel = panel().await;
    let client = panel.admin().await;
    let seen = discord(&panel).await;
    let webhook = "https://discord.com/api/webhooks/123456789012345678/abcdefghijklmnopqrstuvwxyz";
    let body = json!({ "webhook": webhook, "events": ["care", "down"], "language": "es" });
    client.call(Method::PUT, "/settings/discord", body).await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5, "memory_mb": 16384 })).await;
    let path = format!("/servers/{id}/care");

    let (_, saved) = client.get(&path).await;
    assert_eq!((&saved["idle"], &saved["idle_hours"], &saved["minutes"]), (&json!(false), &json!(24), &json!(10)));
    let mut wanted = saved.clone();
    wanted["memory"] = json!(true);
    wanted["memory_gb"] = json!(16);
    assert_eq!(code(&client.call(Method::PUT, &path, wanted.clone()).await), "memory_over_limit");
    wanted["memory_gb"] = json!(14);
    wanted["slow_fps"] = json!(0);
    assert_eq!(code(&client.call(Method::PUT, &path, wanted.clone()).await), "bad_care");
    wanted["slow_fps"] = json!(15);
    wanted["minutes"] = json!(0);
    let (status, saved) = client.call(Method::PUT, &path, wanted.clone()).await;
    assert_eq!((status, &saved), (StatusCode::OK, &wanted));
    assert_eq!(client.get(&path).await.1, wanted);

    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    let before = until(&client, &id, |view| view["phase"] == "running").await;
    finished(&client).await;
    let settings: care::Settings = serde_json::from_value(saved).unwrap();
    let now = chrono::Utc::now().timestamp();
    let look = Look { started_at: now - 7200, ready_at: now - 7200, memory: Some(15 << 30), ..Look::default() };
    care::act(&panel.app, &id, &Decision::Restart(Reason::Memory), &settings, &look, now).unwrap();
    until(&client, &id, |view| view["phase"] == "running" && view["started_at"] != before["started_at"]).await;
    let done = finished(&client).await;
    assert_eq!((&done["kind"], &done["status"]), (&json!("restart"), &json!("done")), "{done}");
    let view = client.get(&format!("/servers/{id}")).await.1;
    assert_eq!(view["failure"], Value::Null);

    let (_, log) = client.get("/audit?group=server").await;
    let entry = &log[0];
    assert_eq!(
        (&entry["action"], &entry["username"], &entry["detail"]),
        (&json!("server.auto_restart"), &json!("panel"), &json!("memory"))
    );
    // Only the restart: no crash to tell about.
    let text = || seen.lock().iter().map(|(_, body)| body["content"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while text().is_empty() && std::time::Instant::now() < end {
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert_eq!(text(), ["🔄 **A** se reinicia: usaba 15,0 GB de memoria"]);

    // Without permission to restart, nobody changes it.
    let (status, _) = panel.client().get(&path).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
