mod common;

use arkel::news;
use common::{discord, panel};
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
