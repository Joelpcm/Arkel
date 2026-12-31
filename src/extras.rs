//! Options of the game that have no place in the forms: those the panel does
//! not know, written by hand in the usual section of each file.

use crate::{
    app::App,
    catalog::{self, Files, IniFile},
    error::{Error, Result},
    rules, servers,
};
use serde::{Deserialize, Serialize};

/// Changes in one go.
const MOST: usize = 100;
const LONGEST: usize = 1000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extra {
    pub file: IniFile,
    pub key: String,
    /// `None` takes the line away.
    pub value: Option<String>,
}

/// Whether it is changed somewhere else in the panel.
fn has_place(key: &str) -> bool {
    catalog::known(key) || rules::known(key).is_some() || servers::is_reserved(key)
}

/// Repeated keys are lists: they stay for the editor of files.
pub fn read(files: &Files) -> Vec<Extra> {
    let mut extras = Vec::new();
    for file in IniFile::ALL {
        let ini = files.get(file);
        for (section, key, value) in ini.entries() {
            let mine = section.eq_ignore_ascii_case(file.section());
            if mine && !has_place(key) && ini.all(section, key).len() == 1 {
                extras.push(Extra { file, key: key.to_owned(), value: Some(value.to_owned()) });
            }
        }
    }
    extras
}

pub fn apply(files: &mut Files, changes: &[Extra]) -> Result<()> {
    if changes.len() > MOST {
        return Err(Error::invalid("too_many", "Too many changes at once"));
    }
    for Extra { file, key, value } in changes {
        let sound = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '[' | ']' | '.');
        if key.is_empty()
            || key.len() > 100
            || !key.starts_with(|c: char| c.is_ascii_alphabetic())
            || !key.chars().all(sound)
        {
            return Err(Error::invalid("bad_option", format!("Not the name of an option: {key}")));
        }
        if has_place(key) {
            return Err(Error::invalid("known_option", format!("{key} is changed somewhere else in the panel")));
        }
        let value = value.as_deref().map(str::trim).filter(|value| !value.is_empty());
        if value.is_some_and(|value| value.len() > LONGEST || value.contains(char::is_control)) {
            return Err(Error::invalid("bad_setting", format!("Invalid value for {key}")));
        }
        let ini = files.get_mut(*file);
        if ini.all(file.section(), key).len() > 1 {
            return Err(Error::invalid("repeated_option", format!("{key} is several times in the file")));
        }
        ini.put(file.section(), key, value);
    }
    Ok(())
}

pub fn change(app: &App, id: &str, changes: &[Extra]) -> Result<Vec<Extra>> {
    let server = servers::get(app, id)?;
    let mut files = servers::read_files(app, id)?;
    apply(&mut files, changes)?;
    let extras = read(&files);
    servers::write_enforced(app, &server, files)?;
    servers::announce(app, &server);
    Ok(extras)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ini::Ini;

    fn extra(file: IniFile, key: &str, value: Option<&str>) -> Extra {
        Extra { file, key: key.into(), value: value.map(str::to_owned) }
    }

    #[test]
    fn only_what_has_no_place_shows() {
        let files = Files {
            user: Ini::parse(
                "[ServerSettings]\nxpmultiplier=2\nServerAdminPassword=x\nRCONPort=1\nNewThing=5\nTwice=1\nTwice=2\n[Other]\nMine=1\n",
            ),
            game: Ini::parse(
                "[/Script/ShooterGame.ShooterGameMode]\nPerLevelStatsMultiplier_Player[0]=2\nnpcreplacements=()\nbNew=True\n",
            ),
        };
        assert_eq!(
            read(&files),
            [extra(IniFile::User, "NewThing", Some("5")), extra(IniFile::Game, "bNew", Some("True"))]
        );
    }

    #[test]
    fn changes_are_checked() {
        let mut files = Files { user: Ini::parse("[ServerSettings]\nTwice=1\nTwice=2\n"), ..Files::default() };
        for (key, value, code) in [
            ("XPmultiplier", "1", "known_option"),
            ("serverpassword", "x", "known_option"),
            ("RCONEnabled", "False", "known_option"),
            ("NPCReplacements", "()", "known_option"),
            ("a b", "1", "bad_option"),
            ("[Other]", "1", "bad_option"),
            ("", "1", "bad_option"),
            ("New", "1\n[Other]", "bad_setting"),
            ("Twice", "3", "repeated_option"),
        ] {
            let error = apply(&mut files, &[extra(IniFile::User, key, Some(value))]).unwrap_err();
            assert_eq!(error.code, code, "{key}");
        }
        apply(&mut files, &[extra(IniFile::User, "New", Some(" a=b "))]).unwrap();
        assert_eq!(files.user.get("ServerSettings", "New"), Some("a=b"));
        apply(&mut files, &[extra(IniFile::User, "New", None)]).unwrap();
        assert_eq!(files.user.get("ServerSettings", "New"), None);
    }
}
