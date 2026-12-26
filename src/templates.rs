//! Pieces of the settings saved with a name, to use them in other servers.

use crate::{
    app::App,
    auth::User,
    catalog::Files,
    crypto,
    db::now,
    error::{Error, Result},
    rules::{self, Rules},
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MOST: i64 = 200;
/// Of all its settings together.
const LONGEST: usize = 2 << 20;

/// What a template changes; the rest of the settings stay as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Form,
    Stats,
    Levels,
    Creatures,
    Areas,
    Engrams,
    Items,
    Crates,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Data {
    pub parts: Vec<Part>,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    #[serde(default)]
    pub rules: Rules,
}

#[derive(Deserialize)]
pub struct New {
    pub name: String,
    #[serde(flatten)]
    pub data: Data,
}

#[derive(Serialize)]
pub struct Template {
    pub id: String,
    pub name: String,
    pub author: String,
    pub at: i64,
    #[serde(flatten)]
    pub data: Data,
}

pub fn list(app: &App) -> Result<Vec<Template>> {
    type Row = (String, String, String, i64, String);
    let rows: Vec<Row> = app.db.with(|c| {
        c.prepare("SELECT id, name, author, at, data FROM templates ORDER BY name COLLATE NOCASE")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect()
    })?;
    rows.into_iter()
        .map(|(id, name, author, at, data)| Ok(Template { id, name, author, at, data: serde_json::from_str(&data)? }))
        .collect()
}

pub fn create(app: &App, user: &User, new: New) -> Result<String> {
    let name = new.name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.contains(char::is_control) {
        return Err(Error::invalid("bad_name", "The name must have between 1 and 60 characters"));
    }
    let mut data = new.data;
    data.parts.sort_unstable();
    data.parts.dedup();
    if data.parts.is_empty() {
        return Err(Error::invalid("empty_template", "Choose something to save"));
    }
    // The same rules as in a server.
    let mut files = Files::default();
    files.apply(&data.settings.iter().map(|(key, value)| (key.clone(), Some(value.clone()))).collect())?;
    rules::apply(&mut files, &data.rules)?;
    let text = serde_json::to_string(&data)?;
    if text.len() > LONGEST {
        return Err(Error::invalid("bad_file", "The template is too big"));
    }
    let id = crypto::new_id();
    let added = app.db.with(|c| {
        c.execute(
            "INSERT INTO templates (id, name, author, at, data)
             SELECT ?1, ?2, ?3, ?4, ?5 WHERE (SELECT count(*) FROM templates) < ?6",
            params![id, name, user.username, now(), text, MOST],
        )
    })?;
    if added == 0 {
        return Err(Error::invalid("too_many", "There are too many templates"));
    }
    Ok(id)
}

/// Whoever made it can delete it, and those who manage the panel.
pub fn delete(app: &App, user: &User, id: &str) -> Result<String> {
    let found: Option<(String, String)> = app.db.with(|c| {
        c.query_row("SELECT name, author FROM templates WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()
    })?;
    let (name, author) = found.ok_or_else(|| Error::not_found("Template"))?;
    if author != user.username {
        user.require("settings.manage")?;
    }
    app.db.with(|c| c.execute("DELETE FROM templates WHERE id = ?1", [id]))?;
    Ok(name)
}
