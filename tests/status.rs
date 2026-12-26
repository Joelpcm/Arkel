mod common;

use common::{create, panel};
use reqwest::StatusCode;
use serde_json::{Value, json};

#[tokio::test]
async fn the_public_page_only_tells_what_was_chosen() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let anybody = panel.client();
    let one = create(&admin, json!({ "name": "Uno", "map": "TheIsland", "max_players": 5 })).await;
    let two = create(&admin, json!({ "name": "Dos", "map": "Ragnarok", "max_players": 5 })).await;
    for (server, action) in [(&one, "start"), (&one, "backup"), (&two, "start")] {
        let task = json!({ "action": { "kind": action }, "schedule": "0 5 * * *", "timezone": "UTC" });
        assert_eq!(admin.post(&format!("/servers/{server}/tasks"), task).await.0, StatusCode::CREATED);
    }

    // Off, without a link.
    let before = admin.get("/settings").await.1["status"].clone();
    assert_eq!(before, json!({ "enabled": false, "servers": [], "names": true, "link": null }));
    for guess in ["null", "", "x"] {
        assert_eq!(anybody.get(&format!("/status/{guess}")).await.0, StatusCode::NOT_FOUND);
    }
    let new = |enabled: bool| json!({ "enabled": enabled, "servers": [one], "names": true, "link": "mine" });
    let put = async |client: &common::Client, body: Value| {
        client.call(reqwest::Method::PUT, "/settings/status", body).await.0
    };
    assert_eq!(put(&anybody, new(true)).await, StatusCode::UNAUTHORIZED);
    let mut some = new(true);
    some["servers"] = json!([one, "deleted"]);
    assert_eq!(put(&admin, some).await, StatusCode::NO_CONTENT);
    assert_eq!(admin.get("/settings").await.1["status"]["servers"], json!([one]));

    // Nobody chooses the link.
    let link = async || admin.get("/settings").await.1["status"]["link"].as_str().unwrap().to_owned();
    let first = link().await;
    assert_eq!(first.len(), 64);
    let (status, mut shown) = anybody.get(&format!("/status/{first}")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(shown[0]["next"]["at"].take().is_i64());
    assert_eq!(
        shown,
        json!([{
            "name": "Uno", "map": "TheIsland", "phase": "stopped", "max_players": 5, "online": 0,
            "players": [], "events": [], "next": { "kind": "start", "at": null },
        }])
    );

    // The old link and a page that is off tell nothing.
    assert_eq!(admin.post("/settings/status/link", json!({})).await.0, StatusCode::NO_CONTENT);
    let second = link().await;
    assert_eq!(anybody.get(&format!("/status/{first}")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(anybody.get(&format!("/status/{second}")).await.0, StatusCode::OK);
    assert_eq!(put(&admin, new(false)).await, StatusCode::NO_CONTENT);
    assert_eq!(anybody.get(&format!("/status/{second}")).await.0, StatusCode::NOT_FOUND);
}
