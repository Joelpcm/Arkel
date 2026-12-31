mod common;

use common::{Client, PASSWORD, code, create, panel, until};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// Says that the house is wherever the test wants.
async fn house(url: &str) -> Arc<Mutex<&'static str>> {
    let address = Arc::new(Mutex::new("127.0.0.1"));
    let listener = tokio::net::TcpListener::bind(url.strip_prefix("http://").unwrap()).await.unwrap();
    let told = address.clone();
    let router = axum::Router::new().fallback(move || {
        let address = *told.lock().unwrap();
        async move { format!("{address}\n") }
    });
    tokio::spawn(async move { axum::serve(listener, router).await });
    address
}

async fn router(client: &Client, id: &str) -> Value {
    let network = client.get("/network").await.1;
    network["ways"].as_array().unwrap().iter().find(|way| way["server"] == id).unwrap()["router"].clone()
}

fn free() -> u16 {
    std::net::UdpSocket::bind("0.0.0.0:0").unwrap().local_addr().unwrap().port()
}

#[tokio::test]
async fn it_says_whether_the_router_lets_each_map_through() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let address = house(&panel.app.config.outside.address).await;
    let mut ids = Vec::new();
    for name in ["A", "B"] {
        let new = json!({ "name": name, "map": "TheIsland", "max_players": 5, "game_port": free() });
        ids.push(create(&admin, new).await);
    }
    let [a, b] = &ids[..] else { unreachable!() };
    assert_eq!(admin.get("/network").await.1["public"], "127.0.0.1");
    assert_eq!(router(&admin, a).await, "unknown");

    // Starting it is enough to know.
    admin.post(&format!("/servers/{a}/start"), Value::Null).await;
    until(&admin, a, |view| view["phase"] == "running").await;
    assert_eq!((router(&admin, a).await, router(&admin, b).await), (json!("open"), json!("unknown")));
    let check = async |id: &str| admin.post(&format!("/servers/{id}/router"), Value::Null).await;
    assert_eq!(code(&check(a).await), "port_in_use");

    // Nothing comes back from here, although it did in the other port.
    *address.lock().unwrap() = "192.0.2.1";
    assert_eq!(check(b).await.0, StatusCode::NO_CONTENT);
    assert_eq!((router(&admin, a).await, router(&admin, b).await), (json!("open"), json!("closed")));
    let checks = admin.get("/diagnosis").await.1;
    let closed: Vec<_> = checks.as_array().unwrap().iter().filter(|check| check["id"] == "router").collect();
    assert_eq!((closed.len(), &closed[0]["server"]), (1, &json!(b)));

    // Each one sees only their maps.
    let viewer = json!({ "username": "leo", "password": PASSWORD, "roles": [{ "role": "viewer", "server": a }] });
    assert_eq!(admin.post("/users", viewer).await.0, StatusCode::CREATED);
    let mut leo = panel.client();
    leo.sign_in("/auth/login", json!({ "username": "leo", "password": PASSWORD })).await;
    assert_eq!(leo.get("/network").await.1["ways"].as_array().unwrap().len(), 1);
    assert_eq!(leo.call(Method::POST, &format!("/servers/{a}/router"), Value::Null).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn without_internet_a_map_starts_all_the_same() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let id = create(&admin, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    admin.post(&format!("/servers/{id}/start"), Value::Null).await;
    until(&admin, &id, |view| view["phase"] == "running").await;
    assert_eq!(admin.get("/network").await.1["public"], Value::Null);
    assert_eq!(router(&admin, &id).await, "unknown");
}
