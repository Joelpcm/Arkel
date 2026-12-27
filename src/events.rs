//! Events: multipliers that come and go by themselves, such as a weekend of
//! double experience. They are a layer over the server's settings, added when
//! the map starts, so the settings themselves never change.

use crate::{
    app::App,
    catalog::{self, Files},
    crypto,
    db::now,
    error::{Error, Result},
    live::Phase,
    mods, notify, servers,
};
use chrono::{DateTime, Datelike, Days, NaiveDateTime, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use rusqlite::{OptionalExtension, Row, params, types::Type};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    str::FromStr,
    time::Duration,
};

const TURN: Duration = Duration::from_secs(5);
/// Time for the players to come back before announcing the event.
const RETURN: i64 = 90;
const REPEAT: i64 = 1800;
const MOST: usize = 50;
const MOST_MODS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Xp,
    Harvest,
    Taming,
    Breeding,
}

impl Effect {
    /// Settings it touches, and whether a lower value is the better one.
    fn settings(self) -> &'static [(&'static str, bool)] {
        match self {
            Self::Xp => &[("XPMultiplier", false)],
            Self::Harvest => &[("HarvestAmountMultiplier", false)],
            Self::Taming => &[("TamingSpeedMultiplier", false)],
            // Babies that grow faster also need care more often, or there is
            // no time to imprint them.
            Self::Breeding => &[
                ("MatingIntervalMultiplier", true),
                ("EggHatchSpeedMultiplier", false),
                ("BabyMatureSpeedMultiplier", false),
                ("BabyCuddleIntervalMultiplier", true),
            ],
        }
    }

    fn name(self, english: bool) -> &'static str {
        match (self, english) {
            (Self::Xp, false) => "experiencia",
            (Self::Xp, true) => "experience",
            (Self::Harvest, false) => "recolección",
            (Self::Harvest, true) => "harvest",
            (Self::Taming, false) => "doma",
            (Self::Taming, true) => "taming",
            (Self::Breeding, false) => "cría",
            (Self::Breeding, true) => "breeding",
        }
    }
}

type Effects = BTreeMap<Effect, f64>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum When {
    /// Days are counted from Sunday, which is 0. Times are minutes of the day.
    Weekly {
        start_day: u32,
        start: u32,
        end_day: u32,
        end: u32,
        timezone: String,
    },
    Once {
        start: i64,
        end: i64,
    },
}

const DAY: u32 = 24 * 60;

/// The next time the clock of a place shows a day of the week and a time.
fn next_time(zone: Tz, day: u32, minutes: u32, after: i64) -> Option<i64> {
    let from = DateTime::<Utc>::from_timestamp(after, 0)?.with_timezone(&zone);
    let time = NaiveTime::from_num_seconds_from_midnight_opt(minutes * 60, 0)?;
    (0..=7).find_map(|ahead| {
        let date = from.date_naive().checked_add_days(Days::new(ahead))?;
        if date.weekday().num_days_from_sunday() != day {
            return None;
        }
        let local: NaiveDateTime = date.and_time(time);
        // The hour that summer time skips happens one hour later.
        let at = zone
            .from_local_datetime(&local)
            .earliest()
            .or_else(|| zone.from_local_datetime(&(local + chrono::Duration::hours(1))).earliest())?;
        (at.timestamp() > after).then_some(at.timestamp())
    })
}

impl When {
    fn check(&self) -> Result<()> {
        let ok = match self {
            Self::Weekly { start_day, start, end_day, end, timezone } => {
                *start_day < 7
                    && *end_day < 7
                    && *start < DAY
                    && *end < DAY
                    && (start_day, start) != (end_day, end)
                    && Tz::from_str(timezone).is_ok()
            }
            Self::Once { start, end } => {
                0 < *start && start < end && DateTime::<Utc>::from_timestamp(*end, 0).is_some()
            }
        };
        if ok { Ok(()) } else { Err(Error::invalid("bad_dates", "The event must end after it starts")) }
    }

    fn includes(&self, at: i64) -> bool {
        match self {
            Self::Once { start, end } => (*start..*end).contains(&at),
            Self::Weekly { start_day, start, end_day, end, timezone } => {
                let (Ok(zone), Some(at)) = (Tz::from_str(timezone), DateTime::<Utc>::from_timestamp(at, 0)) else {
                    return false;
                };
                let at = at.with_timezone(&zone);
                let at = at.weekday().num_days_from_sunday() * DAY + at.hour() * 60 + at.minute();
                let (start, end) = (start_day * DAY + start, end_day * DAY + end);
                if start < end { (start..end).contains(&at) } else { at >= start || at < end }
            }
        }
    }

    /// When it starts or, if it is on, when it ends.
    fn next(&self, at: i64) -> Option<i64> {
        let on = self.includes(at);
        match self {
            Self::Once { start, end } if at < *end => Some(if on { *end } else { *start }),
            Self::Once { .. } => None,
            Self::Weekly { start_day, start, end_day, end, timezone } => {
                let (day, minutes) = if on { (end_day, end) } else { (start_day, start) };
                next_time(Tz::from_str(timezone).ok()?, *day, *minutes, at)
            }
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct GameEvent {
    pub id: String,
    pub server: String,
    #[serde(flatten)]
    pub new: NewEvent,
    /// Its multipliers are part of the configuration.
    pub active: bool,
    /// It has been active at least once.
    pub ran: bool,
    /// When it starts or, if it is active, when it ends.
    pub next_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewEvent {
    pub name: String,
    /// How many times better each thing is.
    #[serde(default)]
    pub effects: Effects,
    /// Mods that are there only while it lasts, such as Christmas.
    #[serde(default)]
    pub mods: Vec<u64>,
    /// When it is over, the game still loads what its mods brought, without
    /// the event itself. Otherwise those things disappear.
    #[serde(default = "yes")]
    pub keep: bool,
    pub when: When,
    /// Warning before the restarts.
    pub minutes: u32,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

impl NewEvent {
    fn check(&self) -> Result<()> {
        let length = self.name.trim().chars().count();
        if length == 0 || length > 60 || self.name.contains(char::is_control) {
            return Err(Error::invalid("bad_name", "The name must have between 1 and 60 characters"));
        }
        self.mods.iter().try_for_each(|id| mods::check_id(*id))?;
        if self.mods.len() > MOST_MODS {
            return Err(Error::invalid("too_many_event_mods", format!("Use {MOST_MODS} mods at most")));
        }
        if (self.effects.is_empty() && self.mods.is_empty())
            || self.effects.values().any(|times| !(*times > 1.0 && *times <= 20.0))
        {
            return Err(Error::invalid("bad_effects", "Choose something to improve, up to 20 times"));
        }
        servers::check_minutes(self.minutes)?;
        self.when.check()
    }
}

const COLUMNS: &str = "id, server_id, data, active, ran";

fn read(row: &Row) -> rusqlite::Result<GameEvent> {
    let new: NewEvent = serde_json::from_str(&row.get::<_, String>(2)?)
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(2, Type::Text, Box::new(error)))?;
    let next_at = if new.enabled { new.when.next(now()) } else { None };
    Ok(GameEvent { id: row.get(0)?, server: row.get(1)?, new, active: row.get(3)?, ran: row.get(4)?, next_at })
}

pub fn list(app: &App, server: &str) -> Result<Vec<GameEvent>> {
    let sql = format!("SELECT {COLUMNS} FROM events WHERE server_id = ?1 ORDER BY rowid");
    app.db.with(|c| c.prepare(&sql)?.query_map([server], read)?.collect())
}

fn active(app: &App, server: &str) -> Result<Vec<GameEvent>> {
    let sql = format!("SELECT {COLUMNS} FROM events WHERE server_id = ?1 AND active = 1 ORDER BY rowid");
    app.db.with(|c| c.prepare(&sql)?.query_map([server], read)?.collect())
}

/// Names of the events in the configuration.
pub fn names(app: &App, server: &str) -> Vec<String> {
    active(app, server).unwrap_or_default().into_iter().map(|event| event.new.name).collect()
}

pub fn get(app: &App, server: &str, id: &str) -> Result<GameEvent> {
    let sql = format!("SELECT {COLUMNS} FROM events WHERE server_id = ?1 AND id = ?2");
    app.db.with(|c| c.query_row(&sql, [server, id], read).optional())?.ok_or_else(|| Error::not_found("Event"))
}

pub fn create(app: &App, server: &str, mut new: NewEvent) -> Result<GameEvent> {
    new.check()?;
    if list(app, server)?.len() >= MOST {
        return Err(Error::invalid("too_many", "There are too many events"));
    }
    new.name = new.name.trim().to_owned();
    let (id, data) = (crypto::new_id(), serde_json::to_string(&new)?);
    app.db.with(|c| c.execute("INSERT INTO events (id, server_id, data) VALUES (?1, ?2, ?3)", [&id, server, &data]))?;
    get(app, server, &id)
}

/// Give a server the events of another one. They start when they should.
pub fn copy(app: &App, from: &str, to: &str) -> Result<()> {
    for event in list(app, from)? {
        create(app, to, event.new)?;
    }
    Ok(())
}

pub fn update(app: &App, server: &str, id: &str, mut new: NewEvent) -> Result<GameEvent> {
    get(app, server, id)?;
    new.check()?;
    new.name = new.name.trim().to_owned();
    let data = serde_json::to_string(&new)?;
    app.db.with(|c| c.execute("UPDATE events SET data = ?2 WHERE id = ?1", [id, &data]))?;
    servers::announce(app, &servers::get(app, server)?);
    get(app, server, id)
}

pub fn delete(app: &App, server: &str, id: &str) -> Result<()> {
    if get(app, server, id)?.active {
        return Err(Error::conflict("event_active", "Turn the event off first"));
    }
    app.db.with(|c| c.execute("DELETE FROM events WHERE id = ?1", [id]))?;
    Ok(())
}

/// With several events at once, the best of each thing.
fn combine(events: &[GameEvent]) -> Effects {
    let mut all = Effects::new();
    for (effect, times) in events.iter().flat_map(|event| &event.new.effects) {
        let best = all.entry(*effect).or_insert(*times);
        *best = best.max(*times);
    }
    all
}

fn improve(files: &mut Files, effects: &Effects) -> Result<()> {
    let normal = files.settings();
    let mut changes = BTreeMap::new();
    for (effect, times) in effects {
        for (key, lower) in effect.settings() {
            let value = normal.get(*key).and_then(|value| value.parse::<f64>().ok()).unwrap_or(1.0);
            let value = if *lower { value / times } else { value * times };
            // A big event on a big value must not stop the map from starting.
            let value = catalog::limits(key).fit(value);
            // Six decimals, without the zeros at the end.
            let text = format!("{value:.6}");
            let text = text.trim_end_matches('0').trim_end_matches('.');
            changes.insert((*key).to_owned(), Some(text.to_owned()));
        }
    }
    files.apply(&changes)
}

/// Add the active events of a server to its configuration.
pub fn apply(app: &App, server: &str, files: &mut Files) -> Result<()> {
    improve(files, &combine(&active(app, server)?))
}

/// Mods of a server because of its events: the ones that work now and the ones
/// that only keep what they brought.
pub fn mods(app: &App, server: &str) -> Result<(Vec<u64>, Vec<u64>)> {
    let (mut now, mut before) = (Vec::new(), Vec::new());
    for event in list(app, server)? {
        if event.active {
            now.extend(event.new.mods);
        } else if event.ran && event.new.keep {
            before.extend(event.new.mods);
        }
    }
    Ok((now, before))
}

/// Put or remove the events whose time has come, restarting the map if it is
/// running.
async fn switch(app: &App, server: &str) -> Result<()> {
    let at = now();
    // The warning goes first, so that the restart happens on time.
    let wrong: Vec<_> = list(app, server)?
        .into_iter()
        .map(|event| {
            let on = event.new.enabled && event.new.when.includes(at + i64::from(event.new.minutes) * 60);
            (event, on)
        })
        .filter(|(event, on)| event.active != *on)
        .collect();
    let Some(minutes) = wrong.iter().map(|(event, _)| event.new.minutes).max() else { return Ok(()) };
    if app.ops.busy(Some(server)) {
        return Ok(());
    }
    let running = app.engine.inspect_server(server).await?.is_some_and(|state| state.running);
    let phase = app.live.with(server, |live| live.phase);
    if running && phase != Phase::Running {
        // Wait for it to finish loading.
        return Ok(());
    }
    let mark = |back: bool| {
        app.db.with(|c| {
            for (event, on) in &wrong {
                let (active, ran) = if back { (event.active, event.ran) } else { (*on, event.ran || *on) };
                c.execute("UPDATE events SET active = ?2, ran = ?3 WHERE id = ?1", params![event.id, active, ran])?;
            }
            Ok(())
        })
    };
    mark(false)?;
    let current = servers::get(app, server)?;
    if running && servers::view(app, &current).needs_restart {
        // Whoever cancels it keeps the map as it is until the next start.
        if let Err(error) = servers::restart_for(app, server, minutes, servers::Why::Event) {
            mark(true)?;
            return if error.code == "busy" { Ok(()) } else { Err(error) };
        }
    }
    for (event, on) in &wrong {
        tracing::info!(server, event = event.new.name, on, "event");
        if running {
            notify::event(app, server, &event.new.name, *on);
        }
    }
    servers::announce(app, &current);
    Ok(())
}

fn hours(seconds: i64, english: bool) -> String {
    let (count, unit) = if seconds >= 2 * 86400 {
        (seconds / 86400, if english { "days" } else { "días" })
    } else if seconds >= 2 * 3600 {
        (seconds / 3600, if english { "hours" } else { "horas" })
    } else {
        ((seconds / 60).max(1), if english { "minutes" } else { "minutos" })
    };
    format!("{count} {unit}")
}

fn announcement(event: &GameEvent, at: i64, english: bool) -> String {
    let effects: Vec<_> =
        event.new.effects.iter().map(|(effect, times)| format!("{} x{times}", effect.name(english))).collect();
    let effects = if effects.is_empty() { String::new() } else { format!(": {}", effects.join(", ")) };
    let mut text = format!("{}{effects}.", event.new.name);
    if let Some(end) = event.next_at {
        let left = hours(end - at, english);
        text += &if english { format!(" Ends in {left}.") } else { format!(" Termina en {left}.") };
    }
    text
}

/// Remind the players of the active events now and then.
async fn announce(app: &App, server: &servers::Server, told: &mut HashMap<String, i64>) -> Result<()> {
    let at = now();
    let ready = app.live.with(&server.id, |live| {
        (live.phase == Phase::Running && !live.players.is_empty()).then_some(live.ready_at).flatten()
    });
    let Some(ready) = ready.filter(|ready| at - ready >= RETURN) else { return Ok(()) };
    // A restart announces it again.
    if told.get(&server.id).is_some_and(|told| *told >= ready && at - told < REPEAT) {
        return Ok(());
    }
    // The map may still run without it, if somebody cancelled the restart.
    if app.ops.busy(Some(&server.id)) || servers::view(app, server).needs_restart {
        return Ok(());
    }
    for event in active(app, &server.id)? {
        told.insert(server.id.clone(), at);
        let text = announcement(&event, at, server.config.language == "en");
        servers::command(app, &server.id, &format!("ServerChat {text}")).await?;
    }
    Ok(())
}

pub async fn run(app: App) {
    let mut told = HashMap::new();
    loop {
        match servers::list(&app) {
            Ok(servers) => {
                for server in servers {
                    if let Err(error) = switch(&app, &server.id).await {
                        tracing::warn!(server = server.id, "event: {error}");
                    }
                    if let Err(error) = announce(&app, &server, &mut told).await {
                        tracing::warn!(server = server.id, "event announcement: {error}");
                    }
                }
            }
            Err(error) => tracing::error!("events: {error}"),
        }
        tokio::time::sleep(TURN).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> i64 {
        DateTime::parse_from_rfc3339(text).unwrap().timestamp()
    }

    #[test]
    fn a_weekend_follows_the_clock_of_the_place() {
        // Friday 18:00 to Monday 06:00; Saturday is not between 5 and 1.
        let weekend =
            When::Weekly { start_day: 5, start: 1080, end_day: 1, end: 360, timezone: "Europe/Madrid".into() };
        weekend.check().unwrap();
        for (time, on, next) in [
            ("2027-03-26T16:59:00Z", false, "2027-03-26T17:00:00Z"),
            // The clock changes on Sunday 28.
            ("2027-03-26T17:00:00Z", true, "2027-03-29T04:00:00Z"),
            ("2027-03-27T12:00:00Z", true, "2027-03-29T04:00:00Z"),
            ("2027-03-29T04:00:00Z", false, "2027-04-02T16:00:00Z"),
        ] {
            assert_eq!((weekend.includes(at(time)), weekend.next(at(time))), (on, Some(at(next))), "{time}");
        }
    }

    #[test]
    fn a_single_event_ends_for_good() {
        let once = When::Once { start: 100, end: 200 };
        assert_eq!([50, 100, 199, 200].map(|at| once.includes(at)), [false, true, true, false]);
        assert_eq!([50, 150, 200].map(|at| once.next(at)), [Some(100), Some(200), None]);
        assert!(When::Once { start: 200, end: 100 }.check().is_err());
    }

    #[test]
    fn effects_improve_what_the_server_already_has() {
        let mut files = Files::default();
        files.user.set("ServerSettings", "XPMultiplier", "1.5");
        improve(&mut files, &Effects::from([(Effect::Xp, 2.0), (Effect::Breeding, 3.0)])).unwrap();
        let settings = files.settings();
        assert_eq!(settings["XPMultiplier"], "3");
        assert_eq!(settings["BabyMatureSpeedMultiplier"], "3");
        assert_eq!(settings["MatingIntervalMultiplier"], "0.333333");
        assert!(!settings.contains_key("TamingSpeedMultiplier"));
    }
}
