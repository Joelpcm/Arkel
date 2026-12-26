mod common;

use common::{code, create, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

#[tokio::test]
async fn members_share_a_folder_and_an_identifier() {
    let panel = panel().await;
    let client = panel.admin().await;
    let a = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let (status, cluster) = client.post("/clusters", json!({ "name": " Mi clúster ", "servers": [a] })).await;
    assert_eq!((status, &cluster["name"]), (StatusCode::CREATED, &json!("Mi clúster")));
    let id = cluster["id"].as_str().unwrap();
    assert_eq!(code(&client.post("/clusters", json!({ "name": "mi CLÚSTER", "servers": [] })).await), "name_taken");
    let new = json!({ "name": "B", "map": "Ragnarok", "max_players": 5, "cluster": id });
    let b = create(&client, new).await;
    let lost = json!({ "name": "C", "map": "Ragnarok", "max_players": 5, "cluster": "../x" });
    assert_eq!(code(&client.post("/servers", lost).await), "not_found");

    for server in [&a, &b] {
        client.post(&format!("/servers/{server}/start"), Value::Null).await;
        until(&client, server, |view| view["phase"] == "running").await;
        let containers = panel.engine.containers.lock();
        let spec = &containers[server].spec;
        assert!(spec.args.contains(&format!("-clusterid={id}")));
        let mount = spec.mounts.iter().find(|mount| mount.target.ends_with("Saved/clusters")).unwrap();
        assert_eq!(mount.source, std::path::Path::new("clusters").join(id));
    }

    let path = format!("/clusters/{id}");
    assert_eq!(code(&client.call(Method::DELETE, &path, Value::Null).await), "running");
    // B leaves: it notices when it starts again.
    let edit = json!({ "name": "Otro", "servers": [a] });
    assert_eq!(client.call(Method::PUT, &path, edit).await.0, StatusCode::OK);
    let view = until(&client, &b, |view| view["needs_restart"] == true).await;
    assert_eq!(view["cluster"], Value::Null);
    client.post(&format!("/servers/{a}/stop"), Value::Null).await;
    until(&client, &a, |view| view["phase"] == "stopped").await;
    assert!(panel.dir.path().join("clusters").join(id).exists());
    assert_eq!(client.call(Method::DELETE, &path, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert!(!panel.dir.path().join("clusters").join(id).exists());
    assert_eq!(client.get("/clusters").await.1, json!([]));
    assert_eq!(client.get(&format!("/servers/{a}")).await.1["cluster"], Value::Null);
}
