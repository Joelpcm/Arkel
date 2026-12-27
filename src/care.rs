//! What the panel does on its own to keep each map healthy: restart it when
//! nobody is in and it has been open long, when it uses too much memory or
//! when it stays slow.

use crate::{
    app::App,
    auth::audit,
    db::now,
    error::{Error, Result},
    features,
    live::Phase,
    notify,
    servers::{self, Why},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, time::Duration};

const NAME: &str = "care";
const TURN: Duration = Duration::from_secs(60);
/// Nobody in for this long before a restart for being open long.
const ALONE: i64 = 600;
/// Memory above the limit for this long, so that a peak does not count.
const HIGH: i64 = 180;
/// Between two restarts the panel decides; also how long a map must be open
/// before memory or slowness count.
const PAUSE: i64 = 3600;
/// A restart for memory or slowness that did not help within this time is not
/// repeated: the owner is told instead.
const AGAIN: i64 = 6 * 3600;
const GB: u64 = 1 << 30;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Restart when nobody is in and it has been open `idle_hours`.
    pub idle: bool,
    pub idle_hours: u32,
    /// Restart when it uses more than `memory_gb`.
    pub memory: bool,
    pub memory_gb: u32,
    /// Watch the FPS: below `slow_fps` for `slow_minutes`.
    pub slow: bool,
    pub slow_fps: u32,
    pub slow_minutes: u32,
    /// Restart then, instead of only telling the owner.
    pub slow_restart: bool,
    /// Players are warned this long before a restart.
    pub minutes: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            idle: false,
            idle_hours: 24,
            memory: false,
            memory_gb: 16,
            slow: false,
            slow_fps: 10,
            slow_minutes: 10,
            slow_restart: false,
            minutes: 10,
        }
    }
}

impl Settings {
    fn check(self, limit_mb: u32) -> Result<Self> {
        let bad = || Err(Error::invalid("bad_care", "Some value is out of range"));
        if !(1..=168).contains(&self.idle_hours)
            || !(1..=256).contains(&self.memory_gb)
            || !(1..=29).contains(&self.slow_fps)
            || !(1..=120).contains(&self.slow_minutes)
        {
            return bad();
        }
        servers::check_minutes(self.minutes)?;
        if self.memory && limit_mb > 0 && u64::from(self.memory_gb) * 1024 >= u64::from(limit_mb) {
            // The map closes at its limit: the restart would never come.
            return Err(Error::invalid("memory_over_limit", "Choose less memory than the map's limit"));
        }
        Ok(self)
    }

    fn any(&self) -> bool {
        self.idle || self.memory || self.slow
    }
}

pub fn read(app: &App, server: &str) -> Result<Settings> {
    features::read(app, server, NAME)
}

pub fn save(app: &App, server: &str, settings: Settings) -> Result<Settings> {
    let limit = servers::get(app, server)?.config.memory_mb;
    let settings = settings.check(limit)?;
    features::write(app, server, NAME, &settings)?;
    Ok(settings)
}

/// Why the panel restarts a map; also its name in the activity log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Idle,
    Memory,
    Slow,
}

impl Reason {
    fn key(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Memory => "memory",
            Self::Slow => "slow",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Restart(Reason),
    /// Only the owner is told.
    Tell(Reason),
}

/// What the panel sees of a map in one turn.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    pub started_at: i64,
    pub ready_at: i64,
    pub alone: bool,
    pub memory: Option<u64>,
    pub fps: Option<u32>,
}

/// What the panel remembers of a map between turns.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    started_at: i64,
    alone_since: Option<i64>,
    high_since: Option<i64>,
    slow_since: Option<i64>,
    /// The owner was told about this stretch.
    told_high: bool,
    told_slow: bool,
    /// Last restart the panel asked for, and the last for memory or slowness.
    tried_at: Option<i64>,
    cured_at: Option<i64>,
}

fn since(was: Option<i64>, now: bool, at: i64) -> Option<i64> {
    now.then(|| was.unwrap_or(at))
}

/// What to do, if anything, given what was seen.
pub fn decide(settings: &Settings, watch: &mut Watch, look: &Look, at: i64) -> Option<Decision> {
    if watch.started_at != look.started_at {
        *watch = Watch {
            started_at: look.started_at,
            tried_at: watch.tried_at,
            cured_at: watch.cured_at,
            ..Watch::default()
        };
    }
    watch.alone_since = since(watch.alone_since, look.alone, at);
    let high = look.memory.is_some_and(|memory| memory > u64::from(settings.memory_gb) * GB);
    watch.high_since = since(watch.high_since, settings.memory && high, at);
    let slow = look.fps.is_some_and(|fps| fps < settings.slow_fps);
    watch.slow_since = since(watch.slow_since, settings.slow && slow, at);
    watch.told_high &= watch.high_since.is_some();
    watch.told_slow &= watch.slow_since.is_some();

    let up = at - look.ready_at;
    let waited = watch.tried_at.is_none_or(|tried| at - tried >= PAUSE);
    let lasted = |from: Option<i64>, long: i64| from.is_some_and(|from| at - from >= long);
    if settings.idle && waited && up >= i64::from(settings.idle_hours) * 3600 && lasted(watch.alone_since, ALONE) {
        return Some(Decision::Restart(Reason::Idle));
    }
    // A restart for these that did not help is not repeated: it would come
    // back again and again.
    let cure = waited && up >= PAUSE && watch.cured_at.is_none_or(|cured| at - cured >= AGAIN);
    if lasted(watch.high_since, HIGH) {
        if cure {
            return Some(Decision::Restart(Reason::Memory));
        }
        if !std::mem::replace(&mut watch.told_high, true) {
            return Some(Decision::Tell(Reason::Memory));
        }
    }
    if lasted(watch.slow_since, i64::from(settings.slow_minutes) * 60) {
        if settings.slow_restart && cure {
            return Some(Decision::Restart(Reason::Slow));
        }
        if !std::mem::replace(&mut watch.told_slow, true) {
            return Some(Decision::Tell(Reason::Slow));
        }
    }
    None
}

/// What the owner reads, in Spanish and English; `{name}` is the server.
fn notice(decision: &Decision, settings: &Settings, look: &Look, at: i64) -> (String, String) {
    let gb = format!("{:.1}", look.memory.unwrap_or_default() as f64 / GB as f64);
    let coma = gb.replace('.', ",");
    let fps = look.fps.unwrap_or_default();
    let (minutes, hours) = (settings.slow_minutes, (at - look.ready_at) / 3600);
    match decision {
        Decision::Restart(Reason::Idle) => (
            format!("🔄 {{name}} se reinicia: llevaba {hours} h encendido y vacío"),
            format!("🔄 Restarting {{name}}: open for {hours} h with nobody in"),
        ),
        Decision::Restart(Reason::Memory) => (
            format!("🔄 {{name}} se reinicia: usaba {coma} GB de memoria"),
            format!("🔄 Restarting {{name}}: it was using {gb} GB of memory"),
        ),
        Decision::Restart(Reason::Slow) => (
            format!("🔄 {{name}} se reinicia: lleva {minutes} min por debajo de {} FPS ({fps})", settings.slow_fps),
            format!("🔄 Restarting {{name}}: below {} FPS for {minutes} min ({fps})", settings.slow_fps),
        ),
        Decision::Tell(Reason::Memory) => (
            format!("⚠️ {{name}} usa {coma} GB de memoria. Ya se reinició hace poco, así que no se reinicia otra vez"),
            format!("⚠️ {{name}} is using {gb} GB of memory. It restarted not long ago, so it is not restarted again"),
        ),
        Decision::Tell(_) => (
            format!("🐢 {{name}} va lento: lleva {minutes} min por debajo de {} FPS ({fps})", settings.slow_fps),
            format!("🐢 {{name}} is slow: below {} FPS for {minutes} min ({fps})", settings.slow_fps),
        ),
    }
}

/// One look at one server.
async fn tend(app: &App, server: &servers::Server, watch: &mut Watch) -> Result<()> {
    let id = &server.id;
    let settings = read(app, id)?;
    let look = app.live.with(id, |live| {
        // Without a recent list of players nobody knows who is in.
        let fresh = now() - live.players_at < 120;
        (live.phase == Phase::Running).then_some(())?;
        Some(Look {
            started_at: live.started_at,
            ready_at: live.ready_at?,
            alone: fresh && live.players.is_empty(),
            memory: live.usage.map(|usage| usage.memory),
            fps: live.fps,
        })
    });
    let Some(look) = look.filter(|_| settings.any() && server.desired && !app.ops.busy(Some(id))) else {
        *watch = Watch { tried_at: watch.tried_at, cured_at: watch.cured_at, ..Watch::default() };
        return Ok(());
    };
    let at = now();
    let Some(decision) = decide(&settings, watch, &look, at) else { return Ok(()) };
    if let Decision::Restart(reason) = decision {
        // Also when it fails or somebody cancels it: no trying every minute.
        watch.tried_at = Some(at);
        if reason != Reason::Idle {
            watch.cured_at = Some(at);
        }
    }
    act(app, id, &decision, &settings, &look, at)
}

/// Do what was decided: restart after warning the players, and tell the owner.
pub fn act(app: &App, id: &str, decision: &Decision, settings: &Settings, look: &Look, at: i64) -> Result<()> {
    if let Decision::Restart(reason) = decision {
        match servers::restart_for(app, id, settings.minutes, Why::Care) {
            Ok(_) => {
                tracing::info!(server = id, reason = reason.key(), "restarting on its own");
                audit(&app.db, None, "server.auto_restart", Some(id), reason.key());
            }
            Err(error) if error.code == "busy" => return Ok(()),
            Err(error) => return Err(error),
        }
    }
    if let Decision::Tell(reason) = decision {
        tracing::info!(server = id, reason = reason.key(), "telling the owner");
    }
    let (es, en) = notice(decision, settings, look, at);
    notify::care(app, id, &es, &en);
    Ok(())
}

pub async fn run(app: App) {
    let mut watches: HashMap<String, Watch> = HashMap::new();
    loop {
        tokio::time::sleep(TURN).await;
        let list = match servers::list(&app) {
            Ok(list) => list,
            Err(error) => {
                tracing::error!("care: {error}");
                continue;
            }
        };
        watches.retain(|id, _| list.iter().any(|server| &server.id == id));
        for server in &list {
            let watch = watches.entry(server.id.clone()).or_default();
            if let Err(error) = tend(&app, server, watch).await {
                tracing::warn!(server = server.id, "care: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: i64 = 1_000_000;

    fn look(minutes: i64, alone: bool, memory_gb: u64, fps: u32) -> (Look, i64) {
        let look = Look { started_at: START, ready_at: START, alone, memory: Some(memory_gb * GB), fps: Some(fps) };
        (look, START + minutes * 60)
    }

    #[test]
    fn an_empty_map_open_long_is_restarted() {
        let settings = Settings { idle: true, idle_hours: 6, ..Settings::default() };
        let mut watch = Watch::default();
        // Open long, but somebody is in.
        let (busy, at) = look(7 * 60, false, 8, 30);
        assert_eq!(decide(&settings, &mut watch, &busy, at), None);
        // Empty for less than ten minutes.
        let (empty, at) = look(7 * 60 + 1, true, 8, 30);
        assert_eq!(decide(&settings, &mut watch, &empty, at), None);
        assert_eq!(decide(&settings, &mut watch, &empty, at + 9 * 60), None);
        assert_eq!(decide(&settings, &mut watch, &empty, at + 10 * 60), Some(Decision::Restart(Reason::Idle)));
        // Not open long enough.
        let mut watch = Watch::default();
        let (young, at) = look(5 * 60, true, 8, 30);
        assert_eq!(decide(&settings, &mut watch, &young, at), None);
        assert_eq!(decide(&settings, &mut watch, &young, at + 20 * 60), None);
    }

    #[test]
    fn memory_restarts_once_then_only_tells() {
        let settings = Settings { memory: true, memory_gb: 12, ..Settings::default() };
        let mut watch = Watch::default();
        let (high, at) = look(120, false, 13, 30);
        assert_eq!(decide(&settings, &mut watch, &high, at), None);
        // A peak is not enough.
        let (low, _) = look(121, false, 11, 30);
        assert_eq!(decide(&settings, &mut watch, &low, at + 60), None);
        assert_eq!(decide(&settings, &mut watch, &high, at + 120), None);
        assert_eq!(decide(&settings, &mut watch, &high, at + 120 + HIGH), Some(Decision::Restart(Reason::Memory)));
        watch.tried_at = Some(at + 120 + HIGH);
        watch.cured_at = watch.tried_at;
        // It started again and soon uses as much: told once, not restarted.
        let next = START + 3 * 3600;
        let again = Look { started_at: next, ready_at: next, ..high };
        assert_eq!(decide(&settings, &mut watch, &again, next + 2 * 3600), None);
        assert_eq!(decide(&settings, &mut watch, &again, next + 2 * 3600 + HIGH), Some(Decision::Tell(Reason::Memory)));
        assert_eq!(decide(&settings, &mut watch, &again, next + 2 * 3600 + HIGH + 60), None);
    }

    #[test]
    fn a_slow_map_is_told_or_restarted() {
        let settings = Settings { slow: true, slow_fps: 15, slow_minutes: 10, ..Settings::default() };
        let mut watch = Watch::default();
        let (slow, at) = look(30, false, 8, 12);
        assert_eq!(decide(&settings, &mut watch, &slow, at), None);
        assert_eq!(decide(&settings, &mut watch, &slow, at + 600), Some(Decision::Tell(Reason::Slow)));
        assert_eq!(decide(&settings, &mut watch, &slow, at + 660), None);
        // Fast again, then slow again: a new stretch.
        let (fast, _) = look(45, false, 8, 30);
        assert_eq!(decide(&settings, &mut watch, &fast, at + 720), None);
        assert_eq!(decide(&settings, &mut watch, &slow, at + 780), None);
        assert_eq!(decide(&settings, &mut watch, &slow, at + 1380), Some(Decision::Tell(Reason::Slow)));

        // Restarting needs the map open for an hour.
        let settings = Settings { slow_restart: true, ..settings };
        let mut watch = Watch::default();
        assert_eq!(decide(&settings, &mut watch, &slow, at), None);
        assert_eq!(decide(&settings, &mut watch, &slow, at + 600), Some(Decision::Tell(Reason::Slow)));
        assert_eq!(decide(&settings, &mut watch, &slow, START + PAUSE), Some(Decision::Restart(Reason::Slow)));
    }

    #[test]
    fn values_are_checked() {
        assert!(Settings::default().check(0).is_ok());
        assert!(Settings { idle_hours: 0, ..Settings::default() }.check(0).is_err());
        assert!(Settings { minutes: 61, ..Settings::default() }.check(0).is_err());
        let over = Settings { memory: true, memory_gb: 16, ..Settings::default() };
        assert_eq!(over.clone().check(16 * 1024).unwrap_err().code, "memory_over_limit");
        assert!(over.check(20 * 1024).is_ok());
    }
}
