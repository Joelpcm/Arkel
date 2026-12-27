//! How each server was played over the last days: for its Players page, and
//! a notice in Discord every Monday.

use crate::{
    app::App,
    db::now,
    error::Result,
    notify::{self, Kind},
    players::DAY,
    servers::{self, Server},
};
use chrono::{DateTime, Datelike, Timelike, Utc, Weekday};
use chrono_tz::Tz;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::time::Duration;

/// The most active players shown.
const TOP: usize = 5;
/// The week of the last notice.
const SENT: &str = "summary.sent";
/// Days played kept, for a year of summaries.
const KEEP_DAYS: i64 = 400;
/// What Discord takes in one message, with room to spare.
const MOST: usize = 1900;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Active {
    pub id: String,
    pub name: String,
    pub seconds: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub days: i64,
    /// Different players who came.
    pub players: i64,
    /// Of them, those who came for the first time.
    pub new: i64,
    pub seconds: i64,
    /// The same number of days just before, to compare.
    pub seconds_before: i64,
    /// Most at the same time, and when it was last so.
    pub peak: i64,
    pub peak_at: Option<i64>,
    pub top: Vec<Active>,
}

/// Today and the days before it, whole days of UTC.
pub fn summary(app: &App, server: &str, days: i64) -> Result<Summary> {
    let first = now() / DAY - (days - 1);
    let from = first * DAY;
    app.db.with(|c| {
        let count = |sql: &str| c.query_row(sql, params![server, from], |row| row.get::<_, i64>(0));
        let players = count("SELECT COUNT(*) FROM players WHERE server_id = ?1 AND last_at >= ?2")?;
        let new = count("SELECT COUNT(*) FROM players WHERE server_id = ?1 AND first_at >= ?2")?;
        let played = |from: i64, to: i64| {
            c.query_row(
                "SELECT COALESCE(SUM(seconds), 0) FROM play WHERE server_id = ?1 AND day >= ?2 AND day < ?3",
                params![server, from, to],
                |row| row.get::<_, i64>(0),
            )
        };
        let (seconds, seconds_before) = (played(first, i64::MAX)?, played(first - days, first)?);
        let peak: Option<(i64, i64)> = c
            .query_row(
                "SELECT players, at FROM usage WHERE server_id = ?1 AND at >= ?2 AND players > 0
                 ORDER BY players DESC, at DESC LIMIT 1",
                params![server, from],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let mut query = c.prepare(
            "SELECT play.player_id, COALESCE(players.name, play.player_id), SUM(play.seconds) AS total
             FROM play LEFT JOIN players USING (server_id, player_id)
             WHERE play.server_id = ?1 AND play.day >= ?2
             GROUP BY play.player_id ORDER BY total DESC, play.player_id LIMIT ?3",
        )?;
        let top = query
            .query_map(params![server, first, TOP as i64], |row| {
                Ok(Active { id: row.get(0)?, name: row.get(1)?, seconds: row.get(2)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Summary {
            days,
            players,
            new,
            seconds,
            seconds_before,
            peak: peak.map_or(0, |(peak, _)| peak),
            peak_at: peak.map(|(_, at)| at),
            top,
        })
    })
}

/// `45 min`, `3 h 20 min`, `27 h`.
fn hours(seconds: i64) -> String {
    let minutes = seconds / 60;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) if hours < 10 && minutes > 0 => format!("{hours} h {minutes} min"),
        (hours, _) => format!("{hours} h"),
    }
}

/// One line for each server, in Spanish and English.
fn line(server: &Server, summary: &Summary) -> [String; 2] {
    let name = notify::plain(&server.config.name);
    if summary.players == 0 {
        return [format!("**{name}**: nadie ha jugado."), format!("**{name}**: nobody played.")];
    }
    let (players, new, played) = (summary.players, summary.new, hours(summary.seconds));
    let many = |one: &str, more: &str, count: i64| if count == 1 { one.to_owned() } else { more.to_owned() };
    let mut es = format!("**{name}**: {players} {}", many("jugador", "jugadores", players));
    let mut en = format!("**{name}**: {players} {}", many("player", "players", players));
    if new > 0 {
        es += &format!(" ({new} {})", many("nuevo", "nuevos", new));
        en += &format!(" ({new} new)");
    }
    es += &format!(", {played} de juego, hasta {} a la vez.", summary.peak);
    en += &format!(", {played} played, up to {} at once.", summary.peak);
    if !summary.top.is_empty() {
        let top = summary
            .top
            .iter()
            .map(|active| format!("{} ({})", notify::plain(&active.name), hours(active.seconds)))
            .collect::<Vec<_>>()
            .join(", ");
        es += &format!(" Más activos: {top}.");
        en += &format!(" Most active: {top}.");
    }
    [es, en]
}

/// The notice, cut where Discord would.
pub fn notice(app: &App) -> Result<[String; 2]> {
    let mut text = ["📊 **Resumen de los últimos 7 días**".to_owned(), "📊 **The last 7 days**".to_owned()];
    for server in servers::list(app)? {
        let lines = line(&server, &summary(app, &server.id, 7)?);
        for (text, line) in text.iter_mut().zip(lines) {
            if text.len() + line.len() < MOST {
                text.push('\n');
                text.push_str(&line);
            }
        }
    }
    Ok(text)
}

/// The week of a Monday from 10:00 on, where the owner is; nothing otherwise.
fn due(local: DateTime<Tz>) -> Option<String> {
    let week = local.iso_week();
    (local.weekday() == Weekday::Mon && local.hour() >= 10).then(|| format!("{}-W{:02}", week.year(), week.week()))
}

async fn weekly(app: &App) -> Result<()> {
    app.db.with(|c| c.execute("DELETE FROM play WHERE day < ?1", [now() / DAY - KEEP_DAYS]))?;
    let settings = notify::settings(app)?;
    if !settings.events.contains(&Kind::Weekly) || !notify::configured(app)? || servers::list(app)?.is_empty() {
        return Ok(());
    }
    let zone: Tz = settings.timezone.parse().unwrap_or(Tz::UTC);
    let Some(week) = due(Utc::now().with_timezone(&zone)) else { return Ok(()) };
    if app.db.setting(SENT)?.as_deref() == Some(week.as_str()) {
        return Ok(());
    }
    app.db.set_setting(SENT, Some(&week))?;
    let [es, en] = notice(app)?;
    notify::weekly(app, es, en);
    Ok(())
}

pub async fn run(app: App) {
    loop {
        if let Err(error) = weekly(&app).await {
            tracing::warn!("weekly summary: {error}");
        }
        tokio::time::sleep(Duration::from_secs(600)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn it_is_due_on_monday_from_ten_where_the_owner_is() {
        let madrid: Tz = "Europe/Madrid".parse().unwrap();
        let at = |day, hour| madrid.with_ymd_and_hms(2026, 12, day, hour, 5, 0).unwrap();
        assert_eq!(due(at(28, 10)).as_deref(), Some("2026-W53"));
        assert_eq!(due(at(28, 23)).as_deref(), Some("2026-W53"));
        assert_eq!(due(at(28, 9)), None);
        assert_eq!(due(at(29, 10)), None);
    }

    #[test]
    fn times_are_short_to_read() {
        assert_eq!(hours(59), "0 min");
        assert_eq!(hours(45 * 60), "45 min");
        assert_eq!(hours(3 * 3600 + 20 * 60), "3 h 20 min");
        assert_eq!(hours(27 * 3600 + 20 * 60), "27 h");
    }
}
