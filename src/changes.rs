//! What the next start of a map brings that the last one did not have: other
//! mods, newer ones or another version of the game. Any of them can change the
//! world for good, so it is copied first.

use crate::{
    app::App,
    backup::{self, Reason},
    db::now,
    error::Result,
    game, mods,
    ops::Progress,
    servers::{self, Server},
    update,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const DAY: i64 = 86400;
const LONGEST: usize = 200;

/// What a map starts with.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Loaded {
    build: Option<String>,
    /// Each mod with its newest file, when CurseForge tells.
    mods: BTreeMap<u64, Option<u64>>,
}

fn before(app: &App, id: &str) -> Result<Option<Loaded>> {
    let json: Option<String> =
        app.db.with(|c| c.query_row("SELECT loaded FROM servers WHERE id = ?1", [id], |row| row.get(0)))?;
    Ok(json.and_then(|json| serde_json::from_str(&json).ok()))
}

/// Everything the game is going to load, and which mods have a newer version.
fn next(app: &App, server: &Server) -> Result<(Loaded, Vec<u64>)> {
    let entries = mods::entries(app, server, &servers::mods_to_load(app, server)?)?;
    let newer = entries.iter().filter(|entry| entry.outdated).map(|entry| entry.info.id).collect();
    let mods = entries.into_iter().map(|entry| (entry.info.id, entry.info.latest)).collect();
    Ok((Loaded { build: game::build(app), mods }, newer))
}

struct Changes {
    game: bool,
    new: Vec<u64>,
    gone: Vec<u64>,
    newer: Vec<u64>,
}

fn compare(before: &Loaded, next: &Loaded, newer: &[u64]) -> Changes {
    let missing = |here: &Loaded, there: &Loaded| -> Vec<u64> {
        here.mods.keys().filter(|id| !there.mods.contains_key(id)).copied().collect()
    };
    Changes {
        game: before.build.is_some() && before.build != next.build,
        new: missing(next, before),
        gone: missing(before, next),
        // Once per version, even if the game does not take it.
        newer: newer
            .iter()
            .filter(|id| before.mods.get(id).is_some_and(|file| *file != next.mods[id]))
            .copied()
            .collect(),
    }
}

/// Why the world has to be copied, and the note of that copy.
fn reason(app: &App, server: &Server, next: &Loaded, newer: &[u64]) -> Result<Option<(Reason, String)>> {
    let Some(before) = before(app, &server.id)? else {
        // Never started from this version of the panel: nobody knows.
        return Ok((!next.mods.is_empty()).then(|| (Reason::BeforeMods, String::new())));
    };
    let changes = compare(&before, next, newer);
    let english = server.config.language == "en";
    let words = if english { ["New", "Removed", "Updated"] } else { ["Nuevos", "Quitados", "Actualizados"] };
    let note: Vec<String> = words
        .into_iter()
        .zip([&changes.new, &changes.gone, &changes.newer])
        .filter(|(_, ids)| !ids.is_empty())
        .map(|(word, ids)| format!("{word}: {}", mods::names(app, ids).join(", ")))
        .collect();
    if !note.is_empty() {
        return Ok(Some((Reason::BeforeMods, note.join(". ").chars().take(LONGEST).collect())));
    }
    if changes.game {
        return Ok(Some((Reason::BeforeUpdate, String::new())));
    }
    // Without a key nobody says whether a mod has a new version, and the game
    // installs it on its own: at least one copy a day.
    let last = backup::list(app, &server.id)?.first().map_or(0, |backup| backup.created_at);
    let blind = !next.mods.is_empty() && !mods::configured(app)? && now() - last >= DAY;
    Ok(blind.then(|| (Reason::BeforeUpdate, String::new())))
}

/// Copy the world if the next start can change it for good.
pub async fn copy_first(app: &App, id: &str, progress: &Progress) -> Result<()> {
    if !update::settings(app)?.backup {
        return Ok(());
    }
    let server = servers::get(app, id)?;
    let (next, newer) = next(app, &server)?;
    // Just before closing it.
    if app.live.with(id, |live| live.copied.as_ref() == Some(&next)) {
        return Ok(());
    }
    let Some((reason, note)) = reason(app, &server, &next, &newer)? else { return Ok(()) };
    let running = app.engine.inspect_server(id).await?.is_some_and(|state| state.running);
    if running || backup::is_stale(app, id, true)? {
        backup::make(app, id, reason, &note, progress).await?;
    }
    app.live.with(id, |live| live.copied = Some(next));
    Ok(())
}

/// Remember what a map has just been started with.
pub fn started(app: &App, server: &Server) -> Result<()> {
    let json = serde_json::to_string(&next(app, server)?.0)?;
    app.db.with(|c| c.execute("UPDATE servers SET loaded = ?2 WHERE id = ?1", params![server.id, json]))?;
    app.live.with(&server.id, |live| live.copied = None);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changes_between_two_starts() {
        let loaded = |build: &str, mods: &[(u64, Option<u64>)]| Loaded {
            build: Some(build.into()),
            mods: mods.iter().copied().collect(),
        };
        let old = loaded("1", &[(5, Some(10)), (6, None), (7, Some(1))]);
        let new = loaded("1", &[(5, Some(11)), (6, None), (8, Some(3))]);
        let changes = compare(&old, &new, &[5, 8]);
        assert_eq!((changes.game, changes.new, changes.gone, changes.newer), (false, vec![8], vec![7], vec![5]));
        // The game did not take the version there was already last time.
        assert!(compare(&new, &new, &[5]).newer.is_empty());
        assert!(compare(&old, &loaded("2", &[]), &[]).game);
        assert!(!compare(&Loaded::default(), &old, &[]).game, "it was not known");
    }
}
