//! Finding new versions of the game and installing them.

use crate::{
    app::App,
    backup::{self, Reason},
    db::now,
    engine::Mount,
    error::{Error, Result},
    game, notify,
    ops::{self, Operation, Progress},
    servers::{self, Why},
};
use chrono::{DateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, str::FromStr, time::Duration};
use tokio::{
    sync::{mpsc, watch},
    task::JoinSet,
};

const CHECK_EVERY: i64 = 3600;
/// After trying a version, successfully or not, leave it alone for a while.
const TRY_AGAIN: i64 = 6 * 3600;
/// Hours after the chosen one in which an update may still begin.
const WINDOW: u32 = 3;
/// How long to wait for a server that is doing something else.
const PATIENCE: Duration = Duration::from_secs(900);
const DAY: i64 = 86_400;

/// How often every file of the game is checked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verify {
    #[default]
    Never,
    Weekly,
    Monthly,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    /// Install new versions without asking.
    pub auto: bool,
    /// Warning for the players.
    pub minutes: u32,
    /// Make a backup of each running server first.
    pub backup: bool,
    /// Only from this hour on, or at any time.
    pub hour: Option<u32>,
    pub timezone: String,
    /// Check every file now and then, at the same hour as the updates.
    #[serde(default)]
    pub verify: Verify,
    /// Check every file when installing a new version too.
    #[serde(default = "yes")]
    pub verify_after: bool,
}

const fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto: false,
            minutes: 15,
            backup: true,
            hour: None,
            timezone: "UTC".into(),
            verify: Verify::Never,
            verify_after: true,
        }
    }
}

/// What the maps are closed for.
#[derive(Clone, Copy)]
struct Job {
    kind: &'static str,
    why: Why,
    reason: Reason,
    /// Check every file, not only what changed.
    validate: bool,
}

impl Job {
    fn update(settings: &Settings) -> Self {
        Self { kind: "update", why: Why::Update, reason: Reason::BeforeUpdate, validate: settings.verify_after }
    }
    const VERIFY: Self = Self { kind: "verify", why: Why::Care, reason: Reason::BeforeVerify, validate: true };
}

pub fn settings(app: &App) -> Result<Settings> {
    Ok(match app.db.setting("updates")? {
        Some(json) => serde_json::from_str(&json)?,
        None => Settings::default(),
    })
}

pub fn save(app: &App, settings: &Settings) -> Result<()> {
    servers::check_minutes(settings.minutes)?;
    if settings.hour.is_some_and(|hour| hour > 23) || chrono_tz::Tz::from_str(&settings.timezone).is_err() {
        return Err(Error::invalid("bad_schedule", "The schedule is not valid"));
    }
    app.db.set_setting("updates", Some(&serde_json::to_string(settings)?))
}

/// Ask Steam for the newest build.
pub async fn check(app: &App) -> Result<String> {
    let _one = app.checking.lock().await;
    crate::files::shared_dir(app, "server")?;
    let mut found = None;
    let mut line = |text: &str| {
        if let Some(build) = text.trim().strip_prefix("build=") {
            found = Some(build.to_owned());
        }
    };
    // The simulated game reads there which build to offer.
    let mount = Mount { source: "server".into(), target: "/ark/server", read_only: true };
    let code = app.engine.job("check", &["latest-build"], &[mount], &mut line).await?;
    let build = found
        .filter(|build| code == 0 && !build.is_empty() && build.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| Error::engine("Steam did not say which version is the newest"))?;
    let news = app.db.setting("game.latest")?.as_deref() != Some(&build);
    app.db.set_setting("game.latest", Some(&build))?;
    app.db.set_setting("game.checked_at", Some(&now().to_string()))?;
    if news && game::build(app).is_some_and(|installed| installed != build) {
        notify::new_build(app, &build);
    }
    game::announce(app).await;
    Ok(build)
}

pub fn start(app: &App, minutes: u32) -> Result<Operation> {
    servers::check_minutes(minutes)?;
    if !game::installed(app) {
        return Err(Error::conflict("not_installed", "The game is not installed yet"));
    }
    let owned = app.clone();
    ops::start(app, "update", None, |progress| async move {
        progress.step("find");
        game::ensure_image(&owned, &progress).await?;
        let build = check(&owned).await?;
        if game::build(&owned).as_deref() == Some(&build) {
            return Err(Error::conflict("up_to_date", "The game is already up to date"));
        }
        owned.db.set_setting("game.tried", Some(&format!("{build} {}", now())))?;
        let job = Job::update(&settings(&owned)?);
        maintain(&owned, &progress, minutes, job).await.map(drop)
    })
}

/// Check every file of the game and download again what is wrong, closing
/// and opening the maps as an update does. A new version, if there is one,
/// comes too: Steam always installs the latest.
pub fn start_verify(app: &App, minutes: u32) -> Result<Operation> {
    servers::check_minutes(minutes)?;
    if !game::installed(app) {
        return Err(Error::conflict("not_installed", "The game is not installed yet"));
    }
    let owned = app.clone();
    ops::start(app, "verify", None, |progress| async move {
        owned.db.set_setting("game.verify_tried", Some(&now().to_string()))?;
        if maintain(&owned, &progress, minutes, Job::VERIFY).await? {
            notify::repaired(&owned);
        }
        Ok(())
    })
}

async fn running(app: &App, id: &str) -> Result<bool> {
    Ok(app.engine.inspect_server(id).await?.is_some_and(|state| state.running))
}

/// Close every map, change the files and open the maps again. Says whether
/// something had to be downloaded.
async fn maintain(app: &App, progress: &Progress, minutes: u32, job: Job) -> Result<bool> {
    let backup = settings(app)?.backup;
    let (go, _) = watch::channel(false);
    let mut maps = JoinSet::new();
    let result = close_and_install(app, progress, &go, &mut maps, minutes, backup, job).await;
    if result.is_err() {
        // The players of the other maps keep playing.
        app.ops.cancel_all(job.kind);
    }
    progress.step("reopen");
    go.send_replace(true);
    while maps.join_next().await.is_some() {}
    result
}

async fn close_and_install(
    app: &App,
    progress: &Progress,
    go: &watch::Sender<bool>,
    maps: &mut JoinSet<()>,
    minutes: u32,
    backup: bool,
    job: Job,
) -> Result<bool> {
    let (tell, mut closed) = mpsc::unbounded_channel();
    let mut taken = HashSet::new();
    loop {
        progress.step("close_maps");
        let mut waiting = 0;
        for server in servers::list(app)? {
            if !taken.contains(&server.id) && running(app, &server.id).await? {
                taken.insert(server.id.clone());
                waiting += 1;
                let backup = backup.then_some(job.reason);
                maps.spawn(reopen(app.clone(), server.id, go.subscribe(), tell.clone(), minutes, backup, job));
            }
        }
        for _ in 0..waiting {
            closed.recv().await.unwrap_or_else(|| Err(Error::internal("a map was lost")))?;
        }
        let _files = app.game_lock.write().await;
        let mut late = false;
        for server in servers::list(app)? {
            if running(app, &server.id).await? {
                if taken.contains(&server.id) {
                    return Err(Error::conflict("servers_running", "Stop every server first"));
                }
                late = true;
            }
        }
        // Somebody started another map while the others were closing.
        if !late {
            return game::install(app, progress, job.validate).await;
        }
    }
}

/// The part of one map: close it, say so, wait for the files and open it.
async fn reopen(
    app: App,
    id: String,
    go: watch::Receiver<bool>,
    tell: mpsc::UnboundedSender<Result<()>>,
    minutes: u32,
    backup: Option<Reason>,
    job: Job,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let (owned, server, mut ready, say) = (app.clone(), id.clone(), go.clone(), tell.clone());
        let work = |progress: Progress| async move {
            let result = async {
                servers::warn(&owned, &server, job.why, minutes, &progress).await?;
                servers::pause(&owned, &server, &progress).await?;
                if let Some(reason) = backup {
                    backup::make(&owned, &server, reason, "", &progress).await?;
                }
                Ok(())
            }
            .await;
            let _ = say.send(result.clone());
            if !running(&owned, &server).await? {
                progress.step("wait_game");
                let _ = ready.wait_for(|go| *go).await;
                // Somebody may have closed it by force meanwhile.
                if servers::get(&owned, &server)?.desired {
                    servers::start_now(&owned, &server, &progress).await?;
                }
            }
            result
        };
        match ops::run(&app, job.kind, Some(&id), work).await {
            Err(error) if error.code == "busy" && !*go.borrow() && tokio::time::Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            Err(error) if error.code == "busy" => {
                let _ = tell.send(Err(error));
                return;
            }
            _ => return,
        }
    }
}

/// Whether this is a moment to update by itself.
pub fn is_time(settings: &Settings, at: i64) -> bool {
    let Some(from) = settings.hour else { return true };
    let zone = chrono_tz::Tz::from_str(&settings.timezone).unwrap_or(chrono_tz::UTC);
    let hour = DateTime::<Utc>::from_timestamp(at, 0).unwrap_or_default().with_timezone(&zone).hour();
    (hour + 24 - from) % 24 < WINDOW
}

/// Whether the files are due for a check. A few hours early is fine: it only
/// starts at the chosen hour, so the day does not move later each time.
pub fn verify_due(verify: Verify, last: Option<i64>, at: i64) -> bool {
    let days = match verify {
        Verify::Never => return false,
        Verify::Weekly => 7,
        Verify::Monthly => 30,
    };
    last.is_none_or(|last| at - last >= days * DAY - i64::from(WINDOW + 1) * 3600)
}

fn tried_lately(tried: Option<&str>, build: &str, at: i64) -> bool {
    tried
        .and_then(|text| text.split_once(' '))
        .is_some_and(|(other, when)| other == build && at - when.parse().unwrap_or(0) < TRY_AGAIN)
}

pub async fn turn(app: &App) -> Result<()> {
    if !game::installed(app) || app.ops.busy(None) {
        return Ok(());
    }
    let checked = app.db.setting("game.checked_at")?.and_then(|at| at.parse().ok()).unwrap_or(0);
    if now() - checked >= CHECK_EVERY {
        check(app).await?;
    }
    let (Some(latest), Some(build)) = (app.db.setting("game.latest")?, game::build(app)) else { return Ok(()) };
    let settings = settings(app)?;
    let tried = app.db.setting("game.tried")?;
    if settings.auto && latest != build && is_time(&settings, now()) && !tried_lately(tried.as_deref(), &latest, now())
    {
        tracing::info!("updating the game from build {build} to {latest}");
        start(app, settings.minutes)?;
        return Ok(());
    }
    // With a version waiting, checking would install it: that is for the
    // updates to decide.
    let number = |key: &str| app.db.setting(key).map(|value| value.and_then(|at| at.parse::<i64>().ok()));
    let (verified, tried) = (number("game.verified_at")?, number("game.verify_tried")?.unwrap_or(0));
    if latest == build
        && verify_due(settings.verify, verified, now())
        && is_time(&settings, now())
        && now() - tried >= TRY_AGAIN
    {
        tracing::info!("checking the files of the game");
        start_verify(app, settings.minutes)?;
    }
    Ok(())
}

pub async fn run(app: App) {
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        if let Err(error) = turn(&app).await {
            tracing::warn!("looking for updates: {error}");
            // Steam or Podman are down: no need to insist every minute.
            tokio::time::sleep(Duration::from_secs(600)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_updates_respect_the_hour() {
        let at = |text: &str| DateTime::parse_from_rfc3339(text).unwrap().timestamp();
        let mut settings = Settings { hour: Some(23), timezone: "Europe/Madrid".into(), ..Default::default() };
        // 23:30 and 01:30 in Madrid in winter; 02:30 is late.
        assert!(is_time(&settings, at("2027-01-10T22:30:00Z")) && is_time(&settings, at("2027-01-11T00:30:00Z")));
        assert!(!is_time(&settings, at("2027-01-11T01:30:00Z")) && !is_time(&settings, at("2027-01-10T21:30:00Z")));
        settings.hour = None;
        assert!(is_time(&settings, 0));
        assert!(tried_lately(Some("12 1000"), "12", 2000));
        assert!(!tried_lately(Some("12 1000"), "13", 2000) && !tried_lately(Some("12 1000"), "12", 100_000));
    }

    #[test]
    fn files_are_checked_as_often_as_chosen() {
        let week = 7 * DAY;
        assert!(!verify_due(Verify::Never, None, week));
        assert!(verify_due(Verify::Weekly, None, 0));
        assert!(!verify_due(Verify::Weekly, Some(0), week - DAY));
        // The same day of the next week, even if the last one ended late.
        assert!(verify_due(Verify::Weekly, Some(3600), week));
        assert!(!verify_due(Verify::Monthly, Some(0), week * 2));
        assert!(verify_due(Verify::Monthly, Some(0), 30 * DAY));
    }
}
