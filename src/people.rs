//! The characters and tribes the game saves: inside a backup, to bring back
//! only one, and on the server, for the commands that ask for their numbers.

use crate::{
    app::App,
    error::{Error, Result},
    files,
    players::check_id,
    servers::{self, Server},
};
use parking_lot::Mutex;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Characters are a few hundred KB.
pub const MAX_FILE: u64 = 64 << 20;
/// Files of characters and tribes read for one list.
const MAX_PEOPLE: usize = 5000;
/// Players seen by the panel added to the list.
const MAX_SEEN: i64 = 1000;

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

/// Where a property starts, after its name and type. Then come nine bytes:
/// the size of the value, its position and one byte of flags, or another
/// four bytes before the size, depending on the version of the game.
fn after(raw: &[u8], name: &str, kind: &str) -> Option<usize> {
    let mark: Vec<u8> = [name, kind]
        .iter()
        .flat_map(|word| {
            let length = (word.len() as u32 + 1).to_le_bytes();
            [length.as_slice(), word.as_bytes(), &[0]].concat()
        })
        .collect();
    Some(raw.windows(mark.len()).position(|part| part == mark)? + mark.len())
}

/// The value of a text property.
pub fn name_in(raw: &[u8], kind: Kind) -> Option<String> {
    text(raw.get(after(raw, kind.property(), "StrProperty")? + 9..)?)
}

/// The value of a number property of 4 or 8 bytes, when the size the file
/// gives is that one: otherwise it is not what it seems.
fn number_in(raw: &[u8], name: &str, kind: &str, size: usize) -> Option<u64> {
    let at = after(raw, name, kind)?;
    let wanted = (size as u32).to_le_bytes();
    if raw.get(at..at + 4)? != wanted && raw.get(at + 4..at + 8)? != wanted {
        return None;
    }
    let mut value = [0; 8];
    value.get_mut(..size)?.copy_from_slice(raw.get(at + 9..at + 9 + size)?);
    Some(u64::from_le_bytes(value)).filter(|number| *number > 0)
}

// ----------------------------------------------------------------- Roster

/// A character the game has saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Member {
    /// EOS id of the player, the name of the file.
    pub id: String,
    /// Of the character.
    pub name: Option<String>,
    /// What the commands that give or take something from a player ask for.
    /// The game shows it as the player's id.
    pub number: Option<u64>,
    pub tribe: Option<u64>,
    /// Their name in the game's list of players, when the panel has seen them.
    pub player: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Tribe {
    pub id: u64,
    pub name: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Roster {
    pub players: Vec<Member>,
    pub tribes: Vec<Tribe>,
}

#[derive(Clone)]
enum Read {
    Member(Member),
    Tribe(Tribe),
    Nothing,
}

fn read(kind: Kind, id: &str, raw: &[u8]) -> Read {
    match kind {
        Kind::Player if check_id(id).is_ok() => Read::Member(Member {
            id: id.to_owned(),
            name: name_in(raw, kind),
            number: number_in(raw, "PlayerDataID", "UInt64Property", 8),
            tribe: number_in(raw, "TribeID", "IntProperty", 4),
            player: None,
        }),
        Kind::Tribe => match id.parse() {
            Ok(number) if number > 0 => Read::Tribe(Tribe { id: number, name: name_in(raw, kind) }),
            _ => Read::Nothing,
        },
        Kind::Player => Read::Nothing,
    }
}

/// What each file said, while it does not change.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<PathBuf, (SystemTime, u64, Read)>>);

impl Cache {
    fn get(&self, entry: &std::fs::DirEntry) -> Option<Read> {
        let path = entry.path();
        let kind = Kind::of(&path)?;
        let id = path.file_stem()?.to_str()?.to_owned();
        // The game writes in this folder: no links, nothing too big.
        let meta = entry.metadata().ok().filter(|meta| meta.is_file() && meta.len() <= MAX_FILE)?;
        let (changed, size) = (meta.modified().ok()?, meta.len());
        if let Some((before, length, read)) = self.0.lock().get(&path)
            && (*before, *length) == (changed, size)
        {
            return Some(read.clone());
        }
        let read = read(kind, &id, &std::fs::read(&path).ok()?);
        let mut cache = self.0.lock();
        cache.retain(|path, _| path.exists());
        cache.insert(path, (changed, size, read.clone()));
        Some(read)
    }
}

/// Everyone the game has saved on a server, and those the panel has seen who
/// are not saved yet, by name. It reads files, so not from async code.
pub fn roster(app: &App, server: &str) -> Result<Roster> {
    let arks = app.config.data_dir.join(servers::folder(server)).join("saved/SavedArks");
    let mut roster = Roster::default();
    let Ok(maps) = std::fs::read_dir(&arks) else { return Ok(roster) };
    let (mut count, mut seen) = (0, HashSet::new());
    for map in maps.flatten() {
        if !map.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(map.path()) else { continue };
        for entry in entries.flatten() {
            if count >= MAX_PEOPLE {
                break;
            }
            count += 1;
            // Each map keeps its own files: once is enough.
            match app.roster.get(&entry) {
                Some(Read::Member(member)) if seen.insert(member.id.clone()) => roster.players.push(member),
                Some(Read::Tribe(tribe)) if seen.insert(tribe.id.to_string()) => roster.tribes.push(tribe),
                _ => {}
            }
        }
    }
    let seen: Vec<(String, String)> = app.db.with(|c| {
        let mut query =
            c.prepare("SELECT player_id, name FROM players WHERE server_id = ?1 ORDER BY last_at DESC LIMIT ?2")?;
        query.query_map(params![server, MAX_SEEN], |row| Ok((row.get(0)?, row.get(1)?)))?.collect()
    })?;
    for (id, name) in seen {
        match roster.players.iter_mut().find(|member| member.id == id) {
            Some(member) => member.player = Some(name),
            None => roster.players.push(Member { id, name: None, number: None, tribe: None, player: Some(name) }),
        }
    }
    let key = |name: Option<&String>| name.map_or("~".to_owned(), |name| name.to_lowercase());
    roster
        .players
        .sort_by_cached_key(|member| (key(member.player.as_ref().or(member.name.as_ref())), member.id.clone()));
    roster.tribes.sort_by_cached_key(|tribe| (key(tribe.name.as_ref()), tribe.id));
    Ok(roster)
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

    fn word(text: &str) -> Vec<u8> {
        [&(text.len() as u32 + 1).to_le_bytes(), text.as_bytes(), &[0]].concat()
    }

    fn property(name: &str, value: &[u8]) -> Vec<u8> {
        [b"junk".to_vec(), word(name), word("StrProperty"), vec![0; 9], value.to_vec(), b"more".to_vec()].concat()
    }

    /// With the size where the game puts it: first or after four bytes.
    fn number(name: &str, kind: &str, value: &[u8], newer: bool) -> Vec<u8> {
        let size = (value.len() as u32).to_le_bytes();
        let header = if newer { [&[0; 4][..], &size, &[0]].concat() } else { [&size[..], &[0; 4], &[0]].concat() };
        [word(name), word(kind), header, value.to_vec()].concat()
    }

    #[test]
    fn numbers_are_read_only_when_they_are_what_they_say() {
        for newer in [false, true] {
            let raw = [
                property("PlayerCharacterName", &[&5_u32.to_le_bytes()[..], b"Rex\xf1\0"].concat()),
                number("PlayerDataID", "UInt64Property", &123_456_789_u64.to_le_bytes(), newer),
                number("TribeID", "IntProperty", &1_234_567_u32.to_le_bytes(), newer),
            ]
            .concat();
            let id = "0002fa4e000000000000000000000001";
            let Read::Member(member) = read(Kind::Player, id, &raw) else { panic!("not read") };
            assert_eq!(member.name.as_deref(), Some("Rexñ"));
            assert_eq!((member.number, member.tribe), (Some(123_456_789), Some(1_234_567)));
        }
        // A size that does not match, a value cut short or zero.
        let wrong = number("TribeID", "IntProperty", &7_u64.to_le_bytes(), false);
        assert_eq!(number_in(&wrong, "TribeID", "IntProperty", 4), None);
        let short = number("TribeID", "IntProperty", &7_u32.to_le_bytes(), false);
        assert_eq!(number_in(&short[..short.len() - 1], "TribeID", "IntProperty", 4), None);
        let zero = number("TribeID", "IntProperty", &0_u32.to_le_bytes(), true);
        assert_eq!(number_in(&zero, "TribeID", "IntProperty", 4), None);
        assert!(matches!(read(Kind::Player, "../../x", &short), Read::Nothing));
        assert!(matches!(read(Kind::Tribe, "x12", &short), Read::Nothing));
        let Read::Tribe(tribe) = read(Kind::Tribe, "12", &property("TribeName", b"\x04\0\0\0Los\0")) else {
            panic!("not read")
        };
        assert_eq!(tribe, Tribe { id: 12, name: Some("Los".into()) });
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
