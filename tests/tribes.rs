mod common;

use common::{create, panel, until};
use serde_json::{Value, json};
use std::time::Duration;

#[tokio::test]
async fn the_panel_keeps_what_happens_to_each_tribe() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let id = create(&admin, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    admin.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&admin, &id, |view| view["phase"] == "running").await;
    let print = |tribe: &str, text: &str| {
        let line =
            format!("[2026.12.26-04.20.01:000][216]2026.12.26_04.20.01: Tribe {tribe}: Day 3, 01:02:03: {text})");
        panel.engine.print(&id, &line);
    };
    print("Dodos, ID 1", "Joel Tamed a Dodo - Lvl 1 (Dodo)!");
    print("Dodos, ID 1", "Joel Tamed a Dodo - Lvl 1 (Dodo)!");
    print("Rexes, ID 2", "<RichColor Color=\"1, 0, 0, 1\">Your 'Stone Wall' was destroyed!</>");
    print("Super Dodos, ID 1", "Your Dodo - Lvl 1 (Dodo) was killed!");

    let path = format!("/servers/{id}/tribe-log");
    let mut log = Value::Null;
    for _ in 0..100 {
        log = admin.get(&path).await.1;
        if log["entries"].as_array().unwrap().len() == 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let texts = |log: &Value| -> Vec<String> {
        log["entries"].as_array().unwrap().iter().map(|entry| entry["text"].as_str().unwrap().to_owned()).collect()
    };
    let (tame, wall, death) = (
        "Joel Tamed a Dodo - Lvl 1 (Dodo)!",
        "Your 'Stone Wall' was destroyed!",
        "Your Dodo - Lvl 1 (Dodo) was killed!",
    );
    assert_eq!(texts(&log), [death, wall, tame], "once each, the latest first");
    assert_eq!(log["more"], false);
    assert_eq!(
        log["tribes"],
        json!([{ "id": "2", "name": "Rexes", "entries": 1 }, { "id": "1", "name": "Super Dodos", "entries": 2 }])
    );
    let before = log["entries"][1]["id"].as_i64().unwrap();
    for (search, expected) in [
        ("tribe=1".to_owned(), vec![death, tame]),
        ("kind=destroyed".to_owned(), vec![wall]),
        ("q=dodo&kind=tame".to_owned(), vec![tame]),
        (format!("before={before}"), vec![tame]),
    ] {
        assert_eq!(texts(&admin.get(&format!("{path}?{search}")).await.1), expected, "{search}");
    }
}
