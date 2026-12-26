mod common;

use arkel::{
    db::now,
    history::{self, Sample},
};
use common::{create, panel, until};
use reqwest::Method;
use serde_json::{Value, json};

#[tokio::test]
async fn use_is_noted_while_the_map_runs() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let path = format!("/servers/{id}/history?hours=24");
    let (_, empty) = client.get(&path).await;
    assert_eq!(empty["points"], json!([]));

    client.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    let (_, live) = client.get(&path).await;
    assert_eq!(live["points"].as_array().unwrap().len(), 1, "{live}");

    // Three hours ago, three samples in the same interval.
    let at = (now() - 3 * 3600) / 3600 * 3600;
    panel
        .app
        .db
        .with(|c| {
            c.execute("DELETE FROM usage", [])?;
            for (minute, cpu, players, fps) in [(0, 10.0, 1, Some(30)), (1, 30.0, 4, Some(12)), (2, 20.0, 1, None)] {
                c.execute(
                    "INSERT INTO usage VALUES (?1, ?2, ?3, 100, ?4, ?5)",
                    (&id, at + minute * 60, cpu, players, fps),
                )?;
            }
            c.execute("INSERT INTO usage VALUES (?1, 5, 1, 1, 1, 1)", [&id])
        })
        .unwrap();
    let (_, old) = client.get(&path).await;
    assert_eq!(old["points"], json!([{ "at": at, "cpu": 20.0, "memory": 100.0, "players": 4, "fps": 12 }]));
    assert_eq!(old["step"], 360);
    let (_, hour) = client.get(&format!("/servers/{id}/history?hours=1")).await;
    assert_eq!(hour["points"], json!([]));

    // Only a month is kept.
    history::note(&panel.app, &id, Sample { cpu: 1.0, memory: 1, players: 0, fps: None }).unwrap();
    let rows = panel.app.db.with(|c| c.query_row("SELECT count(*) FROM usage", [], |r| r.get::<_, i64>(0))).unwrap();
    assert_eq!(rows, 4);
    client.call(Method::DELETE, &format!("/servers/{id}"), Value::Null).await;
}
