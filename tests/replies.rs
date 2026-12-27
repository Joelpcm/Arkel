mod common;

use common::{Client, Panel, code, create, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

const JOEL: &str = "0002fa4e000000000000000000000001";
const ANA: &str = "0002fa4e000000000000000000000002";
const EVA: &str = "0002fa4e000000000000000000000003";

/// A player writes in the chat, as the game puts it in its log.
fn says(panel: &Panel, id: &str, who: &str, text: &str) {
    let at = chrono::Utc::now();
    let at = (at.format("%Y.%m.%d-%H.%M.%S"), at.format("%Y.%m.%d_%H.%M.%S"));
    panel.engine.print(id, &format!("[{}:000][216]{}: {who} ({who}saurio): {text}", at.0, at.1));
}

/// The commands the panel sent since the last time, once it stops sending.
async fn sent(panel: &Panel, count: usize) -> Vec<String> {
    tokio::time::sleep(Duration::from_millis(if count == 0 { 1500 } else { 100 })).await;
    for _ in 0..60 {
        if panel.engine.commands.lock().iter().filter(|command| *command != "ListPlayers").count() >= count {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let all = std::mem::take(&mut *panel.engine.commands.lock());
    all.into_iter().filter(|command| !["ListPlayers", "GetChat"].contains(&command.as_str())).collect()
}

fn chat(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| format!("ServerChat {line}")).collect()
}

async fn save(client: &Client, id: &str, settings: Value) -> (StatusCode, Value) {
    client.call(Method::PUT, &format!("/servers/{id}/replies"), settings).await
}

#[tokio::test]
async fn players_get_answers_and_vote_for_the_day() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "Isla", "map": "TheIsland", "max_players": 5 })).await;
    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    let (_, off) = client.get(&format!("/servers/{id}/replies")).await;
    assert_eq!(off, json!({ "enabled": false, "answers": [], "votes": true, "share": 50, "timezone": "UTC" }));

    let answers = json!([
        { "word": "!Normas", "lines": ["1. Respeto, {jugador}", "2. Nada de cuevas"] },
        { "word": "discord", "lines": ["discord.gg/abc"] }
    ]);
    let settings =
        json!({ "enabled": true, "answers": answers, "votes": true, "share": 50, "timezone": "Europe/Madrid" });
    let mut bad = settings.clone();
    bad["answers"][1]["word"] = json!("hora");
    assert_eq!(code(&save(&client, &id, bad).await), "repeated_word");
    let (status, saved) = save(&client, &id, settings.clone()).await;
    assert_eq!((status, &saved["answers"][0]["word"]), (StatusCode::OK, &json!("normas")));

    *panel.engine.players.lock() = format!("0. Joel, {JOEL}\n1. Ana, {ANA}\n2. Eva, {EVA}");
    panel.app.live.with(&id, |live| live.players_at = 0);
    until(&client, &id, |view| view["players"].as_array().is_some_and(|players| players.len() == 3)).await;
    panel.engine.commands.lock().clear();

    says(&panel, &id, "Joel", "!normas");
    assert_eq!(sent(&panel, 2).await, chat(&["1. Respeto, Joel", "2. Nada de cuevas"]));
    says(&panel, &id, "Ana", "!NORMAS por favor");
    assert_eq!(sent(&panel, 0).await, chat(&[]), "not twice in a row");
    says(&panel, &id, "Ana", "!ayuda");
    assert_eq!(sent(&panel, 1).await, chat(&["Puedes escribir: !hora, !dia, !noche, !normas, !discord"]));
    says(&panel, &id, "Ana", "!hora");
    let time = sent(&panel, 1).await;
    assert!(time.len() == 1 && time[0].starts_with("ServerChat Son las "), "{time:?}");
    says(&panel, &id, "Ana", "hola, ¿qué tal? !normas");
    says(&panel, &id, "Ana", "!nada");
    assert_eq!(sent(&panel, 0).await, chat(&[]), "only what starts with it, and only what there is");

    // Two of three are needed.
    says(&panel, &id, "Ana", "!día");
    assert_eq!(sent(&panel, 1).await, chat(&["Ana quiere que se haga de dia: escribid !dia para votar (1/2, 2 min)."]));
    tokio::time::sleep(Duration::from_millis(1100)).await;
    says(&panel, &id, "Ana", "!dia");
    says(&panel, &id, "Joel", "!noche");
    assert_eq!(sent(&panel, 1).await, chat(&["Ya hay una votacion para que se haga de dia: escribid !dia."]));
    says(&panel, &id, "Eva", "!day");
    let won = sent(&panel, 2).await;
    assert_eq!(won, [chat(&["Votacion ganada: se hace de dia."]), vec!["SetTimeOfDay 08:00".to_owned()]].concat());
    // The same from the same player in the same second is the same line read twice.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    says(&panel, &id, "Joel", "!noche");
    assert_eq!(sent(&panel, 1).await, chat(&["Hay que esperar 10 min para otra votacion."]));

    let off = json!({ "enabled": false, "answers": answers, "votes": true, "share": 50, "timezone": "UTC" });
    save(&client, &id, off).await;
    says(&panel, &id, "Eva", "!discord");
    assert_eq!(sent(&panel, 0).await, chat(&[]));
}
