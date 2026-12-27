//! Settings of what each server does on its own, such as answering in the
//! chat, each kept as JSON under its name.

use crate::{app::App, error::Result};
use rusqlite::{OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};

/// What was saved, or the default when nothing was. Fields added later take
/// their default too.
pub fn read<T: DeserializeOwned + Default>(app: &App, server: &str, name: &str) -> Result<T> {
    let saved: Option<String> = app.db.with(|c| {
        c.query_row("SELECT settings FROM features WHERE server_id = ?1 AND name = ?2", [server, name], |row| {
            row.get(0)
        })
        .optional()
    })?;
    Ok(saved.map(|text| serde_json::from_str(&text)).transpose()?.unwrap_or_default())
}

pub fn write<T: Serialize>(app: &App, server: &str, name: &str, settings: &T) -> Result<()> {
    let text = serde_json::to_string(settings)?;
    app.db.with(|c| {
        c.execute(
            "INSERT OR REPLACE INTO features (server_id, name, settings) VALUES (?1, ?2, ?3)",
            params![server, name, text],
        )
    })?;
    Ok(())
}

/// For a copy of a server.
pub fn copy(app: &App, from: &str, to: &str) -> Result<()> {
    app.db.with(|c| {
        c.execute(
            "INSERT OR REPLACE INTO features (server_id, name, settings)
             SELECT ?2, name, settings FROM features WHERE server_id = ?1",
            [from, to],
        )
    })?;
    Ok(())
}
