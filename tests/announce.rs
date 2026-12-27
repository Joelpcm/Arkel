mod common;

use common::{code, create, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

#[tokio::test]
async fn announcements_are_kept_and_tried_in_the_game() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "Isla ñ", "map": "TheIsland", "max_players": 5, "settings": { "XPMultiplier": "1.5", "TamingSpeedMultiplier": "10" } })).await;
    let path = format!("/servers/{id}/announcements");

    let (_, saved) = client.get(&path).await;
    assert_eq!(saved, json!({ "enabled": false, "every": 30, "messages": [], "big": false }));
    let wanted = json!({ "enabled": true, "every": 15, "messages": [" Únete al Discord ", "", "Reinicio en {reinicio}"], "big": true });
    let (status, saved) = client.call(Method::PUT, &path, wanted).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["messages"], json!(["Únete al Discord", "Reinicio en {reinicio}"]));
    assert_eq!(client.get(&path).await.1, saved);
    let bad = json!({ "enabled": true, "every": 15, "messages": ["Hola {player}"] });
    assert_eq!(code(&client.call(Method::PUT, &path, bad).await), "player_blank");
    let bad = json!({ "enabled": true, "every": 15, "messages": [] });
    assert_eq!(code(&client.call(Method::PUT, &path, bad).await), "empty_announcements");

    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    let tried = client.post(&path, json!({ "text": "Somos {conectados} en {servidor}", "big": true })).await;
    assert_eq!(tried.0, StatusCode::NO_CONTENT, "{tried:?}");
    let said: Vec<_> = panel.engine.commands.lock().iter().rev().take(2).rev().cloned().collect();
    assert_eq!(said, ["ServerChat Somos 0 en Isla n", "Broadcast Somos 0 en Isla n"]);
    assert_eq!(client.post(&path, json!({ "text": "Ritmos: {ritmos}" })).await.0, StatusCode::NO_CONTENT);
    assert_eq!(
        panel.engine.commands.lock().last().unwrap(),
        "ServerChat Ritmos: XP x1.5, recoleccion x1, doma x10, cria x1"
    );
    // Without a restart scheduled there is nothing to say.
    assert_eq!(code(&client.post(&path, json!({ "text": "Reinicio en {reinicio}" })).await), "blank_unknown");
}
