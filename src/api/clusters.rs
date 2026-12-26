//! Clusters.

use super::{Body, Shared};
use crate::{
    app::App,
    auth::{User, audit},
    clusters::{self, Cluster, Edit},
    error::Result,
    files,
};
use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    routing::{get, put},
};
use serde::Serialize;

pub fn routes() -> Router<App> {
    Router::new().route("/clusters", get(list).post(create)).route("/clusters/{id}", put(edit).delete(remove))
}

#[derive(Serialize)]
struct View {
    #[serde(flatten)]
    cluster: Cluster,
    /// Bytes of characters, items and dinos on their way.
    size: u64,
}

async fn list(app: Shared, _: User) -> Result<Json<Vec<View>>> {
    let size = |cluster: &Cluster| files::size(&app.config.data_dir.join(clusters::folder(&cluster.id)));
    let list = clusters::list(&app)?;
    Ok(Json(list.into_iter().map(|cluster| View { size: size(&cluster), cluster }).collect()))
}

async fn create(app: Shared, user: User, Body(new): Body<Edit>) -> Result<(StatusCode, Json<Cluster>)> {
    user.require("clusters.edit")?;
    let cluster = clusters::create(&app, new)?;
    audit(&app.db, Some(&user), "cluster.create", None, &cluster.name);
    Ok((StatusCode::CREATED, Json(cluster)))
}

async fn edit(app: Shared, user: User, Path(id): Path<String>, Body(change): Body<Edit>) -> Result<Json<Cluster>> {
    user.require("clusters.edit")?;
    let cluster = clusters::edit(&app, &id, change)?;
    audit(&app.db, Some(&user), "cluster.edit", None, &cluster.name);
    Ok(Json(cluster))
}

async fn remove(app: Shared, user: User, Path(id): Path<String>) -> Result<StatusCode> {
    user.require("clusters.edit")?;
    let cluster = clusters::get(&app, &id)?;
    clusters::delete(&app, &id).await?;
    audit(&app.db, Some(&user), "cluster.delete", None, &cluster.name);
    Ok(StatusCode::NO_CONTENT)
}
