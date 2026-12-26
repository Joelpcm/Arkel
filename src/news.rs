//! New versions of the panel itself.
//!
//! The panel does not look for them: in its container it has neither the source
//! nor the access of whoever installed it. `scripts/news.sh` runs in the
//! machine once a day and hands over the latest `CHANGELOG.md` with `arkel news`.

use crate::{
    app::App,
    config::Config,
    error::{Error, Result},
    files, notify, panel_update,
};
use serde::Serialize;
use std::io::Read;

const FILE: &str = "news.md";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The last one somebody was told about.
const TOLD: &str = "news.told";
const MOST: u64 = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Version {
    pub version: String,
    pub es: Vec<String>,
    pub en: Vec<String>,
}

#[derive(Serialize)]
pub struct News {
    pub version: &'static str,
    /// Whether somebody looks for new versions in this machine.
    pub watched: bool,
    /// When it was last looked at.
    pub checked_at: Option<i64>,
    /// Folder of the source in the machine.
    pub source: Option<String>,
    /// Whether the panel can install them.
    pub updates: bool,
    /// The last thing it asked the machine for.
    pub update: Option<panel_update::State>,
    /// Newer than this one, the latest first.
    pub newer: Vec<Version>,
    /// This one and the ones before.
    pub older: Vec<Version>,
}

/// `1.10.0` as something that can be compared.
fn order(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

fn parse(text: &str) -> Vec<Version> {
    let mut versions: Vec<Version> = Vec::new();
    let mut english = false;
    for line in text.lines().map(str::trim_end) {
        if let Some(version) = line.strip_prefix("## ") {
            let version = version.split_whitespace().next().unwrap_or_default().to_owned();
            versions.push(Version { version, es: Vec::new(), en: Vec::new() });
        } else if let Some(language) = line.strip_prefix("### ") {
            english = language.trim() == "English";
        } else if let Some(last) = versions.last_mut() {
            let list = if english { &mut last.en } else { &mut last.es };
            if let Some(change) = line.strip_prefix("- ") {
                list.push(change.chars().take(500).collect());
            }
        }
    }
    versions.retain(|version| order(&version.version).is_some());
    versions.sort_by_key(|version| std::cmp::Reverse(order(&version.version)));
    versions
}

fn newer_than(text: &str, version: &str) -> Vec<Version> {
    parse(text).into_iter().take_while(|other| order(&other.version) > order(version)).collect()
}

/// Keep the changelog of the latest version.
pub fn receive(config: &Config, from: impl Read) -> Result<()> {
    let mut text = String::new();
    from.take(MOST).read_to_string(&mut text)?;
    if parse(&text).is_empty() {
        return Err(Error::invalid("bad_file", "That is not the changelog of Arkel"));
    }
    files::write(&config.data_dir.join(FILE), text.as_bytes())
}

pub fn read(app: &App) -> News {
    let file = std::fs::File::open(app.config.data_dir.join(FILE)).ok();
    let checked_at = file.as_ref().and_then(|file| {
        let modified = file.metadata().ok()?.modified().ok()?;
        Some(modified.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
    });
    let mut text = String::new();
    let watched = file.is_some_and(|file| file.take(MOST).read_to_string(&mut text).is_ok());
    News {
        version: VERSION,
        watched,
        checked_at,
        source: app.config.source_dir.clone(),
        updates: app.config.updates,
        update: panel_update::state(app).filter(|_| app.config.updates),
        newer: newer_than(&text, VERSION),
        older: parse(include_str!("../CHANGELOG.md"))
            .into_iter()
            .filter(|other| order(&other.version) <= order(VERSION))
            .collect(),
    }
}

pub fn latest(app: &App) -> Option<String> {
    read(app).newer.into_iter().next().map(|version| version.version)
}

/// Tell about each version once.
pub fn look(app: &App) -> Result<()> {
    let Some(version) = latest(app) else { return Ok(()) };
    if app.db.setting(TOLD)?.as_deref() != Some(&version) {
        app.db.set_setting(TOLD, Some(&version))?;
        notify::new_panel(app, &version);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# Novedades\n\n- nada\n\n## 0.10.0 (2027-01-02)\n\n### Español\n\n- Uno.\n- Dos.\n\n### English\n\n- One.\n\n## 0.2.0\n### Español\n- Tres.\n## siguiente\n- x\n";

    #[test]
    fn only_newer_versions_are_news() {
        let news = newer_than(TEXT, "0.1.9");
        assert_eq!(news.len(), 2);
        assert_eq!(
            (news[0].version.as_str(), &news[0].es[..], &news[0].en[..]),
            ("0.10.0", &["Uno.".into(), "Dos.".into()][..], &["One.".into()][..])
        );
        assert_eq!(news[1].version, "0.2.0");
        assert_eq!(newer_than(TEXT, "0.2.0").len(), 1);
        assert!(newer_than(TEXT, "0.10.0").is_empty() && newer_than(TEXT, "1.0.0").is_empty());
        assert!(newer_than("garbage \u{0}", "0.1.0").is_empty());
    }

    /// The one of this repository, that everybody else will read.
    #[test]
    fn the_changes_are_written_in_both_languages() {
        let all = parse(include_str!("../CHANGELOG.md"));
        assert!(all.iter().any(|version| version.version == VERSION), "{VERSION} is not in CHANGELOG.md");
        for version in all {
            assert!(!version.es.is_empty() && version.es.len() == version.en.len(), "{}", version.version);
        }
    }
}
