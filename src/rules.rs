//! Settings of the game that are lists, one line for each thing: engrams,
//! creatures, items, levels, supply crates and spawn areas.

use crate::{
    app::App,
    catalog::{Files, IniFile},
    error::{Error, Result},
    servers,
};
use std::collections::BTreeMap;

const KEYS: [&str; 20] = [
    "OverrideNamedEngramEntries",
    "EngramEntryAutoUnlocks",
    "OverridePlayerLevelEngramPoints",
    "LevelExperienceRampOverrides",
    "DinoSpawnWeightMultipliers",
    "NPCReplacements",
    "PreventDinoTameClassNames",
    "DinoClassDamageMultipliers",
    "DinoClassResistanceMultipliers",
    "TamedDinoClassDamageMultipliers",
    "TamedDinoClassResistanceMultipliers",
    "TamedDinoClassSpeedMultipliers",
    "TamedDinoClassStaminaMultipliers",
    "HarvestResourceItemAmountClassMultipliers",
    "ConfigOverrideItemMaxQuantity",
    "ConfigOverrideItemCraftingCosts",
    "ConfigOverrideSupplyCrateItems",
    "ConfigOverrideNPCSpawnEntriesContainer",
    "ConfigAddNPCSpawnEntriesContainer",
    "ConfigSubtractNPCSpawnEntriesContainer",
];
const MOST: usize = 5000;
const LONGEST: usize = 256 << 10;

/// The name of a list, however it is written.
pub fn known(key: &str) -> Option<&'static str> {
    KEYS.into_iter().find(|known| known.eq_ignore_ascii_case(key))
}

/// Lists by key. The ones that are empty do not appear.
pub type Rules = BTreeMap<String, Vec<String>>;

pub fn read(files: &Files) -> Rules {
    let section = IniFile::Game.section();
    KEYS.iter()
        .map(|key| (*key, files.game.all(section, key)))
        .filter(|(_, values)| !values.is_empty())
        .map(|(key, values)| (key.to_owned(), values.into_iter().map(str::to_owned).collect()))
        .collect()
}

/// Whether brackets and quotes match. What it means is up to the game.
fn sound(value: &str) -> bool {
    if value.trim().is_empty() || value.len() > LONGEST || value.contains(char::is_control) {
        return false;
    }
    let (mut depth, mut quoted) = (0_usize, false);
    for letter in value.chars() {
        match letter {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => match depth.checked_sub(1) {
                Some(less) => depth = less,
                None => return false,
            },
            _ => {}
        }
    }
    depth == 0 && !quoted
}

pub fn apply(files: &mut Files, changes: &Rules) -> Result<()> {
    for (key, values) in changes {
        if !KEYS.contains(&key.as_str()) {
            return Err(Error::invalid("unknown_setting", format!("Unknown setting: {key}")));
        }
        if values.len() > MOST || !values.iter().all(|value| sound(value)) {
            return Err(Error::invalid("bad_setting", format!("Invalid value for {key}")));
        }
        files.game.set_all(IniFile::Game.section(), key, values);
    }
    Ok(())
}

pub fn change(app: &App, id: &str, changes: &Rules) -> Result<Rules> {
    let server = servers::get(app, id)?;
    let mut files = servers::read_files(app, id)?;
    apply(&mut files, changes)?;
    let rules = read(&files);
    servers::write_enforced(app, &server, files)?;
    servers::announce(app, &server);
    Ok(rules)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_checked_and_written() {
        let mut files = Files::default();
        let change = |key: &str, value: &str| Rules::from([(key.to_owned(), vec![value.to_owned()])]);
        let good = r#"(FromClassName="A_C",ToClassName="(odd")"#;
        apply(&mut files, &change("NPCReplacements", good)).unwrap();
        assert_eq!(read(&files)["NPCReplacements"], [good]);
        assert!(files.game.render().contains("]\nNPCReplacements=("));
        for (key, value) in [
            ("ServerAdminPassword", "x"),
            ("NPCReplacements", ""),
            ("NPCReplacements", "(a"),
            ("NPCReplacements", "a)("),
            ("NPCReplacements", "(\"a)"),
            ("NPCReplacements", "(a)\nB=1"),
        ] {
            assert!(apply(&mut files, &change(key, value)).is_err(), "{value}");
        }
        apply(&mut files, &Rules::from([("NPCReplacements".into(), vec![])])).unwrap();
        assert!(read(&files).is_empty());
    }
}
