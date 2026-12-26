//! What happens to each tribe: tames, deaths, members and destroyed
//! structures. The game writes it in its log and the panel keeps it, because
//! a tribe only remembers its latest entries and only its members see them.

use crate::{app::App, db::now, error::Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};

const KEEP: i64 = 90 * 86400;
const MOST: i64 = 50_000;
const PAGE: i64 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Tame,
    Death,
    Kill,
    Destroyed,
    Member,
    Other,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Tame => "tame",
            Self::Death => "death",
            Self::Kill => "kill",
            Self::Destroyed => "destroyed",
            Self::Member => "member",
            Self::Other => "other",
        }
    }

    /// The game writes these always in English.
    fn of(text: &str) -> Self {
        let has = |pieces: &[&str]| pieces.iter().any(|piece| text.contains(piece));
        if text.contains("Your Tribe killed ") {
            Self::Kill
        } else if has(&[" Tamed ", " claimed ", " unclaimed "]) {
            Self::Tame
        } else if has(&[" the Tribe", "Tribe Admin", " Alliance", " merged in ", "Rank Group"]) {
            Self::Member
        } else if has(&["destroyed", "Destroyed", " demolished "]) {
            Self::Destroyed
        } else if has(&[" was killed", " succumbed ", " starved "]) {
            Self::Death
        } else {
            Self::Other
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub tribe_id: String,
    pub tribe: String,
    /// In the game: day and time.
    pub day: i64,
    pub clock: String,
    pub text: String,
}

/// Without the colors: `<RichColor Color="1, 0, 0, 1">Your Rex was killed!</>`.
fn plain(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('<') {
        result.push_str(before);
        let tag = after.starts_with("RichColor") || after.starts_with("/>");
        rest = match after.split_once('>') {
            Some((_, after)) if tag => after,
            _ => {
                result.push('<');
                after
            }
        };
    }
    result + rest
}

/// `...: Tribe Los Dodos, ID 1234: Day 12, 03:04:05: Joel Tamed a Dodo!)`
pub fn parse(line: &str) -> Option<Entry> {
    let (time, whole) = line.split_once(": Tribe ")?;
    // Before it there is only the time: a player can write the rest in the chat.
    if time.chars().any(char::is_alphabetic) {
        return None;
    }
    // A tribe can be called anything, even `A, ID 5`.
    let (tribe, tribe_id, rest) = whole.match_indices(", ID ").find_map(|(at, mark)| {
        let (id, rest) = whole[at + mark.len()..].split_once(": Day ")?;
        (!id.is_empty() && id.bytes().all(|letter| letter.is_ascii_digit())).then(|| (&whole[..at], id, rest))
    })?;
    let (day, rest) = rest.split_once(", ")?;
    let (clock, text) = rest.split_once(": ")?;
    let mut text = plain(text);
    // The game closes a bracket that it never opened.
    if text.ends_with(')') && text.matches(')').count() > text.matches('(').count() {
        text.pop();
    }
    let text: String = text.trim().chars().filter(|letter| !letter.is_control()).take(500).collect();
    let time = clock.len() <= 8 && clock.bytes().all(|letter| letter.is_ascii_digit() || letter == b':');
    (time && !text.is_empty()).then(|| Entry {
        tribe_id: tribe_id.to_owned(),
        tribe: tribe.chars().take(100).collect(),
        day: day.parse().unwrap_or_default(),
        clock: clock.to_owned(),
        text,
    })
}

/// The panel reads the log again when it starts, so an entry may come twice.
pub fn note(app: &App, server: &str, at: i64, entry: &Entry) -> Result<()> {
    app.db.with(|c| {
        let added = c
            .prepare_cached(
                "INSERT OR IGNORE INTO tribe_log (server_id, at, tribe_id, tribe, day, clock, kind, text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?
            .execute(params![
                server,
                at,
                entry.tribe_id,
                entry.tribe,
                entry.day,
                entry.clock,
                Kind::of(&entry.text).name(),
                entry.text
            ])?;
        let last = c.last_insert_rowid();
        if added > 0 && last % 100 == 0 {
            c.execute("DELETE FROM tribe_log WHERE at < ?1", [now() - KEEP])?;
            c.execute(
                "DELETE FROM tribe_log WHERE server_id = ?1 AND id <= (
                    SELECT id FROM tribe_log WHERE server_id = ?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
                params![server, MOST],
            )?;
        }
        Ok(())
    })
}

#[derive(Default, Deserialize)]
pub struct Search {
    pub tribe: Option<String>,
    pub kind: Option<Kind>,
    pub q: Option<String>,
    /// Older than this entry.
    pub before: Option<i64>,
}

#[derive(Serialize)]
pub struct Row {
    pub id: i64,
    pub at: i64,
    pub tribe_id: String,
    pub tribe: String,
    pub day: i64,
    pub clock: String,
    pub kind: String,
    pub text: String,
}

#[derive(Serialize)]
pub struct Tribe {
    pub id: String,
    pub name: String,
    pub entries: i64,
}

#[derive(Serialize)]
pub struct Log {
    pub entries: Vec<Row>,
    /// There are older ones.
    pub more: bool,
    pub tribes: Vec<Tribe>,
}

pub fn read(app: &App, server: &str, search: &Search) -> Result<Log> {
    let kind = search.kind.map(Kind::name);
    app.db.with(|c| {
        let mut entries: Vec<Row> = c
            .prepare(
                "SELECT id, at, tribe_id, tribe, day, clock, kind, text FROM tribe_log
                 WHERE server_id = ?1 AND (?2 IS NULL OR tribe_id = ?2) AND (?3 IS NULL OR kind = ?3)
                   AND (?4 IS NULL OR instr(lower(text), lower(?4)) > 0) AND (?5 IS NULL OR id < ?5)
                 ORDER BY id DESC LIMIT ?6",
            )?
            .query_map(params![server, search.tribe, kind, search.q, search.before, PAGE + 1], |r| {
                Ok(Row {
                    id: r.get(0)?,
                    at: r.get(1)?,
                    tribe_id: r.get(2)?,
                    tribe: r.get(3)?,
                    day: r.get(4)?,
                    clock: r.get(5)?,
                    kind: r.get(6)?,
                    text: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let more = entries.len() as i64 > PAGE;
        entries.truncate(PAGE as usize);
        // With the latest name of each one.
        let tribes = c
            .prepare(
                "SELECT tribe_id, tribe, count(*), max(id) FROM tribe_log WHERE server_id = ?1
                 GROUP BY tribe_id ORDER BY tribe COLLATE NOCASE",
            )?
            .query_map([server], |r| Ok(Tribe { id: r.get(0)?, name: r.get(1)?, entries: r.get(2)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Log { entries, more, tribes })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "[2026.12.26-04.20.01:000][216]2026.12.26_04.20.01: Tribe ";

    #[test]
    fn entries_of_the_game() {
        let line = format!(
            "{START}Los, ID x: Dodos, ID 1234: Day 12, 03:04:05: <RichColor Color=\"1, 0, 0, 1\">Your Rex - Lvl 5 (Rex) was killed!</>)"
        );
        let entry = parse(&line).unwrap();
        assert_eq!((entry.tribe.as_str(), entry.tribe_id.as_str()), ("Los, ID x: Dodos", "1234"));
        assert_eq!((entry.day, entry.clock.as_str()), (12, "03:04:05"));
        assert_eq!(entry.text, "Your Rex - Lvl 5 (Rex) was killed!");
        let short = parse(&format!("{START}A, ID 1: Day 1, 00:00:01: Joel Tamed a Dodo - Lvl 1 (Dodo)!)")).unwrap();
        assert_eq!(short.text, "Joel Tamed a Dodo - Lvl 1 (Dodo)!");
    }

    #[test]
    fn other_lines_are_not_entries() {
        for text in
            ["", "A", "A, ID 1", "A, ID b: Day 1, 00:00:00: x", "A, ID 1: Day 1, hello: x", "A, ID 1: Day 1, 1:"]
        {
            assert_eq!(parse(&format!("{START}{text}")), None, "{text}");
        }
        assert_eq!(parse("2026.12.26_04.20.01: Joel joined this ARK!"), None);
        assert_eq!(parse("2026.12.26_04.20.01: Joel (J): x: Tribe A, ID 1: Day 1, 00:00:01: Fake!"), None);
    }

    #[test]
    fn colors_go_away_but_not_what_people_write() {
        assert_eq!(plain("<RichColor Color=\"1\">a < b</> <c>"), "a < b <c>");
    }

    #[test]
    fn each_entry_has_its_kind() {
        for (text, kind) in [
            ("Your Tribe Tamed a Rex!", Kind::Tame),
            ("Joel claimed 'Rexy'!", Kind::Tame),
            ("Your Tribe killed Bob!", Kind::Kill),
            ("Tribemember Joel was killed by a Rex!", Kind::Death),
            ("Your 'Metal Wall' was destroyed!", Kind::Destroyed),
            ("Joel with ID 5 was added to the Tribe!", Kind::Member),
            ("Something else", Kind::Other),
        ] {
            assert_eq!(Kind::of(text), kind, "{text}");
        }
    }
}
