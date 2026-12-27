//! What the panel writes in the chat of the game when a player comes in.

use crate::{
    app::App,
    catalog,
    db::now,
    error::{Error, Result},
    events,
    live::Phase,
    servers::{self, Server},
    status,
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::time::Duration;

const LINES: usize = 8;
const LENGTH: usize = 200;
const DAY: i64 = 86_400;
/// Whoever loses the connection and comes back is not greeted again.
const AGAIN: i64 = 600;
/// So that they arrive in order and can be read.
const PAUSE: Duration = Duration::from_millis(700);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub enabled: bool,
    /// For those who already know the server.
    pub known: Vec<String>,
    /// For those who come for the first time; when empty they get the other.
    pub new: Vec<String>,
    /// At most once a day for each player.
    pub daily: bool,
    /// Seconds since the game says that they came in, while it loads.
    pub delay: u32,
    /// When it was turned on: whoever came before is not new.
    #[serde(default)]
    pub since: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { enabled: false, known: Vec::new(), new: Vec::new(), daily: true, delay: 20, since: 0 }
    }
}

impl Settings {
    fn check(mut self) -> Result<Self> {
        for lines in [&mut self.known, &mut self.new] {
            lines.iter_mut().for_each(|line| *line = line.trim().to_owned());
            lines.retain(|line| !line.is_empty());
            let long = lines.iter().any(|line| line.chars().count() > LENGTH || line.contains(char::is_control));
            if lines.len() > LINES || long {
                return Err(Error::invalid("bad_welcome", "Up to 8 lines of 200 characters each"));
            }
        }
        if self.delay > 300 {
            return Err(Error::invalid("bad_welcome", "Wait 300 seconds at most"));
        }
        if self.enabled && self.known.is_empty() && self.new.is_empty() {
            return Err(Error::invalid("empty_welcome", "Write something to say"));
        }
        Ok(self)
    }
}

pub fn read(app: &App, server: &str) -> Result<Settings> {
    let saved: Option<String> = app.db.with(|c| {
        c.query_row("SELECT settings FROM welcome WHERE server_id = ?1", [server], |row| row.get(0)).optional()
    })?;
    Ok(saved.map(|text| serde_json::from_str(&text)).transpose()?.unwrap_or_default())
}

pub fn save(app: &App, server: &str, settings: Settings) -> Result<Settings> {
    let before = read(app, server)?;
    let since = if before.enabled { before.since } else { now() };
    let settings = Settings { since, ..settings.check()? };
    let text = serde_json::to_string(&settings)?;
    app.db
        .with(|c| c.execute("INSERT OR REPLACE INTO welcome (server_id, settings) VALUES (?1, ?2)", [server, &text]))?;
    Ok(settings)
}

pub fn copy(app: &App, from: &str, to: &str) -> Result<()> {
    save(app, to, read(app, from)?)?;
    Ok(())
}

/// Hours and minutes, for the chat.
pub(crate) fn wait(seconds: i64) -> String {
    let minutes = (seconds + 59) / 60;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, _) if hours >= 24 => format!("{} d {} h", hours / 24, hours % 24),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// Put in what is only known now. A line that needs something that there is
/// not is left out.
pub(crate) fn fill(app: &App, server: &Server, lines: &[String], player: &str) -> Result<Vec<String>> {
    let online = app.live.with(&server.id, |live| live.players.len());
    let restart = status::next_restart(app, &server.id)?.map(|at| wait(at - now()));
    let map = catalog::title(&server.config.map).to_owned();
    let player: String = player.chars().filter(|letter| !letter.is_control()).take(60).collect();
    let values = [
        (["{jugador}", "{player}"], Some(player)),
        (["{servidor}", "{server}"], Some(server.config.name.clone())),
        (["{mapa}", "{map}"], Some(map)),
        (["{conectados}", "{online}"], Some(online.to_string())),
        (["{reinicio}", "{restart}"], restart),
        (
            ["{ritmos}", "{rates}"],
            if RATES.iter().any(|blank| lines.iter().any(|line| line.contains(blank))) {
                Some(rates(app, server)?)
            } else {
                None
            },
        ),
    ];
    Ok(lines.iter().filter_map(|line| replace(line, &values)).collect())
}

const RATES: [&str; 2] = ["{ritmos}", "{rates}"];

/// "XP x2, recolección x3, doma x5, cría x10": what players ask about first,
/// as the map has it now, events included.
fn rates(app: &App, server: &Server) -> Result<String> {
    let mut files = servers::read_files(app, &server.id)?;
    events::apply(app, &server.id, &mut files)?;
    let values = files.settings();
    let english = server.config.language == "en";
    let names = [
        ("XPMultiplier", "XP", "XP"),
        ("HarvestAmountMultiplier", "recolección", "harvest"),
        ("TamingSpeedMultiplier", "doma", "taming"),
        ("BabyMatureSpeedMultiplier", "cría", "breeding"),
    ];
    let parts: Vec<_> = names
        .iter()
        .map(|(key, es, en)| {
            let value = values.get(*key).and_then(|value| value.parse::<f64>().ok()).unwrap_or(1.0);
            let text = format!("{value:.2}");
            format!("{} x{}", if english { en } else { es }, text.trim_end_matches('0').trim_end_matches('.'))
        })
        .collect();
    Ok(parts.join(", "))
}

/// In one go: what a player is called is never read as something to fill in.
fn replace(line: &str, values: &[([&str; 2], Option<String>)]) -> Option<String> {
    let (mut text, mut rest) = (String::new(), line);
    while let Some(start) = rest.find('{') {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        let found = values.iter().find_map(|(names, value)| {
            let name = names.iter().find(|name| rest.starts_with(**name))?;
            Some((name.len(), value))
        });
        match found {
            Some((length, value)) => {
                text.push_str(value.as_deref()?);
                rest = &rest[length..];
            }
            None => {
                text.push('{');
                rest = &rest[1..];
            }
        }
    }
    Some(text + rest)
}

async fn say(app: &App, server: &Server, lines: &[String], player: &str) -> Result<()> {
    // One welcome at a time: those of two players do not get mixed up.
    let _turn = app.greeting.lock().await;
    for (place, line) in fill(app, server, lines, player)?.iter().enumerate() {
        if place > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        servers::command(app, &server.id, &format!("ServerChat {line}")).await?;
    }
    Ok(())
}

/// See how it looks in the game, without saving it.
pub async fn test(app: &App, server: &Server, settings: Settings, who: &str) -> Result<()> {
    let settings = Settings { enabled: true, ..settings }.check()?;
    let lines = if settings.new.is_empty() { &settings.known } else { &settings.new };
    say(app, server, lines, who).await
}

/// Somebody has just come in.
pub async fn greet(app: &App, id: &str, player: &str, name: &str) -> Result<()> {
    let settings = read(app, id)?;
    if !settings.enabled {
        return Ok(());
    }
    tokio::time::sleep(Duration::from_secs(settings.delay.into())).await;
    // The list of players takes some time to have them.
    let mut here = false;
    for _ in 0..20 {
        here = app.live.with(id, |live| live.players.iter().any(|other| other.id == player));
        if here || app.live.with(id, |live| live.phase != Phase::Running) {
            break;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    if !here {
        return Ok(());
    }
    let (first_at, greeted_at): (i64, Option<i64>) = app.db.with(|c| {
        c.query_row(
            "SELECT first_at, greeted_at FROM players WHERE server_id = ?1 AND player_id = ?2",
            params![id, player],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    })?;
    let new = first_at >= settings.since && greeted_at.is_none();
    let lines = if new && !settings.new.is_empty() { &settings.new } else { &settings.known };
    let apart = if settings.daily { DAY } else { AGAIN };
    if lines.is_empty() || greeted_at.is_some_and(|at| now() - at < apart) {
        return Ok(());
    }
    app.db.with(|c| {
        c.execute(
            "UPDATE players SET greeted_at = ?3 WHERE server_id = ?1 AND player_id = ?2",
            params![id, player, now()],
        )
    })?;
    say(app, &servers::get(app, id)?, lines, name).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_filled_in() {
        let values = [
            (["{jugador}", "{player}"], Some("Jo{mapa}".to_owned())),
            (["{mapa}", "{map}"], Some("The Island".to_owned())),
            (["{reinicio}", "{restart}"], None),
        ];
        let filled = |line: &str| replace(line, &values);
        assert_eq!(filled("Hola {jugador}, esto es {map}."), Some("Hola Jo{mapa}, esto es The Island.".into()));
        assert_eq!(filled("{otra} {jugador"), Some("{otra} {jugador".into()));
        assert_eq!(filled("Reinicio en {reinicio}"), None);
        assert_eq!(["", "ñ{"].map(filled), [Some(String::new()), Some("ñ{".into())]);
    }

    #[test]
    fn waits_are_short_to_read() {
        assert_eq!([30, 3600, 12_060, 180_000].map(wait), ["1 min", "1 h", "3 h 21 min", "2 d 2 h"]);
    }

    #[test]
    fn only_what_fits_in_the_chat() {
        let lines = |count: usize, length: usize| vec!["a".repeat(length); count];
        let with = |known, enabled, delay| Settings { enabled, known, delay, ..Settings::default() }.check();
        assert_eq!(with(vec![" hola ".into(), "  ".into()], true, 0).unwrap().known, ["hola"]);
        for bad in [with(lines(9, 1), true, 0), with(lines(1, 201), true, 0), with(lines(1, 1), true, 301)] {
            assert_eq!(bad.unwrap_err().code, "bad_welcome");
        }
        assert_eq!(with(vec!["a\nb".into()], false, 0).unwrap_err().code, "bad_welcome");
        assert_eq!(with(Vec::new(), true, 0).unwrap_err().code, "empty_welcome");
        assert!(with(Vec::new(), false, 0).is_ok());
    }
}
