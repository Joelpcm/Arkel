//! What the settings of each server were after every change, to see who
//! changed what and to go back.

use crate::{
    app::App,
    auth::User,
    backup,
    catalog::{Files, IniFile},
    db::now,
    error::{Error, Result},
    ini::Ini,
    rules, servers,
};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::collections::BTreeMap;

const KEEP: i64 = 100;
/// Changes shown of each version, and letters of each value.
const MOST: usize = 100;
const LONGEST: usize = 200;

/// Without passwords, nor what comes from the options of the server.
fn bare(files: &Files) -> Files {
    let mut files = files.clone();
    servers::remove_secrets(&mut files.user);
    servers::remove_enforced(&mut files.user);
    files
}

type Values = BTreeMap<(IniFile, String, String), (String, Vec<String>)>;

/// Values by file, section and key, in lower case, with the key as written.
fn values(files: &Files) -> Values {
    let mut all = Values::new();
    for file in IniFile::ALL {
        for (section, key, value) in files.get(file).entries() {
            let place = (file, section.to_lowercase(), key.to_lowercase());
            all.entry(place).or_insert_with(|| (key.to_owned(), Vec::new())).1.push(value.to_owned());
        }
    }
    all
}

/// Remember the settings after a change. The first time, how they were too.
pub fn note(app: &App, server: &str, before: &Files, after: &Files) -> Result<()> {
    let (before, after) = (bare(before), bare(after));
    if values(&before) == values(&after) {
        return Ok(());
    }
    app.db.with(|c| {
        let add = |files: &Files| {
            c.execute(
                "INSERT INTO config_versions (server_id, at, user, game) VALUES (?1, ?2, ?3, ?4)",
                params![server, now(), files.user.render(), files.game.render()],
            )
        };
        let known: bool =
            c.query_row("SELECT EXISTS (SELECT 1 FROM config_versions WHERE server_id = ?1)", [server], |r| r.get(0))?;
        if !known {
            add(&before)?;
        }
        add(&after)?;
        c.execute(
            "DELETE FROM config_versions WHERE server_id = ?1 AND id <= (
                SELECT id FROM config_versions WHERE server_id = ?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
            params![server, KEEP],
        )?;
        Ok(())
    })
}

/// Say who made the latest change.
pub fn sign(app: &App, server: &str, user: &User) -> Result<()> {
    app.db.with(|c| {
        c.execute(
            "UPDATE config_versions SET author = ?2 WHERE author IS NULL
             AND id = (SELECT max(id) FROM config_versions WHERE server_id = ?1)
             AND id > (SELECT min(id) FROM config_versions WHERE server_id = ?1)",
            [server, &user.username],
        )
    })?;
    Ok(())
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    pub key: String,
    /// For lists, the things that are different, such as `Rex_Character_BP_C`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub names: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// What a line of a list is about: its first name.
fn subject(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once('=').unwrap_or(("", line));
    let name = rest.trim_start_matches(['"', '(']).split(['"', ',', ')']).next()?;
    (name.contains(char::is_alphabetic) && name.len() <= LONGEST).then_some(name)
}

fn difference(before: &Values, after: &Values) -> Vec<Change> {
    let nothing = Vec::new();
    let mut changes = Vec::new();
    for place in before.keys().chain(after.keys().filter(|place| !before.contains_key(place))) {
        let (old, new) = (before.get(place), after.get(place));
        if old.map(|(_, lines)| lines) == new.map(|(_, lines)| lines) {
            continue;
        }
        let Some((key, _)) = new.or(old) else { continue };
        let lines = |side: Option<&(String, Vec<String>)>| side.map_or(nothing.clone(), |(_, lines)| lines.clone());
        let (old, new) = (lines(old), lines(new));
        if let Some(key) = rules::known(key) {
            let mut names: Vec<String> = Vec::new();
            let changed = old.iter().filter(|line| !new.contains(line)).chain(new.iter().filter(|l| !old.contains(l)));
            for name in changed.filter_map(|line| subject(line)) {
                if !names.iter().any(|known| known == name) && names.len() < MOST {
                    names.push(name.to_owned());
                }
            }
            changes.push(Change { key: key.to_owned(), names: Some(names), before: None, after: None });
        } else {
            let text = |lines: &[String]| {
                (!lines.is_empty()).then(|| lines.join(", ").chars().take(LONGEST).collect::<String>())
            };
            changes.push(Change { key: key.clone(), names: None, before: text(&old), after: text(&new) });
        }
    }
    changes.truncate(MOST);
    changes
}

#[derive(Serialize)]
pub struct Version {
    pub id: i64,
    pub at: i64,
    /// Nobody when the panel did it by itself.
    pub author: Option<String>,
    pub changes: Vec<Change>,
    /// The version before this change, to go back to it.
    pub previous: i64,
}

fn parse(user: &str, game: &str) -> Files {
    Files { user: Ini::parse(user), game: Ini::parse(game) }
}

/// The latest change first.
pub fn list(app: &App, server: &str) -> Result<Vec<Version>> {
    type Row = (i64, i64, Option<String>, String, String);
    let rows: Vec<Row> = app.db.with(|c| {
        c.prepare("SELECT id, at, author, user, game FROM config_versions WHERE server_id = ?1 ORDER BY id")?
            .query_map([server], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect()
    })?;
    let mut versions = Vec::new();
    let mut last: Option<(i64, Values)> = None;
    for (id, at, author, user, game) in rows {
        let now = values(&parse(&user, &game));
        if let Some((previous, before)) = last {
            versions.push(Version { id, at, author, changes: difference(&before, &now), previous });
        }
        last = Some((id, now));
    }
    versions.reverse();
    Ok(versions)
}

/// Leave the settings as they were, except passwords, name and ports.
pub fn restore(app: &App, id: &str, version: i64) -> Result<()> {
    let server = servers::get(app, id)?;
    let (user, game): (String, String) = app
        .db
        .with(|c| {
            c.query_row(
                "SELECT user, game FROM config_versions WHERE server_id = ?1 AND id = ?2",
                params![id, version],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
        })?
        .ok_or_else(|| Error::not_found("Version"))?;
    let Files { user, game } = parse(&user, &game);
    backup::apply_settings(app, &server, Some(user), Some(game))?;
    servers::announce(app, &server);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differences_name_what_changed() {
        let old = parse(
            "[ServerSettings]\nXPMultiplier=1\nItem=a\nItem=b\nServerAdminPassword=one\n",
            "[/script/shootergame.shootergamemode]\nNPCReplacements=(FromClassName=\"A_C\",ToClassName=\"\")\nLevelExperienceRampOverrides=(ExperiencePointsForLevel[0]=1)\n",
        );
        let new = parse(
            "[ServerSettings]\nxpmultiplier=2\nItem=a\nServerAdminPassword=two\n; note\n",
            "[/Script/ShooterGame.ShooterGameMode]\nNPCReplacements=(FromClassName=\"A_C\",ToClassName=\"\")\nNPCReplacements=(FromClassName=\"B_C\",ToClassName=\"A_C\")\nLevelExperienceRampOverrides=(ExperiencePointsForLevel[0]=2)\nPreventDinoTameClassNames=\"C_C\"\nDinoSpawnWeightMultipliers=(DinoNameTag=Rex,SpawnWeightMultiplier=2)\n",
        );
        let changes = difference(&values(&bare(&old)), &values(&bare(&new)));
        let list = |key: &str, names: &[&str]| Change {
            key: key.to_owned(),
            names: Some(names.iter().map(|name| (*name).to_owned()).collect()),
            before: None,
            after: None,
        };
        let value = |key: &str, before: &str, after: &str| Change {
            key: key.to_owned(),
            names: None,
            before: Some(before.to_owned()),
            after: Some(after.to_owned()),
        };
        assert_eq!(
            changes,
            [
                value("Item", "a, b", "a"),
                value("xpmultiplier", "1", "2"),
                list("LevelExperienceRampOverrides", &[]),
                list("NPCReplacements", &["B_C"]),
                list("DinoSpawnWeightMultipliers", &["Rex"]),
                list("PreventDinoTameClassNames", &["C_C"]),
            ]
        );
    }
}
