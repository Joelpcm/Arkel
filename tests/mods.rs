mod common;

use arkel::mods;
use axum::{
    Json, Router,
    extract::RawQuery,
    http::HeaderMap,
    routing::{get, post},
};
use common::{Client, Panel, code, create, finished, panel, until};
use parking_lot::Mutex;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::sync::Arc;

/// Stands in for CurseForge. Mod N has the server file `file`.
async fn curseforge(panel: &Panel, file: Arc<Mutex<u64>>) -> Arc<Mutex<Vec<String>>> {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let describe = move |id: u64| {
        json!({
            "id": id, "name": format!("Mod {id}"), "summary": "s", "authors": [{ "name": "a" }],
            "links": { "websiteUrl": "javascript:alert(1)" }, "mainFileId": 1,
            "latestFiles": [{ "id": *file.lock(), "fileName": "x-windowsserver.zip" }],
        })
    };
    let allowed = |headers: &HeaderMap| headers.get("x-api-key").is_some_and(|key| key == "$2a$good");
    let (copy, one) = (asked.clone(), describe.clone());
    let router = Router::new()
        .route(
            "/v1/mods/search",
            get(async move |headers: HeaderMap, RawQuery(query): RawQuery| {
                if !allowed(&headers) {
                    return Err(StatusCode::FORBIDDEN);
                }
                copy.lock().push(query.unwrap_or_default());
                Ok(Json(json!({ "data": [one(7), one(8)], "pagination": { "totalCount": 2 } })))
            }),
        )
        .route(
            "/v1/mods",
            post(async move |headers: HeaderMap, Json(body): Json<Value>| {
                assert!(allowed(&headers));
                let ids = body["modIds"].as_array().unwrap().clone();
                Json(json!({ "data": ids.iter().map(|id| describe(id.as_u64().unwrap())).collect::<Vec<_>>() }))
            }),
        );
    let address = panel.app.config.curseforge.strip_prefix("http://").unwrap();
    let listener = tokio::net::TcpListener::bind(address).await.unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await });
    asked
}

async fn put(client: &Client, path: &str, body: Value) -> (StatusCode, Value) {
    client.call(Method::PUT, path, body).await
}

/// What the game leaves after downloading a mod.
fn downloaded(panel: &Panel, server: &str, id: u64, file: u64) {
    let folder = panel.dir.path().join(format!("servers/{server}/mods/ModsUserData/83374"));
    std::fs::create_dir_all(&folder).unwrap();
    let library = json!({ "installedMods": [
        { "pathOnDisk": format!("83374/{id}_{file}"), "details": { "iD": id, "name": "From the game", "mainFileId": file } },
    ] });
    std::fs::write(folder.join("library.json"), format!("\u{feff}{library}")).unwrap();
}

#[tokio::test]
async fn lists_order_and_names() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let path = format!("/servers/{id}/mods");
    assert_eq!(code(&put(&client, &path, json!({ "mods": [0] })).await), "bad_mod");
    assert_eq!(code(&client.get("/mods/search?q=x").await), "no_curseforge_key");
    downloaded(&panel, &id, 9, 50);
    let (_, list) = put(&client, &path, json!({ "mods": [7, 9, 7] })).await;
    assert_eq!(list["search"], false);
    assert_eq!((&list["mods"][0]["id"], &list["mods"][0]["name"]), (&json!(7), &json!("")));
    assert_eq!((&list["mods"][1]["name"], &list["mods"][1]["installed"]), (&json!("From the game"), &json!(true)));
    assert!(list["mods"].get(2).is_none(), "once each");

    client.post(&format!("/servers/{id}/start"), json!({})).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    assert!(panel.engine.containers.lock()[&id].spec.args.contains(&"-mods=7,9".to_owned()));
    put(&client, &path, json!({ "mods": [9, 7] })).await;
    until(&client, &id, |view| view["needs_restart"] == true).await;

    // The game closes when it cannot install one.
    panel.engine.print(&id, "Mods not installed: 7, 9");
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    panel.engine.end(&id, 10);
    let view = until(&client, &id, |view| view["phase"] == "crashed").await;
    assert_eq!(view["failure"]["reason"], "mods");
    assert_eq!(view["failure"]["mods"], json!(["7", "From the game"]));
}

#[tokio::test]
async fn maps_of_mods() {
    let panel = panel().await;
    let client = panel.admin().await;
    for map in ["../x", "A B", "a?b", ""] {
        let body = json!({ "name": "A", "map": map, "map_mod": 5, "max_players": 5 });
        assert_eq!(code(&client.post("/servers", body).await), "bad_map_name", "{map}");
    }
    let id = create(&client, json!({ "name": "A", "map": "Svartalfheim_WP", "map_mod": 5, "max_players": 5 })).await;
    put(&client, &format!("/servers/{id}/mods"), json!({ "mods": [6, 5] })).await;
    client.post(&format!("/servers/{id}/start"), json!({})).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    let args = panel.engine.containers.lock()[&id].spec.args.clone();
    assert_eq!(args[0], "Svartalfheim_WP?listen");
    assert!(args.contains(&"-mods=5,6".to_owned()), "{args:?}");
    let path = format!("/servers/{id}");
    assert_eq!(code(&client.call(Method::PATCH, &path, json!({ "map": "Svartalfheim" })).await), "bad_map");
    let (_, view) = client.call(Method::PATCH, &path, json!({ "map": "Ragnarok" })).await;
    assert_eq!((&view["map"], &view["map_mod"]), (&json!("Ragnarok"), &Value::Null));
}

#[tokio::test]
async fn search_and_new_versions() {
    let panel = panel().await;
    let client = panel.admin().await;
    let file = Arc::new(Mutex::new(50));
    let asked = curseforge(&panel, file.clone()).await;
    let key = |key: &str| json!({ "key": key });
    assert_eq!(code(&put(&client, "/settings/curseforge", key("bad")).await), "bad_curseforge_key");
    assert_eq!(client.get("/settings").await.1["curseforge"], false);
    assert_eq!(put(&client, "/settings/curseforge", key(" $2a$good ")).await.0, StatusCode::NO_CONTENT);
    let settings = client.get("/settings").await.1;
    assert!(settings["curseforge"] == true && !settings.to_string().contains("good"));
    assert!(!panel.app.db.setting("curseforge.key").unwrap().unwrap().contains("good"), "encrypted");

    let (_, found) = client.get("/mods/search?q=big%20%26%20map&page=1").await;
    assert_eq!((&found["mods"][0]["name"], &found["mods"][0]["url"]), (&json!("Mod 7"), &Value::Null));
    assert!(asked.lock().last().unwrap().contains("searchFilter=big+%26+map&"));

    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let path = format!("/servers/{id}/mods");
    let (_, list) = put(&client, &path, json!({ "mods": [12] })).await;
    assert_eq!(list["mods"][0]["name"], "Mod 12", "asked for it");
    downloaded(&panel, &id, 12, 50);
    client.post(&format!("/servers/{id}/start"), json!({})).await;
    until(&client, &id, |view| view["phase"] == "running").await;
    assert_eq!(client.get(&path).await.1["mods"][0]["outdated"], false);

    *file.lock() = 51;
    let auto = json!({ "auto": true, "minutes": 0, "backup": true, "hour": null, "timezone": "UTC" });
    put(&client, "/settings/updates", auto).await;
    mods::turn(&panel.app).await.unwrap();
    assert_eq!(client.get(&path).await.1["mods"][0]["outdated"], true);
    assert_eq!(finished(&client).await["kind"], "restart");
    until(&client, &id, |view| view["phase"] == "running").await;
    let (_, copies) = client.get(&format!("/servers/{id}/backups")).await;
    assert_eq!((&copies[0]["reason"], &copies[0]["note"]), (&json!("before_mods"), &json!("Actualizados: Mod 12")));
    // The game did not take it: once is enough.
    let before = client.get("/operations").await.1.as_array().unwrap().len();
    mods::turn(&panel.app).await.unwrap();
    assert_eq!(client.get("/operations").await.1.as_array().unwrap().len(), before);

    put(&client, "/settings/curseforge", key("")).await;
    assert_eq!(client.get("/settings").await.1["curseforge"], false);
}
