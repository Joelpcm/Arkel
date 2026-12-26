mod common;

use common::{Client, Panel, code, create, discord, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

/// A line of the game's log, some seconds from now.
fn line(seconds: i64, text: &str) -> String {
    let at = chrono::Utc::now() + chrono::TimeDelta::seconds(seconds);
    format!("[{}:000][216]{}: {text}", at.format("%Y.%m.%d-%H.%M.%S"), at.format("%Y.%m.%d_%H.%M.%S"))
}

async fn started(panel: &Panel, client: &Client) -> String {
    let id = create(client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(client, &id, |view| view["phase"] == "running").await;
    *panel.engine.players.lock() = "0. Joel, 0002fa4e000000000000000000000001".into();
    panel.app.live.with(&id, |live| live.players_at = 0);
    panel.app.live.wake();
    until(client, &id, |view| view["players"][0]["name"] == "Joel").await;
    id
}

/// Wait until there are some messages, oldest first.
async fn messages(client: &Client, id: &str, search: &str, count: usize) -> Vec<Value> {
    let mut last = Vec::new();
    for _ in 0..200 {
        let (_, page) = client.get(&format!("/servers/{id}/chat{search}")).await;
        last = page["messages"].as_array().unwrap().clone();
        last.reverse();
        if last.len() >= count {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(last.len(), count, "{last:?}");
    last
}

#[tokio::test]
async fn the_chat_is_read_and_written_from_the_panel() {
    let panel = panel().await;
    let client = panel.admin().await;
    let seen = discord(&panel).await;
    let webhook = "https://discord.com/api/webhooks/123456789012345678/abcdefghijklmnopqrstuvwxyz";
    let body = json!({ "webhook": webhook, "events": ["chat"], "language": "es" });
    client.call(Method::PUT, "/settings/discord", body).await;
    let id = started(&panel, &client).await;
    let path = format!("/servers/{id}/chat");

    let hello = line(0, "Joel (Rexy): hola a @everyone");
    panel.engine.print(&id, &hello);
    // Read again, as after a restart of the panel.
    panel.engine.print(&id, &hello);
    assert_eq!(client.post(&path, json!({ "text": " ¡Mañana reinicio! " })).await.0, StatusCode::NO_CONTENT);
    assert_eq!(panel.engine.commands.lock().last().unwrap(), "ServerChat Manana reinicio!");
    panel.engine.print(&id, &line(1, "SERVER: Manana reinicio!"));
    panel.engine.print(&id, &line(2, "SERVER: Aviso del panel"));
    panel.engine.print(&id, &line(3, "Joel (Rexy): vale"));
    let all = messages(&client, &id, "", 4).await;
    let short = |message: &Value| [&message["player"], &message["user"], &message["text"]].map(Value::to_owned);
    assert_eq!(short(&all[0]), [json!("Joel"), Value::Null, json!("hola a @everyone")]);
    assert_eq!(short(&all[1]), [Value::Null, json!("admin"), json!("Manana reinicio!")]);
    assert_eq!(short(&all[2]), [Value::Null, Value::Null, json!("Aviso del panel")]);
    assert_eq!(all[0]["character"], "Rexy");
    assert_eq!(messages(&client, &id, "?q=REXY", 2).await[1]["text"], "vale");
    assert_eq!(messages(&client, &id, "?players=true", 2).await[1]["text"], "vale");
    assert_eq!(messages(&client, &id, &format!("?before={}", all[1]["id"]), 1).await[0], all[0]);

    tokio::time::sleep(Duration::from_millis(200)).await;
    let texts: Vec<_> = seen.lock().iter().map(|(_, body)| body["content"].as_str().unwrap().to_owned()).collect();
    assert_eq!(texts, ["💬 **Joel** (A): hola a \\@everyone", "💬 **Joel** (A): vale"]);

    assert_eq!(code(&client.post(&path, json!({ "text": " " })).await), "bad_command");
    assert_eq!(client.post(&path, json!({ "text": "DoExit" })).await.0, StatusCode::NO_CONTENT);
    client.post(&format!("/servers/{id}/stop"), json!({})).await;
    until(&client, &id, |view| view["phase"] == "stopped").await;
    assert_eq!(code(&client.post(&path, json!({ "text": "hola" })).await), "not_ready");
}

#[tokio::test]
async fn it_asks_the_game_until_the_log_has_the_chat() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = started(&panel, &client).await;
    let ask = |text: &str| {
        *panel.engine.chat.lock() = text.into();
        panel.app.live.with(&id, |live| live.chat_at = 0);
        panel.app.live.wake();
    };
    ask("Joel (Rexy): hola\nSERVER: Aviso\nesto no es de nadie");
    let all = messages(&client, &id, "", 2).await;
    assert_eq!((&all[0]["text"], &all[1]["text"]), (&json!("hola"), &json!("Aviso")));
    // The same one, late, in the log: from now on that is enough.
    panel.engine.print(&id, &line(-1, "Joel (Rexy): hola"));
    panel.engine.print(&id, &line(1, "Joel (Rexy): adios"));
    assert_eq!(messages(&client, &id, "", 3).await[2]["text"], "adios");
    ask("Joel (Rexy): no se pregunta");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!panel.engine.chat.lock().is_empty());
    messages(&client, &id, "", 3).await;
}
