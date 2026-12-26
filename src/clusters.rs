//! Groups of maps that players can travel between.

use crate::{
    app::App,
    crypto,
    db::now,
    error::{Error, Result},
    files,
    live::Event,
    servers,
};
use rusqlite::{Row, params};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The members are in the servers' own configuration.
#[derive(Clone, Debug, Serialize)]
pub struct Cluster {
    /// Also what the game receives as `-clusterid`.
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

#[derive(Deserialize)]
pub struct Edit {
    pub name: String,
    pub servers: Vec<String>,
}

/// Where the game leaves what travels between maps.
pub fn folder(id: &str) -> PathBuf {
    PathBuf::from("clusters").join(id)
}

fn read(row: &Row) -> rusqlite::Result<Cluster> {
    Ok(Cluster { id: row.get(0)?, name: row.get(1)?, created_at: row.get(2)? })
}

pub fn list(app: &App) -> Result<Vec<Cluster>> {
    app.db.with(|c| {
        let mut query = c.prepare("SELECT id, name, created_at FROM clusters ORDER BY created_at, rowid")?;
        query.query_map([], read)?.collect()
    })
}

pub fn get(app: &App, id: &str) -> Result<Cluster> {
    list(app)?.into_iter().find(|cluster| cluster.id == id).ok_or_else(|| Error::not_found("Cluster"))
}

fn check_name(app: &App, name: &str, id: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 63 || name.chars().any(char::is_control) {
        return Err(Error::invalid("bad_name", "The name needs 1 to 63 characters"));
    }
    if list(app)?.iter().any(|other| other.id != id && other.name.to_lowercase() == name.to_lowercase()) {
        return Err(Error::conflict("name_taken", "Another one already has that name"));
    }
    Ok(name.to_owned())
}

fn announce(app: &App) -> Result<()> {
    app.live.send(Event::Clusters(list(app)?));
    Ok(())
}

/// Make the members of a cluster exactly these servers.
fn set_members(app: &App, id: &str, members: &[String]) -> Result<()> {
    for mut server in servers::list(app)? {
        let inside = server.config.cluster.as_deref() == Some(id);
        let wanted = members.contains(&server.id);
        if inside != wanted {
            server.config.cluster = wanted.then(|| id.to_owned());
            servers::save(app, &server)?;
            servers::announce(app, &server);
        }
    }
    Ok(())
}

pub fn create(app: &App, new: Edit) -> Result<Cluster> {
    let cluster = Cluster { name: check_name(app, &new.name, "")?, id: crypto::new_id(), created_at: now() };
    files::shared_dir(app, "clusters")?;
    files::shared_dir(app, folder(&cluster.id))?;
    app.db.with(|c| {
        c.execute(
            "INSERT INTO clusters (id, name, created_at) VALUES (?1, ?2, ?3)",
            params![cluster.id, cluster.name, cluster.created_at],
        )
    })?;
    // First the name, then the servers that refer to it.
    announce(app)?;
    set_members(app, &cluster.id, &new.servers)?;
    Ok(cluster)
}

pub fn edit(app: &App, id: &str, change: Edit) -> Result<Cluster> {
    get(app, id)?;
    let name = check_name(app, &change.name, id)?;
    app.db.with(|c| c.execute("UPDATE clusters SET name = ?2 WHERE id = ?1", params![id, name]))?;
    set_members(app, id, &change.servers)?;
    announce(app)?;
    get(app, id)
}

/// Delete a cluster and what players had uploaded and not yet collected.
pub async fn delete(app: &App, id: &str) -> Result<()> {
    get(app, id)?;
    for server in servers::list(app)? {
        if server.config.cluster.as_deref() == Some(id)
            && app.engine.inspect_server(&server.id).await?.is_some_and(|state| state.running)
        {
            return Err(Error::conflict("running", "Stop the server first"));
        }
    }
    set_members(app, id, &[])?;
    app.db.with(|c| c.execute("DELETE FROM clusters WHERE id = ?1", [id]))?;
    let path = app.config.data_dir.join(folder(id));
    tokio::task::spawn_blocking(move || match std::fs::remove_dir_all(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    })
    .await??;
    announce(app)
}
