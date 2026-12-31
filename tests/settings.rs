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
async fn options_without_a_place_are_written_by_name() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = common::create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let extras = format!("/servers/{id}/extras");
    assert_eq!(client.get(&extras).await.1, json!([]));
    let one = |key: &str, value: Value| json!([{ "file": "user", "key": key, "value": value }]);
    let (status, now) = client.call(Method::PATCH, &extras, one("BrandNew", json!("5"))).await;
    assert_eq!((status, &now), (StatusCode::OK, &one("BrandNew", json!("5"))));
    let disk = panel.dir.path().join(format!("servers/{id}/config/GameUserSettings.ini"));
    let raw = std::fs::read_to_string(&disk).unwrap();
    let section = raw.split("[ServerSettings]").nth(1).unwrap().split("\n[").next().unwrap();
    assert!(section.contains("\nBrandNew=5"), "{raw}");
    assert!(raw.contains("RCONEnabled=True") && raw.contains("ServerAdminPassword="));

    // Those with a place of their own go there.
    for key in ["ServerPassword", "xpmultiplier"] {
        assert_eq!(code(&client.call(Method::PATCH, &extras, one(key, json!("9"))).await), "known_option");
    }
    // The settings added to the forms, each in its file.
    let change = json!({ "DisableCryopodFridgeRequirement": "True", "AlphaKillXPMultiplier": "2" });
    client.call(Method::PATCH, &format!("/servers/{id}/settings"), change).await;
    let game = std::fs::read_to_string(disk.with_file_name("Game.ini")).unwrap();
    let raw = std::fs::read_to_string(&disk).unwrap();
    assert!(raw.contains("DisableCryopodFridgeRequirement=True") && game.contains("AlphaKillXPMultiplier=2"));
    assert_eq!(client.get(&extras).await.1, one("BrandNew", json!("5")));
    // The history has it too.
    let versions = client.get(&format!("/servers/{id}/versions")).await.1.to_string();
    assert!(versions.contains("BrandNew"), "{versions}");

    let viewer =
        json!({ "username": "leo", "password": common::PASSWORD, "roles": [{ "role": "viewer", "server": id }] });
    assert_eq!(client.post("/users", viewer).await.0, StatusCode::CREATED);
    let mut leo = panel.client();
    leo.sign_in("/auth/login", json!({ "username": "leo", "password": common::PASSWORD })).await;
    assert_eq!(leo.call(Method::PATCH, &extras, one("BrandNew", json!("6"))).await.0, StatusCode::FORBIDDEN);

    let (_, now) = client.call(Method::PATCH, &extras, one("BrandNew", Value::Null)).await;
    assert_eq!(now, json!([]));
    assert!(!std::fs::read_to_string(&disk).unwrap().contains("BrandNew"));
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
    let settings = format!("{base}/settings");
    let wrong = client.call(Method::PATCH, &settings, json!({ "SupplyCrateLootQualityMultiplier": "6" })).await;
    assert_eq!(code(&wrong), "out_of_range");
    // Nothing to choose from until the game is installed.
    assert_eq!(client.get(&format!("{base}/classes")).await.1, json!({}));
}

#[tokio::test]
async fn a_change_can_be_undone() {
    let panel = panel().await;
    let client = panel.admin().await;
    let new = json!({ "name": "A", "map": "TheIsland", "max_players": 5, "settings": { "XPMultiplier": "1.5" } });
    let id = client.post("/servers", new).await.1["id"].as_str().unwrap().to_owned();
    let base = format!("/servers/{id}");
    let versions = async || client.get(&format!("{base}/versions")).await.1;
    assert_eq!(versions().await, json!([]));

    client.call(Method::PATCH, &format!("{base}/settings"), json!({ "XPMultiplier": "2" })).await;
    let ban = json!({ "PreventDinoTameClassNames": ["\"Rex_Character_BP_C\""] });
    client.call(Method::PATCH, &format!("{base}/rules"), ban.clone()).await;
    // Neither a new name nor a new password are settings.
    client.call(Method::PATCH, &base, json!({ "name": "B" })).await;
    client.call(Method::PUT, &format!("{base}/passwords"), json!({ "admin": "otherpassword", "join": "" })).await;

    let all = versions().await;
    assert_eq!(all.as_array().unwrap().len(), 2, "{all}");
    assert!(!all.to_string().contains("password"));
    assert_eq!(all[0]["author"], "admin");
    let banned = json!([{ "key": "PreventDinoTameClassNames", "names": ["Rex_Character_BP_C"] }]);
    assert_eq!(all[0]["changes"], banned);
    assert_eq!(all[1]["changes"], json!([{ "key": "XPMultiplier", "before": "1.5", "after": "2" }]));

    // Before both changes.
    let undo = format!("{base}/versions/{}/restore", all[1]["previous"]);
    assert_eq!(client.post(&undo, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(client.get(&format!("{base}/settings")).await.1["XPMultiplier"], "1.5");
    assert_eq!(client.get(&format!("{base}/rules")).await.1, json!({}));
    assert_eq!(client.get(&base).await.1["name"], "B");
    assert_eq!(client.get(&format!("{base}/passwords")).await.1["admin"], "otherpassword");
    // Empty asks for a new one; a short one is still a mistake.
    let set = async |admin: &str| {
        client.call(Method::PUT, &format!("{base}/passwords"), json!({ "admin": admin, "join": "" })).await.0
    };
    assert_eq!(set("short").await, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(set("").await, StatusCode::NO_CONTENT);
    let made_up = client.get(&format!("{base}/passwords")).await.1["admin"].as_str().unwrap().to_owned();
    assert_eq!(made_up.len(), 20);
    // Going back can be undone too.
    let all = versions().await;
    assert_eq!((all.as_array().unwrap().len(), all[0]["changes"].as_array().unwrap().len()), (3, 2));
    client.post(&format!("{base}/versions/{}/restore", all[0]["previous"]), Value::Null).await;
    assert_eq!(client.get(&format!("{base}/rules")).await.1, ban);

    let other = client.post("/servers", json!({ "name": "C", "map": "TheIsland", "max_players": 5 })).await.1;
    let wrong = format!("/servers/{}/versions/{}/restore", other["id"].as_str().unwrap(), all[0]["id"]);
    assert_eq!(client.post(&wrong, Value::Null).await.0, StatusCode::NOT_FOUND);
}
