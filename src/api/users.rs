//! Accounts, roles and the audit log.

use super::{Body, Shared};
use crate::{
    app::App,
    auth::{PERMISSIONS, User, audit},
    error::Result,
    invitations::{self, Invitation},
    users::{self, Account, Change, Entry, Filter, NewRole, NewUser, Role},
};
use axum::{
    Json, Router,
    extract::{Path, Query},
    http::StatusCode,
    routing::{delete, get, patch, put},
};
use serde_json::{Value, json};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/users", get(list).post(create))
        .route("/users/{id}", patch(edit).delete(remove))
        .route("/invitations", get(invitations).post(invite))
        .route("/invitations/{id}", delete(uninvite))
        .route("/roles", get(roles).post(create_role))
        .route("/roles/{id}", put(edit_role).delete(remove_role))
        .route("/audit", get(log))
        .route("/audit/people", get(people))
}

async fn list(app: Shared, user: User) -> Result<Json<Vec<Account>>> {
    user.require("users.manage")?;
    Ok(Json(users::list(&app)?))
}

async fn create(app: Shared, user: User, Body(new): Body<NewUser>) -> Result<(StatusCode, Json<Account>)> {
    user.require("users.manage")?;
    let account = users::create(&app, &user, new).await?;
    audit(&app.db, Some(&user), "user.create", None, &account.username);
    Ok((StatusCode::CREATED, Json(account)))
}

async fn edit(app: Shared, user: User, Path(id): Path<String>, Body(change): Body<Change>) -> Result<Json<Account>> {
    user.require("users.manage")?;
    let password = change.password.is_some();
    let account = users::edit(&app, &user, &id, change).await?;
    let action = if password { "user.password" } else { "user.edit" };
    audit(&app.db, Some(&user), action, None, &account.username);
    Ok(Json(account))
}

async fn remove(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    user.require("users.manage")?;
    let account = users::delete(&app, &user, &id)?;
    audit(&app.db, Some(&user), "user.delete", None, &account.username);
    Ok(StatusCode::NO_CONTENT)
}

async fn invitations(app: Shared, user: User) -> Result<Json<Vec<Invitation>>> {
    user.require("users.manage")?;
    Ok(Json(invitations::list(&app)?))
}

async fn invite(app: Shared, user: User, Body(new): Body<invitations::New>) -> Result<(StatusCode, Json<Value>)> {
    user.require("users.manage")?;
    let token = invitations::create(&app, &user, &new)?;
    audit(&app.db, Some(&user), "user.invite", None, "");
    Ok((StatusCode::CREATED, Json(json!({ "token": token }))))
}

async fn uninvite(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    user.require("users.manage")?;
    invitations::delete(&app, &id)?;
    audit(&app.db, Some(&user), "user.uninvite", None, "");
    Ok(StatusCode::NO_CONTENT)
}

/// The roles, and every permission there is.
async fn roles(app: Shared, user: User) -> Result<Json<Value>> {
    user.require("users.manage")?;
    let permissions: Vec<_> =
        PERMISSIONS.iter().map(|(name, per_server)| json!({ "name": name, "per_server": per_server })).collect();
    Ok(Json(json!({ "roles": users::roles(&app)?, "permissions": permissions })))
}

async fn create_role(app: Shared, user: User, Body(new): Body<NewRole>) -> Result<(StatusCode, Json<Role>)> {
    user.require("users.manage")?;
    let role = users::create_role(&app, &user, new)?;
    audit(&app.db, Some(&user), "role.create", None, &role.name);
    Ok((StatusCode::CREATED, Json(role)))
}

async fn edit_role(app: Shared, user: User, Path(id): Path<String>, Body(new): Body<NewRole>) -> Result<Json<Role>> {
    user.require("users.manage")?;
    let role = users::edit_role(&app, &user, &id, new)?;
    audit(&app.db, Some(&user), "role.edit", None, &role.name);
    Ok(Json(role))
}

async fn remove_role(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    user.require("users.manage")?;
    let role = users::delete_role(&app, &user, &id)?;
    audit(&app.db, Some(&user), "role.delete", None, &role.name);
    Ok(StatusCode::NO_CONTENT)
}

async fn log(app: Shared, user: User, Query(filter): Query<Filter>) -> Result<Json<Vec<Entry>>> {
    user.require("audit.view")?;
    Ok(Json(users::audit_log(&app, &filter)?))
}

async fn people(app: Shared, user: User) -> Result<Json<Vec<String>>> {
    user.require("audit.view")?;
    Ok(Json(users::audit_people(&app)?))
}
