mod common;

use common::{Client, PASSWORD, code, create, panel};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

async fn invite(client: &Client, roles: Value) -> String {
    let (status, body) = client.post("/invitations", json!({ "roles": roles, "days": 7 })).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["token"].as_str().unwrap().to_owned()
}

fn answer(token: &str, name: &str) -> Value {
    json!({ "token": token, "username": name, "password": PASSWORD, "language": "en" })
}

#[tokio::test]
async fn a_link_makes_one_account_with_its_roles() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let server = create(&admin, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let token = invite(&admin, json!([{ "role": "operator", "server": server }])).await;

    let (_, list) = admin.get("/invitations").await;
    assert_eq!((&list[0]["by"], &list[0]["roles"][0]["role"]), (&json!("admin"), &json!("operator")));
    assert!(!list.to_string().contains(&token));

    let mut ana = panel.client();
    assert_eq!(ana.post("/join/look", json!({ "token": token })).await.1, json!({ "by": "admin" }));
    assert_eq!(code(&ana.post("/join/look", json!({ "token": "x" })).await), "bad_invitation");
    // What is wrong with the answer does not spend the link.
    assert_eq!(code(&ana.post("/join", answer(&token, "ADMIN")).await), "username_taken");
    let mut weak = answer(&token, "ana");
    weak["password"] = "short".into();
    assert_eq!(code(&ana.post("/join", weak).await), "weak_password");

    let (status, user) = ana.sign_in("/join", answer(&token, "ana")).await;
    assert_eq!(status, StatusCode::OK, "{user}");
    assert_eq!((&user["language"], &user["global"]), (&json!("en"), &json!([])));
    assert_eq!(ana.get(&format!("/servers/{server}")).await.0, StatusCode::OK);
    assert_eq!(ana.get("/invitations").await.0, StatusCode::FORBIDDEN);

    assert_eq!(code(&ana.post("/join", answer(&token, "bea")).await), "bad_invitation");
    assert_eq!(admin.get("/invitations").await.1, json!([]));
    let (_, log) = admin.get("/audit?group=user").await;
    assert_eq!(
        (&log[0]["action"], &log[0]["username"], &log[0]["detail"]),
        (&json!("user.join"), &json!("ana"), &json!("admin"))
    );
}

#[tokio::test]
async fn only_one_of_two_at_once_gets_in() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let token = invite(&admin, json!([])).await;
    let (a, b) = (panel.client(), panel.client());
    let (a, b) = tokio::join!(a.post("/join", answer(&token, "ana")), b.post("/join", answer(&token, "bea")));
    let mut codes = [code(&a), code(&b)];
    codes.sort_unstable();
    assert_eq!(codes, ["", "bad_invitation"]);
}

#[tokio::test]
async fn a_link_is_worth_what_its_owner_is() {
    let panel = panel().await;
    let admin = panel.admin().await;
    let role = json!({ "name": "Encargado", "permissions": ["users.manage", "servers.power"] });
    let role = admin.post("/roles", role).await.1["id"].clone();
    let own = json!([{ "role": role, "server": null }]);
    let (_, boss) = admin.post("/users", json!({ "username": "boss", "password": PASSWORD, "roles": own })).await;
    let boss = format!("/users/{}", boss["id"].as_str().unwrap());
    let mut client = panel.client();
    client.sign_in("/auth/login", json!({ "username": "boss", "password": PASSWORD })).await;

    let everything = json!({ "roles": [{ "role": "admin", "server": null }], "days": 1 });
    assert_eq!(code(&client.post("/invitations", everything).await), "more_than_you");
    for days in [0, 31] {
        assert_eq!(code(&client.post("/invitations", json!({ "roles": [], "days": days })).await), "bad_setting");
    }

    let token = invite(&client, own.clone()).await;
    let look = async || panel.client().post("/join/look", json!({ "token": token })).await;
    assert_eq!(look().await.0, StatusCode::OK);
    // While they may not invite, neither may their links.
    admin.call(Method::PATCH, &boss, json!({ "roles": [] })).await;
    assert_eq!(code(&look().await), "bad_invitation");
    admin.call(Method::PATCH, &boss, json!({ "roles": own })).await;
    assert_eq!(look().await.0, StatusCode::OK);
    admin.call(Method::PATCH, &boss, json!({ "active": false })).await;
    assert_eq!(code(&panel.client().post("/join", answer(&token, "ana")).await), "bad_invitation");
    admin.call(Method::DELETE, &boss, Value::Null).await;
    assert_eq!(admin.get("/invitations").await.1, json!([]));

    // Removed, or too old.
    let token = invite(&admin, json!([])).await;
    let id = admin.get("/invitations").await.1[0]["id"].as_str().unwrap().to_owned();
    let one = format!("/invitations/{id}");
    assert_eq!(admin.call(Method::DELETE, &one, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(admin.call(Method::DELETE, &one, Value::Null).await.0, StatusCode::NOT_FOUND);
    assert_eq!(code(&panel.client().post("/join", answer(&token, "ana")).await), "bad_invitation");
    let token = invite(&admin, json!([])).await;
    panel.app.db.with(|c| c.execute("UPDATE invitations SET expires_at = 1", [])).unwrap();
    assert_eq!(code(&panel.client().post("/join", answer(&token, "ana")).await), "bad_invitation");
}
