//! How much room is left, and what takes it.

use crate::{
    app::App,
    error::{Error, Result},
    files, game, notify, servers,
};
use serde::{Deserialize, Serialize};

const GB: u64 = 1 << 30;
/// With less than this no backup fits and soon the game cannot save.
const ALMOST_NOTHING: u64 = 3 * GB;
const SETTINGS: &str = "disk";
/// The last level somebody was told about.
const TOLD: &str = "disk.told";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    /// Give notice with less than these gigabytes.
    pub warn_gb: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { warn_gb: 10 }
    }
}

pub fn settings(app: &App) -> Result<Settings> {
    Ok(match app.db.setting(SETTINGS)? {
        Some(json) => serde_json::from_str(&json)?,
        None => Settings::default(),
    })
}

pub fn save(app: &App, settings: &Settings) -> Result<()> {
    if !(1..=100_000).contains(&settings.warn_gb) {
        return Err(Error::invalid("bad_setting", "That number is out of range"));
    }
    app.db.set_setting(SETTINGS, Some(&serde_json::to_string(settings)?))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    #[default]
    Fine,
    Low,
    Critical,
}

fn level_of(free: u64, warn: u64) -> Level {
    match free {
        free if free >= warn => Level::Fine,
        free if free >= ALMOST_NOTHING.min(warn / 2) => Level::Low,
        _ => Level::Critical,
    }
}

pub fn level(app: &App, free: u64) -> Level {
    level_of(free, u64::from(settings(app).unwrap_or_default().warn_gb) * GB)
}

/// Tells about it only once each time it gets worse.
pub struct Watch(Level);

impl Watch {
    pub fn new(app: &App) -> Self {
        let told = app.db.setting(TOLD).ok().flatten();
        Self(told.and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default())
    }

    /// What to say, if anything. It has to get clearly better to start again:
    /// around the limit it would be a notice every minute.
    fn step(&mut self, free: u64, warn: u64) -> Option<Level> {
        let now = level_of(free, warn);
        if now > self.0 {
            self.0 = now;
            return Some(now);
        }
        self.0 = self.0.min(level_of(free - free / 10, warn));
        None
    }

    pub fn look(&mut self, app: &App) -> Result<()> {
        let (before, free) = (self.0, game::disk_free(app));
        if let Some(level) = self.step(free, u64::from(settings(app)?.warn_gb) * GB) {
            tracing::warn!("{} MB left in the disk", free >> 20);
            notify::disk(app, level, free);
        }
        if self.0 != before {
            app.db.set_setting(TOLD, Some(&serde_json::to_string(&self.0)?))?;
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct Share {
    pub server: String,
    pub name: String,
    pub world: u64,
    pub mods: u64,
    pub backups: u64,
}

#[derive(Serialize)]
pub struct Usage {
    pub free: u64,
    pub total: u64,
    pub game: u64,
    pub servers: Vec<Share>,
    /// Everything else in the same disk, of the panel or not.
    pub other: u64,
}

/// Reads whole folders: not something to do all the time.
pub async fn usage(app: &App) -> Result<Usage> {
    let owned = app.clone();
    tokio::task::spawn_blocking(move || {
        let data = &owned.config.data_dir;
        let game = files::size(&data.join("server"));
        let servers: Vec<_> = servers::list(&owned)?
            .into_iter()
            .map(|server| {
                let home = data.join(servers::folder(&server.id));
                Share {
                    world: files::size(&home.join("saved")),
                    mods: files::size(&home.join("mods")),
                    backups: files::size(&data.join("backups").join(&server.id)),
                    name: server.config.name,
                    server: server.id,
                }
            })
            .collect();
        let known = game + servers.iter().map(|share| share.world + share.mods + share.backups).sum::<u64>();
        let (free, total, used) = game::disk(&owned);
        Ok(Usage { free, total, game, servers, other: used.saturating_sub(known) })
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_it_once_until_it_gets_better() {
        let mut watch = Watch(Level::Fine);
        let mut look = |tenths: u64| watch.step(tenths * GB / 10, 10 * GB);
        assert_eq!(look(100), None);
        assert_eq!(look(99), Some(Level::Low));
        // Going up and down around the limit is not news.
        assert_eq!([look(101), look(99), look(50)], [None; 3]);
        assert_eq!(look(29), Some(Level::Critical));
        assert_eq!([look(31), look(29)], [None; 2]);
        assert_eq!([look(120), look(98)], [None, Some(Level::Low)]);
        assert_eq!([look(120), look(10)], [None, Some(Level::Critical)]);
        // A low limit still has two levels.
        assert_eq!((level_of(GB * 3 / 4, GB), level_of(GB / 4, GB)), (Level::Low, Level::Critical));
    }
}
