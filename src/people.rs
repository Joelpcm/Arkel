//! The characters and tribes inside a backup, to bring back only one.

use crate::{
    app::App,
    error::{Error, Result},
    files,
    servers::{self, Server},
};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Characters are a few hundred KB.
pub const MAX_FILE: u64 = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Player,
    Tribe,
}

impl Kind {
    pub fn of(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "arkprofile" => Some(Self::Player),
            "arktribe" => Some(Self::Tribe),
            _ => None,
        }
    }

    /// The property of the file that holds the name.
    fn property(self) -> &'static str {
        match self {
            Self::Player => "PlayerCharacterName",
            Self::Tribe => "TribeName",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Wanted {
    pub kind: Kind,
    /// Name of the file, without the ending.
    pub id: String,
}

impl Wanted {
    pub fn is(&self, path: &Path) -> bool {
        Kind::of(path) == Some(self.kind) && path.file_stem().is_some_and(|stem| stem == self.id.as_str())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Person {
    pub kind: Kind,
    pub id: String,
    /// Of the character or the tribe, when the file says it.
    pub name: Option<String>,
    /// Name of the player, when the panel has seen them.
    pub player: Option<String>,
    /// Whether the server has it now.
    pub here: bool,
}

/// A text of Unreal: its length, the text and a zero. A negative length means
/// two bytes per character.
fn text(raw: &[u8]) -> Option<String> {
    let length = i32::from_le_bytes(raw.get(..4)?.try_into().ok()?);
    let (count, wide) = (length.unsigned_abs() as usize, length < 0);
    if !(2..=200).contains(&count) {
        return None;
    }
    let body = raw.get(4..)?;
    let read = if wide {
        let units: Vec<u16> =
            body.get(..count * 2)?.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        let (zero, units) = units.split_last()?;
        String::from_utf16(units).ok().filter(|_| *zero == 0)?
    } else {
        let (zero, bytes) = body.get(..count)?.split_last()?;
        if *zero != 0 {
            return None;
        }
        bytes.iter().map(|byte| char::from(*byte)).collect()
    };
    let read = read.trim();
    (!read.is_empty() && !read.chars().any(char::is_control)).then(|| read.to_owned())
}

/// The value of a text property. After its name and type come its size, its
/// position and one byte of flags, in this or another order depending on the
/// version of the game, and then the text.
pub fn name_in(raw: &[u8], kind: Kind) -> Option<String> {
    let mark: Vec<u8> = [kind.property(), "StrProperty"]
        .iter()
        .flat_map(|word| {
            let length = (word.len() as u32 + 1).to_le_bytes();
            [length.as_slice(), word.as_bytes(), &[0]].concat()
        })
        .collect();
    let at = raw.windows(mark.len()).position(|part| part == mark)? + mark.len();
    text(raw.get(at + 9..)?)
}

/// What the panel knows about somebody found in a backup.
pub fn describe(app: &App, server: &Server, path: &Path, raw: &[u8]) -> Result<Option<Person>> {
    let Some(kind) = Kind::of(path) else { return Ok(None) };
    let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else { return Ok(None) };
    let player = match kind {
        Kind::Tribe => None,
        Kind::Player => app.db.with(|c| {
            c.query_row("SELECT name FROM players WHERE player_id = ?1 ORDER BY last_at DESC LIMIT 1", [id], |row| {
                row.get(0)
            })
            .optional()
        })?,
    };
    let saved = app.config.data_dir.join(servers::folder(&server.id)).join("saved");
    let here = files::exists(&saved.join(path));
    Ok(Some(Person { kind, id: id.to_owned(), name: name_in(raw, kind), player, here }))
}

/// The only file to take out of the archive.
pub fn single(written: Vec<PathBuf>) -> Result<PathBuf> {
    match <[PathBuf; 1]>::try_from(written) {
        Ok([path]) => Ok(path),
        Err(_) => Err(Error::not_found("Player or tribe")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn property(name: &str, value: &[u8]) -> Vec<u8> {
        let word = |text: &str| [&(text.len() as u32 + 1).to_le_bytes(), text.as_bytes(), &[0]].concat();
        [b"junk".to_vec(), word(name), word("StrProperty"), vec![0; 9], value.to_vec(), b"more".to_vec()].concat()
    }

    #[test]
    fn names_are_read_and_nothing_strange_breaks_it() {
        let narrow = [&5_u32.to_le_bytes()[..], b"Rex\xf1\0"].concat();
        assert_eq!(name_in(&property("PlayerCharacterName", &narrow), Kind::Player).as_deref(), Some("Rexñ"));
        let wide: Vec<u8> = "Los ñús 龍\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let wide = [&(-10_i32).to_le_bytes()[..], &wide].concat();
        assert_eq!(name_in(&property("TribeName", &wide), Kind::Tribe).as_deref(), Some("Los ñús 龍"));
        for broken in [&b""[..], &[255; 3], &[255; 12], &5_u32.to_le_bytes(), &i32::MIN.to_le_bytes()] {
            let raw = property("TribeName", broken);
            assert_eq!(name_in(&raw[..raw.len() - 4], Kind::Tribe), None);
        }
        assert_eq!(name_in(&property("TribeName", &narrow), Kind::Player), None);
        assert!(Wanted { kind: Kind::Tribe, id: "12".into() }.is(Path::new("SavedArks/A/12.arktribe")));
        assert!(!Wanted { kind: Kind::Tribe, id: "12".into() }.is(Path::new("SavedArks/A/12.arkprofile")));
    }
}
