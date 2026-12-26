//! Copies of the backups in other places.

use crate::{
    app::App,
    backup::{self, Backup},
    crypto,
    db::now,
    error::{Error, Result},
    notify, ops, panel_backup,
    place::Place,
    servers,
};
use rusqlite::{Row, params};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf, time::Duration};

const TURN: Duration = Duration::from_secs(60);
/// Time to leave a place alone after it fails.
const REST: i64 = 600;
/// Copies of the panel kept in each place.
const PANELS: usize = 14;

pub struct Target {
    pub id: String,
    pub name: String,
    pub place: Place,
    pub enabled: bool,
    /// Automatic backups to keep of each server.
    pub keep: u16,
    pub last_at: Option<i64>,
    pub last_error: Option<String>,
}

#[derive(Deserialize)]
pub struct Edit {
    pub name: String,
    pub place: Place,
    pub enabled: bool,
    pub keep: u16,
}

/// A target as the interface sees it.
#[derive(Serialize)]
pub struct View {
    pub id: String,
    pub name: String,
    pub place: Place,
    pub enabled: bool,
    pub keep: u16,
    pub last_at: Option<i64>,
    pub last_error: Option<String>,
    pub copies: usize,
    /// Bytes it holds.
    pub size: u64,
    /// Backups waiting to be sent.
    pub pending: usize,
}

struct Copy {
    backup: Backup,
    key: String,
}

fn read(app: &App, row: &Row) -> rusqlite::Result<Result<Target>> {
    let (id, name, sealed): (String, String, String) = (row.get(0)?, row.get(1)?, row.get(2)?);
    let (enabled, keep, last_at, last_error) = (row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?);
    let place = app.vault.unseal(&sealed).and_then(|json| Ok(serde_json::from_str(&json)?));
    Ok(place.map(|place| Target { id, name, place, enabled, keep, last_at, last_error }))
}

pub fn targets(app: &App) -> Result<Vec<Target>> {
    app.db
        .with(|c| {
            c.prepare("SELECT id, name, place, enabled, keep, last_at, last_error FROM targets ORDER BY rowid")?
                .query_map([], |row| read(app, row))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })?
        .into_iter()
        .collect()
}

fn target(app: &App, id: &str) -> Result<Target> {
    targets(app)?.into_iter().find(|target| target.id == id).ok_or_else(|| Error::not_found("Place"))
}

fn copies(app: &App, target: &str) -> Result<Vec<Copy>> {
    app.db.with(|c| {
        c.prepare(
            "SELECT backup_id, server_id, created_at, reason, size, sha256, map, build, note, key FROM copies
             WHERE target_id = ?1 ORDER BY created_at DESC, rowid DESC",
        )?
        .query_map([target], |row| {
            let backup = Backup {
                id: row.get(0)?,
                server: row.get(1)?,
                created_at: row.get(2)?,
                reason: row.get(3)?,
                size: row.get::<_, i64>(4)? as u64,
                sha256: row.get(5)?,
                map: row.get(6)?,
                build: row.get(7)?,
                note: row.get(8)?,
            };
            Ok(Copy { backup, key: row.get(9)? })
        })?
        .collect()
    })
}

pub fn views(app: &App) -> Result<Vec<View>> {
    targets(app)?
        .into_iter()
        .map(|target| {
            let held = copies(app, &target.id)?;
            let pending = if target.enabled { plan(app, &target, &held)?.0.len() } else { 0 };
            Ok(View {
                copies: held.len(),
                size: held.iter().map(|copy| copy.backup.size).sum(),
                pending,
                id: target.id,
                name: target.name,
                place: target.place.without_secret(),
                enabled: target.enabled,
                keep: target.keep,
                last_at: target.last_at,
                last_error: target.last_error,
            })
        })
        .collect()
}

/// Add a place, or change the one with this id, after trying it.
pub async fn save(app: &App, id: Option<&str>, mut edit: Edit) -> Result<String> {
    let name: String = edit.name.trim().to_owned();
    if !(1..=60).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return Err(Error::invalid("bad_name", "The name needs 1 to 63 characters"));
    }
    if !(1..=500).contains(&edit.keep) {
        return Err(Error::invalid("bad_retention", "Keep 1 to 500 backups"));
    }
    let old = id.map(|id| target(app, id)).transpose()?;
    if let Some(old) = &old {
        // The copies already sent are where they are.
        if std::mem::discriminant(&old.place) != std::mem::discriminant(&edit.place) {
            return Err(Error::invalid("bad_place", "Add another place instead"));
        }
        edit.place.keep_secret(&old.place);
    } else if edit.place == Place::Folder && targets(app)?.iter().any(|other| other.place == Place::Folder) {
        return Err(Error::conflict("folder_used", "The folder is already in use"));
    }
    edit.place.check(app)?;
    if edit.enabled {
        edit.place.test(app).await?;
    }
    let sealed = app.vault.seal(&serde_json::to_string(&edit.place)?)?;
    let id = old.map_or_else(crypto::new_id, |old| old.id);
    app.db.with(|c| {
        c.execute(
            "INSERT INTO targets (id, name, place, enabled, keep) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, place = excluded.place, enabled = excluded.enabled,
             keep = excluded.keep, last_error = NULL",
            params![id, name, sealed, edit.enabled, edit.keep],
        )
    })?;
    app.copying.notify_one();
    Ok(id)
}

/// Forget a place. What it holds stays there.
pub fn forget(app: &App, id: &str) -> Result<String> {
    let name = target(app, id)?.name;
    app.db.with(|c| c.execute("DELETE FROM targets WHERE id = ?1", [id]))?;
    Ok(name)
}

/// What has to be sent and what has to go.
fn plan(app: &App, target: &Target, held: &[Copy]) -> Result<(Vec<Backup>, Vec<String>)> {
    let sent: HashSet<&str> = held.iter().map(|copy| copy.backup.id.as_str()).collect();
    let (mut send, mut drop) = (Vec::new(), Vec::new());
    for server in servers::list(app)? {
        let here = backup::list(app, &server.id)?;
        let there = held.iter().filter(|copy| copy.backup.server == server.id).map(|copy| &copy.backup);
        // Both together, so that what is dropped is never sent again.
        let mut all: Vec<&Backup> = there.chain(here.iter().filter(|b| !sent.contains(b.id.as_str()))).collect();
        all.sort_by_key(|backup| std::cmp::Reverse(backup.created_at));
        let mut automatic = 0;
        for backup in all {
            automatic += usize::from(backup.reason != "manual");
            let wanted = backup.reason == "manual" || automatic <= target.keep.into();
            match (wanted, sent.contains(backup.id.as_str())) {
                (true, false) if backup::path(app, backup).exists() => send.push(backup.clone()),
                (false, true) => drop.push(backup.id.clone()),
                _ => {}
            }
        }
    }
    Ok((send, drop))
}

fn note(app: &App, target: &Target, error: Option<&Error>) -> Result<()> {
    let text = error.map(|error| if error.code == "internal" { "place_failed" } else { error.code });
    if let Some(error) = error {
        tracing::warn!(place = target.name, "copies: {error}");
        if target.last_error.is_none() {
            notify::copy_failed(app, &target.name);
        }
    }
    app.db.with(|c| {
        c.execute("UPDATE targets SET last_at = ?2, last_error = ?3 WHERE id = ?1", params![target.id, now(), text])
    })?;
    Ok(())
}

fn remember(app: &App, target: &str, backup: &Backup, key: &str) -> Result<()> {
    app.db.with(|c| {
        c.execute(
            "INSERT OR REPLACE INTO copies
             (target_id, backup_id, server_id, created_at, reason, size, sha256, map, build, note, key)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11 WHERE EXISTS (SELECT 1 FROM targets WHERE id = ?1)",
            params![
                target,
                backup.id,
                backup.server,
                backup.created_at,
                backup.reason,
                backup.size as i64,
                backup.sha256,
                backup.map,
                backup.build,
                backup.note,
                key
            ],
        )
    })?;
    Ok(())
}

fn forget_copy(app: &App, target: &str, backup: &str) -> Result<()> {
    app.db.with(|c| c.execute("DELETE FROM copies WHERE target_id = ?1 AND backup_id = ?2", [target, backup]))?;
    Ok(())
}

/// Letters that every place takes, so that a person can also find the files.
fn slug(text: &str) -> String {
    text.chars().take(40).map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

fn stamp(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0).unwrap_or_default().format("%Y-%m-%d_%H-%M").to_string()
}

async fn fill(app: &App, target: &Target) -> Result<bool> {
    let held = copies(app, &target.id)?;
    let (send, drop) = plan(app, target, &held)?;
    let mut worked = false;
    for backup in send {
        let name = slug(&servers::get(app, &backup.server)?.config.name);
        let key = format!("arkel/{name}-{}/{}_{}.zip", backup.server, stamp(backup.created_at), backup.id);
        let file = backup::path(app, &backup);
        match target.place.put(app, &key, &file, &backup.sha256).await {
            // It was deleted here meanwhile.
            Err(_) if !file.exists() => continue,
            result => result?,
        }
        remember(app, &target.id, &backup, &key)?;
        worked = true;
    }
    let panels: Vec<&Copy> = held.iter().filter(|copy| copy.backup.server.is_empty()).collect();
    if let Some((id, at)) = panel_backup::newest(app)
        && !panels.iter().any(|copy| copy.backup.id == id)
        && let Some(file) = panel_backup::sealed(app, &id).await?
    {
        let raw = std::fs::read(file.path())?;
        let key = format!("arkel/panel/{}_{id}.arkel", stamp(at));
        let sha256 = crypto::sha256_hex(&raw);
        target.place.put(app, &key, file.path(), &sha256).await?;
        let backup = Backup {
            id,
            server: String::new(),
            created_at: at,
            reason: "scheduled".into(),
            size: raw.len() as u64,
            sha256,
            map: String::new(),
            build: None,
            note: String::new(),
        };
        remember(app, &target.id, &backup, &key)?;
        worked = true;
        for old in panels.iter().skip(PANELS - 1) {
            target.place.delete(app, &old.key).await?;
            forget_copy(app, &target.id, &old.backup.id)?;
        }
    }
    for id in drop {
        if let Some(copy) = held.iter().find(|copy| copy.backup.id == id) {
            target.place.delete(app, &copy.key).await?;
            forget_copy(app, &target.id, &id)?;
        }
    }
    Ok(worked)
}

pub async fn turn(app: &App) -> Result<()> {
    panel_backup::turn(app).await?;
    for target in targets(app)?.into_iter().filter(|target| target.enabled) {
        if target.last_error.is_some() && target.last_at.is_some_and(|at| now() - at < REST) {
            continue;
        }
        match fill(app, &target).await {
            Ok(false) if target.last_error.is_none() => {}
            Ok(_) => note(app, &target, None)?,
            Err(error) => note(app, &target, Some(&error))?,
        }
    }
    Ok(())
}

pub async fn run(app: App) {
    loop {
        if let Err(error) = turn(&app).await {
            tracing::error!("copies: {error}");
        }
        tokio::select! {
            _ = tokio::time::sleep(TURN) => {}
            _ = app.copying.notified() => {}
        }
    }
}

/// A backup and where it is.
#[derive(Serialize)]
pub struct Entry {
    #[serde(flatten)]
    pub backup: Backup,
    pub here: bool,
    /// Names of the other places that have it.
    pub places: Vec<String>,
}

/// Every backup of a server, here or elsewhere, newest first.
pub fn list(app: &App, server: &str) -> Result<Vec<Entry>> {
    let mut all: Vec<Entry> = backup::list(app, server)?
        .into_iter()
        .map(|backup| Entry { here: backup::path(app, &backup).exists(), backup, places: Vec::new() })
        .collect();
    for target in targets(app)? {
        for copy in copies(app, &target.id)?.into_iter().filter(|copy| copy.backup.server == server) {
            match all.iter_mut().find(|entry| entry.backup.id == copy.backup.id) {
                Some(entry) => entry.places.push(target.name.clone()),
                None => all.push(Entry { backup: copy.backup, here: false, places: vec![target.name.clone()] }),
            }
        }
    }
    // After recovering the panel on another machine, some are nowhere.
    all.retain(|entry| entry.here || !entry.places.is_empty());
    all.sort_by_key(|entry| std::cmp::Reverse(entry.backup.created_at));
    Ok(all)
}

fn holders(app: &App, server: &str, id: &str) -> Result<Vec<(Target, Copy)>> {
    let mut found = Vec::new();
    for target in targets(app)? {
        let held = copies(app, &target.id)?;
        if let Some(copy) = held.into_iter().find(|copy| copy.backup.id == id && copy.backup.server == server) {
            found.push((target, copy));
        }
    }
    if found.is_empty() { Err(Error::not_found("Backup")) } else { Ok(found) }
}

/// Bring a backup back to this machine.
pub fn fetch(app: &App, server: &str, id: &str) -> Result<ops::Operation> {
    let found = holders(app, server, id)?;
    let owned = app.clone();
    ops::start(app, "fetch", Some(server), |progress| async move {
        progress.step("download");
        let mut last = Error::not_found("Backup");
        for (target, copy) in found {
            match receive(&owned, &target, &copy).await {
                Ok(()) => return Ok(()),
                Err(error) => last = error,
            }
        }
        Err(last)
    })
}

async fn receive(app: &App, target: &Target, copy: &Copy) -> Result<()> {
    let path: PathBuf = backup::path(app, &copy.backup);
    let partial = path.with_extension("partial");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let result = async {
        target.place.get(app, &copy.key, &partial).await?;
        let (file, expected) = (partial.clone(), copy.backup.sha256.clone());
        tokio::task::spawn_blocking(move || backup::check_file(&file, &expected).map(|_| ())).await??;
        std::fs::rename(&partial, &path)?;
        backup::insert(app, &copy.backup)
    }
    .await;
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

/// Delete a backup that is only in other places.
pub async fn delete(app: &App, server: &str, id: &str) -> Result<()> {
    for (target, copy) in holders(app, server, id)? {
        target.place.delete(app, &copy.key).await?;
        forget_copy(app, &target.id, id)?;
    }
    Ok(())
}
