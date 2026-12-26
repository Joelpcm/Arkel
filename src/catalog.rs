//! What the panel knows about the game: official maps and common settings.

use crate::{
    error::{Error, Result},
    ini::Ini,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Serialize)]
pub struct Map {
    /// Name the game uses, without the `_WP` suffix.
    pub id: &'static str,
    pub name: &'static str,
}

const fn map(id: &'static str, name: &'static str) -> Map {
    Map { id, name }
}

/// Maps included in the dedicated server files.
pub const MAPS: &[Map] = &[
    map("TheIsland", "The Island"),
    map("ScorchedEarth", "Scorched Earth"),
    map("TheCenter", "The Center"),
    map("Aberration", "Aberration"),
    map("Extinction", "Extinction"),
    map("Ragnarok", "Ragnarok"),
    map("Valguero", "Valguero"),
    map("Astraeos", "Astraeos"),
    map("LostColony", "Lost Colony"),
    map("Genesis", "Genesis"),
    map("Dragontopia", "Dragontopia"),
];

/// Name to read; the one of a mod is already the only one there is.
pub fn title(id: &str) -> &str {
    MAPS.iter().find(|map| map.id == id).map_or(id, |map| map.name)
}

/// The two configuration files of a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IniFile {
    /// `GameUserSettings.ini`
    User,
    /// `Game.ini`
    Game,
}

impl IniFile {
    pub const ALL: [Self; 2] = [Self::User, Self::Game];
    pub fn name(self) -> &'static str {
        match self {
            Self::User => "GameUserSettings.ini",
            Self::Game => "Game.ini",
        }
    }
    pub fn section(self) -> &'static str {
        match self {
            Self::User => "ServerSettings",
            Self::Game => "/script/shootergame.shootergamemode",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bool,
    Number,
    Text,
    /// Text of several lines, kept in one with `\n`.
    Lines,
}

#[derive(Serialize, Deserialize)]
pub struct Text {
    pub es: String,
    pub en: String,
}

#[derive(Serialize, Deserialize)]
pub struct Setting {
    pub key: String,
    pub category: String,
    pub kind: Kind,
    pub file: IniFile,
    /// When it is not the usual one of the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

// The file is part of the program and a test parses it.
pub static SETTINGS: LazyLock<Vec<Setting>> =
    LazyLock::new(|| serde_json::from_str(include_str!("catalog.json")).unwrap_or_default());

/// Numbers for each stat are arrays: `Prefix[0]` to `Prefix[11]`.
pub const STAT_PREFIXES: [&str; 7] = [
    "PerLevelStatsMultiplier_Player",
    "PerLevelStatsMultiplier_DinoTamed",
    "PerLevelStatsMultiplier_DinoTamed_Add",
    "PerLevelStatsMultiplier_DinoTamed_Affinity",
    "PerLevelStatsMultiplier_DinoWild",
    "PlayerBaseStatMultipliers",
    "ItemStatClamps",
];
pub const STATS: usize = 12;

fn is_stat(key: &str) -> bool {
    key.strip_suffix(']').and_then(|key| key.split_once('[')).is_some_and(|(prefix, index)| {
        STAT_PREFIXES.contains(&prefix) && index.parse::<usize>().is_ok_and(|index| index < STATS)
    })
}

impl Setting {
    fn section(&self) -> &str {
        self.section.as_deref().unwrap_or(self.file.section())
    }
}

/// File, section and type of a key.
fn describe(key: &str) -> Option<(IniFile, &'static str, Kind)> {
    if is_stat(key) {
        return Some((IniFile::Game, IniFile::Game.section(), Kind::Number));
    }
    SETTINGS.iter().find(|setting| setting.key == key).map(|setting| (setting.file, setting.section(), setting.kind))
}

/// The pair of files being edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Files {
    pub user: Ini,
    pub game: Ini,
}

impl Files {
    pub fn get(&self, file: IniFile) -> &Ini {
        match file {
            IniFile::User => &self.user,
            IniFile::Game => &self.game,
        }
    }
    pub fn get_mut(&mut self, file: IniFile) -> &mut Ini {
        match file {
            IniFile::User => &mut self.user,
            IniFile::Game => &mut self.game,
        }
    }

    /// Values present in the files, for every known setting.
    pub fn settings(&self) -> BTreeMap<String, String> {
        let stats = STAT_PREFIXES.iter().flat_map(|prefix| (0..STATS).map(move |index| format!("{prefix}[{index}]")));
        SETTINGS
            .iter()
            .map(|setting| (setting.file, setting.section(), setting.key.clone()))
            .chain(stats.map(|key| (IniFile::Game, IniFile::Game.section(), key)))
            .filter_map(|(file, section, key)| {
                let value = self.get(file).get(section, &key)?.to_owned();
                (!value.is_empty()).then_some((key, value))
            })
            .collect()
    }

    /// Apply changes; `None` or an empty text goes back to the game's default.
    pub fn apply(&mut self, changes: &BTreeMap<String, Option<String>>) -> Result<()> {
        for (key, value) in changes {
            let (file, section, kind) =
                describe(key).ok_or_else(|| Error::invalid("unknown_setting", format!("Unknown setting: {key}")))?;
            let value = value.as_deref().map(str::trim).filter(|value| !value.is_empty());
            let value = match (kind, value) {
                (_, None) => None,
                (Kind::Bool, Some(value)) if value.eq_ignore_ascii_case("true") => Some("True"),
                (Kind::Bool, Some(value)) if value.eq_ignore_ascii_case("false") => Some("False"),
                (Kind::Number, Some(value)) if value.parse::<f64>().is_ok_and(f64::is_finite) => Some(value),
                (Kind::Text | Kind::Lines, Some(value)) if value.len() <= 1000 && !value.contains(char::is_control) => {
                    Some(value)
                }
                _ => return Err(Error::invalid("bad_setting", format!("Invalid value for {key}"))),
            };
            self.get_mut(file).put(section, key, value);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_is_valid() {
        assert!(SETTINGS.len() > 150);
        let mut keys: Vec<_> = SETTINGS.iter().map(|setting| &setting.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), SETTINGS.len());
        assert!(SETTINGS.iter().all(|setting| !setting.label.es.is_empty() && !setting.label.en.is_empty()));
        assert!(SETTINGS.iter().all(|setting| setting.help.is_some()));
    }

    #[test]
    fn changes_are_checked_and_written_where_they_belong() {
        let mut files = Files::default();
        let change = |key: &str, value: Option<&str>| BTreeMap::from([(key.to_owned(), value.map(str::to_owned))]);
        files.apply(&change("XPMultiplier", Some("2.5"))).unwrap();
        files.apply(&change("PerLevelStatsMultiplier_Player[7]", Some("3"))).unwrap();
        files.apply(&change("ServerPVE", Some("true"))).unwrap();
        assert_eq!(files.user.get("ServerSettings", "ServerPVE"), Some("True"));
        assert_eq!(files.settings().len(), 3);
        for (key, value) in [
            ("ServerAdminPassword", "x"),
            ("PerLevelStatsMultiplier_Player[12]", "1"),
            ("XPMultiplier", "NaN"),
            ("ServerPVE", "yes"),
        ] {
            assert!(files.apply(&change(key, Some(value))).is_err(), "{key}");
        }
        files.apply(&change("XPMultiplier", None)).unwrap();
        assert_eq!(files.user.get("ServerSettings", "XPMultiplier"), None);
    }
}
