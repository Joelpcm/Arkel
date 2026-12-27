//! What is said in the chat of the game.
//!
//! The game writes it in its log, together with everything else. In case some
//! version stops doing it, while there are players the panel also asks with
//! `GetChat` until it sees a player's message in the log.

use crate::{
    app::App,
    db::now,
    error::Result,
    live::Event,
    notify, rcon, replies,
    servers::{self, Server},
    tribes,
};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::time::Duration;

const PAGE: i64 = 100;
const KEEP: i64 = 30 * 24 * 3600;
const MOST: i64 = 20_000;
/// The same message by the two ways arrives within this time.
const TWICE: i64 = 30;
const IN_LOG: &str = "chat.in_log";
const ASK_EVERY: i64 = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Message {
    pub id: i64,
    pub at: i64,
    /// Name of the account, or nothing when the server speaks.
    pub player: Option<String>,
    /// Name of the character.
    pub character: Option<String>,
    /// Who wrote it from the panel.
    pub user: Option<String>,
    pub text: String,
}

/// Player, character and text.
type Said<'a> = (Option<(&'a str, &'a str)>, &'a str);

/// `Joel (Rexy): hola` or `SERVER: hola`.
fn parse(text: &str) -> Option<Said<'_>> {
    if let Some(text) = text.strip_prefix("SERVER: ") {
        return Some((None, text));
    }
    let (who, said) = text.split_once("): ")?;
    let (player, character) = who.rsplit_once(" (")?;
    let other =
        player.starts_with("AdminCmd: ") || said.ends_with("joined this ARK!") || said.ends_with("left this ARK!");
    (!other && !player.is_empty()).then_some((Some((player, character)), said))
}

/// A line of the log: `[2026.12.26-04.20.01:000][216]2026.12.26_04.20.01: ...`.
/// Only what the game notes for the owner has the second date.
fn in_log(line: &str) -> Option<Said<'_>> {
    let rest = line.strip_prefix('[')?.split_once(']')?.1.strip_prefix('[')?.split_once(']')?.1;
    let (date, text) = rest.split_once(": ")?;
    let is_date = date.len() == 19 && date.bytes().all(|b| b.is_ascii_digit() || b == b'.' || b == b'_');
    if !is_date || tribes::parse(line).is_some() { None } else { parse(text) }
}

fn clean(text: &str, most: usize) -> String {
    text.trim().chars().filter(|letter| !letter.is_control()).take(most).collect()
}

fn read(row: &Row) -> rusqlite::Result<Message> {
    Ok(Message {
        id: row.get(0)?,
        at: row.get(1)?,
        player: row.get(2)?,
        character: row.get(3)?,
        user: row.get(4)?,
        text: row.get(5)?,
    })
}

const COLUMNS: &str = "id, at, player, character, user, text";

/// Write it down, unless it was already.
fn note(app: &App, server: &str, at: i64, (who, text): Said, asked: bool) -> Result<()> {
    let text = clean(text, 500);
    if text.is_empty() {
        return Ok(());
    }
    let (player, character) = who.map(|(player, character)| (clean(player, 100), clean(character, 100))).unzip();
    let user = if player.is_some() {
        None
    } else {
        app.live.with(server, |live| {
            live.said.retain(|(since, ..)| now() - since < 60);
            let index = live.said.iter().position(|(_, _, said)| *said == text)?;
            Some(live.said.remove(index).1)
        })
    };
    let new = app.db.with(|c| {
        // The panel reads the log again when it starts. A person can say the
        // same twice, but not in the same second.
        let (from, to) = if asked { (at - TWICE, at + TWICE) } else { (at, at) };
        let known = c
            .query_row(
                "SELECT 1 FROM chat WHERE server_id = ?1 AND text = ?2 AND player IS ?3
                 AND (at BETWEEN ?4 AND ?5 OR asked AND at BETWEEN ?6 AND ?7)",
                params![server, text, player, from, to, at - TWICE, at + TWICE],
                |_| Ok(()),
            )
            .optional()?;
        if known.is_some() {
            return Ok(None);
        }
        let new = c.query_row(
            &format!(
                "INSERT INTO chat (server_id, at, player, character, user, text, asked)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) RETURNING {COLUMNS}"
            ),
            params![server, at, player, character, user, text, asked],
            read,
        )?;
        if new.id % 100 == 0 {
            c.execute("DELETE FROM chat WHERE at < ?1", [now() - KEEP])?;
            c.execute(
                "DELETE FROM chat WHERE server_id = ?1 AND id <= (
                    SELECT id FROM chat WHERE server_id = ?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
                params![server, MOST],
            )?;
        }
        Ok(Some(new))
    })?;
    if let Some(message) = new {
        if let Some(player) = &message.player
            && now() - at < 120
        {
            notify::said(app, server, player, &message.text);
            replies::heard(app, server, player, &message.text);
        }
        app.live.send(Event::Chat { server: server.to_owned(), message });
    }
    Ok(())
}

pub fn read_line(app: &App, server: &str, at: i64, line: &str) -> Result<()> {
    let Some(said) = in_log(line) else { return Ok(()) };
    note(app, server, at, said, false)?;
    if said.0.is_some() && app.db.setting(IN_LOG)?.is_none() {
        app.db.set_setting(IN_LOG, Some("1"))?;
    }
    Ok(())
}

/// Ask the game, while it is not known whether the log has it.
pub async fn ask(app: &App, server: &Server) -> Result<()> {
    let due = app.live.with(&server.id, |live| {
        let due = !live.players.is_empty() && now() - live.chat_at >= ASK_EVERY;
        if due {
            live.chat_at = now();
        }
        due
    });
    if !due || app.db.setting(IN_LOG)?.is_some() {
        return Ok(());
    }
    let answer = servers::rcon_command(app, server, "GetChat", Duration::from_secs(5)).await?;
    for said in answer.lines().filter_map(|line| parse(line.trim())) {
        note(app, &server.id, now(), said, true)?;
    }
    Ok(())
}

/// Speak as the server.
pub async fn say(app: &App, server: &str, user: &str, text: &str) -> Result<()> {
    let command = format!("ServerChat {}", text.trim());
    // As the game will repeat it: by RCON it only gets plain letters.
    let expected = clean(&rcon::plain(text.trim()), 500);
    app.live.with(server, |live| live.said.push((now(), user.to_owned(), expected)));
    servers::command(app, server, &command).await?;
    Ok(())
}

#[derive(Default, Deserialize)]
pub struct Search {
    pub q: Option<String>,
    /// Older than this message.
    pub before: Option<i64>,
    /// Without what the server says.
    #[serde(default)]
    pub players: bool,
}

#[derive(Serialize)]
pub struct Page {
    /// Newest first.
    pub messages: Vec<Message>,
    pub more: bool,
}

pub fn list(app: &App, server: &str, search: &Search) -> Result<Page> {
    let mut messages: Vec<Message> = app.db.with(|c| {
        c.prepare(&format!(
            "SELECT {COLUMNS} FROM chat WHERE server_id = ?1 AND (?2 IS NULL OR id < ?2) AND (NOT ?3 OR player IS NOT NULL)
               AND (?4 IS NULL OR instr(lower(text || ' ' || ifnull(player, '') || ' ' || ifnull(character, '')), lower(?4)) > 0)
             ORDER BY id DESC LIMIT ?5"
        ))?
        .query_map(params![server, search.before, search.players, search.q, PAGE + 1], read)?
        .collect()
    })?;
    let more = messages.len() as i64 > PAGE;
    messages.truncate(PAGE as usize);
    Ok(Page { messages, more })
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "[2026.12.26-04.20.01:000][216]2026.12.26_04.20.01: ";

    #[test]
    fn what_people_say() {
        for (text, wanted) in [
            ("SERVER: Hola (a): b", Some((None, "Hola (a): b"))),
            ("Joel (Rexy): hola: (x): y", Some((Some(("Joel", "Rexy")), "hola: (x): y"))),
            ("Jo (el) (Rexy): :)", Some((Some(("Jo (el)", "Rexy")), ":)"))),
            ("Joel [UniqueNetId:0002 Platform:None] joined this ARK!", None),
            ("A (b): c [UniqueNetId:0002 Platform:None] joined this ARK!", None),
            ("Tribe A (b): c, ID 5: Day 1, 00:00:01: Joel (Rexy): x!)", None),
            ("Saving world...", None),
            ("AdminCmd: ServerChat (a): x", None),
        ] {
            assert_eq!(in_log(&format!("{START}{text}")), wanted, "{text}");
        }
        for other in ["[2026.12.26-04.20.01:000][216]LogNet (a): b", "Joel (Rexy): hola", "", "[a][b]2026: x (a): b"] {
            assert_eq!(in_log(other), None);
        }
    }
}
