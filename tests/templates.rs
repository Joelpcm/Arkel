mod common;

use common::{PASSWORD, code, create, panel};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

#[tokio::test]
async fn templates_are_shared_and_checked() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let id = create(&admin, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let mut people = Vec::new();
    for (name, role) in [("ana", "editor"), ("eva", "editor"), ("leo", "viewer")] {
        let role = if role == "editor" {
            let role = json!({ "name": format!("Editor {name}"), "permissions": ["config.edit"] });
            admin.post("/roles", role).await.1["id"].clone()
        } else {
            json!(role)
        };
        let new = json!({ "username": name, "password": PASSWORD, "roles": [{ "role": role, "server": id }] });
        assert_eq!(admin.post("/users", new).await.0, StatusCode::CREATED);
        let mut client = panel.client();
        client.sign_in("/auth/login", json!({ "username": name, "password": PASSWORD })).await;
        people.push(client);
    }
    let [ana, eva, leo] = &people[..] else { unreachable!() };

    let good = json!({
        "name": " Sin rex ", "parts": ["creatures", "form", "creatures"],
        "settings": { "XPMultiplier": "3" }, "rules": { "PreventDinoTameClassNames": ["\"Rex_Character_BP_C\""] },
    });
    for (field, value, wrong) in [
        ("name", json!(" "), "bad_name"),
        ("parts", json!([]), "empty_template"),
        ("settings", json!({ "ServerAdminPassword": "x" }), "unknown_setting"),
        ("rules", json!({ "NPCReplacements": ["(a"] }), "bad_setting"),
    ] {
        let mut bad = good.clone();
        bad[field] = value;
        assert_eq!(code(&ana.post("/templates", bad).await), wrong);
    }
    assert_eq!(leo.post("/templates", good.clone()).await.0, StatusCode::FORBIDDEN);
    let (status, made) = ana.post("/templates", good).await;
    assert_eq!(status, StatusCode::CREATED);

    let all = eva.get("/templates").await.1;
    assert_eq!((&all[0]["name"], &all[0]["author"]), (&json!("Sin rex"), &json!("ana")));
    assert_eq!((&all[0]["parts"], &all[0]["settings"]["XPMultiplier"]), (&json!(["form", "creatures"]), &json!("3")));
    let one = format!("/templates/{}", made.as_str().unwrap());
    assert_eq!(eva.call(Method::DELETE, &one, Value::Null).await.0, StatusCode::FORBIDDEN);
    assert_eq!(ana.call(Method::DELETE, &one, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(admin.call(Method::DELETE, &one, Value::Null).await.0, StatusCode::NOT_FOUND);
}
