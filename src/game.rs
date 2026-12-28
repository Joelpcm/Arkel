//! The shared installation of the game and its runtime image.

use crate::{
    app::App,
    db::now,
    disk::{self, Level},
    engine::Mount,
    error::{Error, Result},
    files,
    live::Event,
    news,
    ops::{self, Operation, Progress},
    servers,
};
use serde::Serialize;
use tokio::sync::OwnedRwLockReadGuard;

/// Folders of the installation where each server mounts its own.
pub const MOUNT_POINTS: [&str; 2] = ["ShooterGame/Saved", "ShooterGame/Binaries/Win64/ShooterGame"];
const EXECUTABLE: &str = "ShooterGame/Binaries/Win64/ArkAscendedServer.exe";

#[derive(Clone, Debug, Serialize)]
pub struct Game {
    pub installed: bool,
    pub build: Option<String>,
    /// Newest build seen on Steam.
    pub latest: Option<String>,
    pub checked_at: Option<i64>,
    /// When every file was last checked, or downloaded from scratch.
    pub verified_at: Option<i64>,
    pub engine: Option<String>,
    pub disk_free: u64,
    pub disk: Level,
    pub memory_total: u64,
    pub memory_free: u64,
    /// Cores the maps can use.
    pub cpus: usize,
    /// A newer version of the panel itself.
    pub panel: Option<String>,
}

fn manifest(app: &App) -> Option<String> {
    std::fs::read_to_string(app.config.data_dir.join("server/steamapps/appmanifest_2430930.acf")).ok()
}

fn quoted(text: &str, key: &str) -> Option<String> {
    let mut parts = text.split('"').skip(1).step_by(2);
    parts.find(|part| *part == key)?;
    parts.next().map(str::to_owned)
}

pub fn build(app: &App) -> Option<String> {
    quoted(&manifest(app)?, "buildid")
}

/// Installed completely: SteamCMD's flags are 4 when nothing is pending.
pub fn installed(app: &App) -> bool {
    files::exists(&app.config.data_dir.join("server").join(EXECUTABLE))
        && manifest(app).and_then(|text| quoted(&text, "StateFlags")).as_deref() == Some("4")
}

fn memory() -> (u64, u64) {
    let text = std::fs::read_to_string("/run/host/meminfo") // see deploy/compose.yaml
        .or_else(|_| std::fs::read_to_string("/proc/meminfo"))
        .unwrap_or_default();
    let read = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name)?.trim().trim_end_matches(" kB").parse::<u64>().ok())
            .unwrap_or(0)
            * 1024
    };
    (read("MemTotal:"), read("MemAvailable:"))
}

/// Free for the panel, size and in use, of the disk with the data.
pub fn disk(app: &App) -> (u64, u64, u64) {
    rustix::fs::statvfs(&app.config.data_dir).map_or((0, 0, 0), |stats| {
        let size = |blocks| blocks * stats.f_frsize;
        (size(stats.f_bavail), size(stats.f_blocks), size(stats.f_blocks - stats.f_bfree))
    })
}

pub fn disk_free(app: &App) -> u64 {
    disk(app).0
}

pub async fn status(app: &App) -> Result<Game> {
    let (memory_total, memory_free) = memory();
    // Inside an LXC container the free figure leaves out the maps.
    let maps = servers::list(app)?.iter().filter_map(|server| servers::view(app, server).memory).sum();
    let memory_free = memory_free.min(memory_total.saturating_sub(maps));
    let disk_free = disk_free(app);
    Ok(Game {
        installed: installed(app),
        build: build(app),
        latest: app.db.setting("game.latest")?,
        checked_at: app.db.setting("game.checked_at")?.and_then(|at| at.parse().ok()),
        verified_at: app.db.setting("game.verified_at")?.and_then(|at| at.parse().ok()),
        engine: app.engine.ping().await.ok(),
        disk_free,
        disk: disk::level(app, disk_free),
        memory_total,
        memory_free,
        cpus: std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
        panel: news::latest(app),
    })
}

pub async fn announce(app: &App) {
    if let Ok(game) = status(app).await {
        app.live.send(Event::Game(game));
    }
}

/// Percentage in SteamCMD's "Update state (0x61) downloading, progress: 13.58 (…".
fn percent(line: &str) -> Option<(bool, f64)> {
    let (state, rest) = line.split_once("progress: ")?;
    let value = rest.split([' ', '(']).next()?.parse().ok()?;
    Some((state.contains("download"), value))
}

/// Download the runtime image if it is missing.
pub async fn ensure_image(app: &App, progress: &Progress) -> Result<()> {
    if !app.engine.has_image().await? {
        progress.step("image");
        app.engine.pull_image(&|_| {}).await?;
    }
    Ok(())
}

/// Whether SteamCMD downloads something, as in "downloading, progress: 3.2 (12 / 345)".
fn downloads(line: &str) -> bool {
    let total = line.rsplit_once('/').and_then(|(_, rest)| rest.split(')').next()?.trim().parse::<u64>().ok());
    line.contains("download") && total.is_some_and(|total| total > 0)
}

/// Install or update. The caller holds the write side of `app.game_lock`.
/// Says whether something was downloaded: with `validate` and the same
/// version, that some files were wrong.
pub async fn install(app: &App, progress: &Progress, validate: bool) -> Result<bool> {
    ensure_image(app, progress).await?;
    let fresh = !installed(app);
    if fresh && disk_free(app) < app.config.install_space {
        return Err(Error::conflict("no_space", "At least 20 GB of free disk space are needed to install the game"));
    }
    files::shared_dir(app, "server")?;
    progress.step("download");
    let mount = Mount { source: "server".into(), target: "/ark/server", read_only: false };
    let args: &[&str] = if validate { &["install", "validate"] } else { &["install"] };
    let (mut last, mut errors, mut downloaded) = ((true, -1), Vec::new(), false);
    let before = build(app);
    let mut line = |text: &str| {
        downloaded |= downloads(text);
        if let Some((downloading, value)) = percent(text) {
            // SteamCMD prints several lines per second; whole numbers are enough.
            if last != (downloading, value as i64) {
                if last.0 != downloading {
                    progress.step(if downloading { "download" } else { "verify" });
                }
                last = (downloading, value as i64);
                progress.percent(value);
            }
        } else if text.to_lowercase().contains("error") {
            errors.push(text.to_owned());
        }
    };
    let code = app.engine.job("install", args, &[mount], &mut line).await?;
    if code != 0 || !installed(app) {
        let detail = errors.pop().unwrap_or_else(|| format!("exit code {code}"));
        return Err(Error::engine(format!("SteamCMD could not install the game: {detail}")));
    }
    // The installation is mounted read-only, so these must exist beforehand.
    for path in ["ShooterGame/Binaries/Win64", "ShooterGame"].iter().chain(&MOUNT_POINTS) {
        files::shared_dir(app, format!("server/{path}"))?;
    }
    if validate || fresh {
        app.db.set_setting("game.verified_at", Some(&now().to_string()))?;
    }
    announce(app).await;
    Ok(downloaded && before == build(app))
}

/// Make sure the game is there, waiting for whoever is installing it. While
/// the guard lives nobody can change the files.
pub async fn ensure(app: &App, progress: &Progress) -> Result<OwnedRwLockReadGuard<()>> {
    loop {
        if let Ok(guard) = app.game_lock.clone().try_read_owned()
            && installed(app)
        {
            return Ok(guard);
        }
        progress.step("wait_game");
        let _guard = app.game_lock.write().await;
        if !installed(app) {
            install(app, progress, false).await?;
        }
    }
}

/// Install without creating a server, or repair the files.
pub fn start_install(app: &App) -> Result<Operation> {
    let owned = app.clone();
    ops::start(app, "install", None, |progress| async move {
        let guard = owned.game_lock.write().await;
        for server in crate::servers::list(&owned)? {
            if owned.engine.inspect_server(&server.id).await?.is_some_and(|state| state.running) {
                return Err(Error::conflict("servers_running", "Stop every server first"));
            }
        }
        let result = install(&owned, &progress, true).await.map(drop);
        drop(guard);
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steamcmd_output() {
        assert_eq!(percent(" Update state (0x61) downloading, progress: 13.58 (1 / 9)"), Some((true, 13.58)));
        assert_eq!(percent(" Update state (0x5) verifying install, progress: 7.10 (1 / 9)"), Some((false, 7.10)));
        assert_eq!(percent("Success! App '2430930' fully installed."), None);
        assert!(downloads(" Update state (0x61) downloading, progress: 13.58 (1 / 9)"));
        assert!(!downloads(" Update state (0x61) downloading, progress: 0.00 (0 / 0)"));
        assert!(!downloads(" Update state (0x5) verifying install, progress: 7.10 (1 / 9)"));
        let text =
            "\"AppState\"\n{\n\t\"appid\"\t\t\"2430930\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"buildid\"\t\t\"276\"\n}";
        assert_eq!(quoted(text, "buildid").as_deref(), Some("276"));
        assert_eq!(quoted(text, "StateFlags").as_deref(), Some("4"));
        assert_eq!(quoted(text, "nothing"), None);
    }
}
