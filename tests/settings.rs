mod common;

use common::{code, panel};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

#[tokio::test]
async fn files_keep_what_the_panel_does_not_know() {
    let panel = panel().await;
    let client = panel.admin().await;
    let body = json!({ "name": "A", "map": "TheIsland", "max_players": 5, "join_password": "entra" });
    let id = client.post("/servers", body).await.1["id"].as_str().unwrap().to_owned();
    let user = format!("/servers/{id}/files/user");
    let disk = panel.dir.path().join(format!("servers/{id}/config/GameUserSettings.ini"));

    let (_, file) = client.get(&user).await;
    let text = file["content"].as_str().unwrap();
    assert!(text.contains("ServerAdminPassword=********") && !text.contains("entra"));
    let secret = client.get(&format!("/servers/{id}/passwords")).await.1["admin"].as_str().unwrap().to_owned();

    // Comments, unknown keys and repeated keys written by hand survive.
    let mine = format!("; mis notas\n{text}\n[Inventada]\nLista=1\nLista=2\n");
    let edit = json!({ "content": mine.replace("SessionName=A", "SessionName=Otro"), "revision": file["revision"] });
    let saved = client.call(Method::PUT, &user, edit.clone()).await;
    assert_eq!(saved.0, StatusCode::OK, "{saved:?}");
    assert_eq!(client.get(&format!("/servers/{id}")).await.1["name"], "Otro");
    // Saving again from the old version would undo somebody's work.
    assert_eq!(code(&client.call(Method::PUT, &user, edit).await), "changed");

    let settings = format!("/servers/{id}/settings");
    let change = json!({ "XPMultiplier": "2", "Message": "Hola", "PerLevelStatsMultiplier_Player[7]": "3" });
    let (status, values) = client.call(Method::PATCH, &settings, change).await;
    assert_eq!((status, &values["XPMultiplier"], &values["Message"]), (StatusCode::OK, &json!("2"), &json!("Hola")));
    let raw = std::fs::read_to_string(&disk).unwrap();
    for piece in ["; mis notas\n", "[Inventada]\nLista=1\nLista=2\n", &secret, "ServerPassword=entra", "Message=Hola"] {
        assert!(raw.contains(piece), "{piece} not in\n{raw}");
    }
    client.call(Method::PATCH, &settings, json!({ "XPMultiplier": null })).await;
    assert!(!std::fs::read_to_string(&disk).unwrap().contains("XPMultiplier"));

    // What the panel needs cannot be removed from the file.
    let (_, file) = client.get(&user).await;
    let put = async |content: String| {
        client.call(Method::PUT, &user, json!({ "content": content, "revision": file["revision"] })).await
    };
    let text = file["content"].as_str().unwrap();
    assert_eq!(code(&put(text.replace("ServerAdminPassword=********", "")).await), "bad_password");
    assert_eq!(code(&put("x\0".into()).await), "bad_file");
    assert_eq!(put(text.replace("RCONEnabled=True", "RCONEnabled=False")).await.0, StatusCode::OK);
    assert!(std::fs::read_to_string(&disk).unwrap().contains("RCONEnabled=True"));
    assert_eq!(client.call(Method::GET, &format!("/servers/{id}/files/other"), Value::Null).await.0, 400);
    assert_eq!(client.get(&format!("{user}?live=true")).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lists_are_edited_without_touching_the_rest() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id =
        client.post("/servers", json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await.1["id"].clone();
    let base = format!("/servers/{}", id.as_str().unwrap());
    let file = format!("{base}/files/game");
    let (_, before) = client.get(&file).await;
    let mine =
        "[/script/shootergame.shootergamemode]\n; nota\nNPCReplacements=(FromClassName=\"A_C\",ToClassName=\"\")\n";
    let edit = json!({ "content": mine, "revision": before["revision"] });
    assert_eq!(client.call(Method::PUT, &file, edit).await.0, StatusCode::OK);

    let rules = format!("{base}/rules");
    let old = json!(["(FromClassName=\"A_C\",ToClassName=\"\")"]);
    assert_eq!(client.get(&rules).await.1, json!({ "NPCReplacements": old }));
    let engrams = json!(["(EngramClassName=\"EngramEntry_Bow_C\",EngramHidden=True)", "(EngramClassName=\"B_C\")"]);
    let (status, now) = client.call(Method::PATCH, &rules, json!({ "OverrideNamedEngramEntries": engrams })).await;
    assert_eq!(
        (status, now),
        (StatusCode::OK, json!({ "NPCReplacements": old, "OverrideNamedEngramEntries": engrams }))
    );
    assert!(client.get(&file).await.1["content"].as_str().unwrap().starts_with(mine));
    client.call(Method::PATCH, &rules, json!({ "NPCReplacements": [] })).await;
    assert!(!client.get(&file).await.1["content"].as_str().unwrap().contains("NPCReplacements"));

    let wrong = client.call(Method::PATCH, &rules, json!({ "ServerAdminPassword": ["x"] })).await;
    assert_eq!(code(&wrong), "unknown_setting");
    // Nothing to choose from until the game is installed.
    assert_eq!(client.get(&format!("{base}/classes")).await.1, json!({}));
}
