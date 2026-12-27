//! Who has played, and the lists of banned, allowed and admin players.

use crate::{
    app::App,
    db::now,
    error::{Error, Result},
    files,
    live::Phase,
    rcon::Player,
    servers::{self, Server},
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    time::Duration,
};

/// The files of the game's program folder that a map writes to. That folder is
/// shared and read-only, so each server gets its own copy of these.
pub const GAME_FILES: [&str; 2] = ["BanList.txt", "PlayersJoinNoCheckList.txt"];
/// Seen again within this time, it is the same visit.
const SAME_VISIT: i64 = 180;
pub const DAY: i64 = 86_400;
/// The game writes its files right after answering.
const WRITTEN: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum List {
    Banned,
    /// Can join a full server, and are the only ones who can join with
    /// `-exclusivejoin`.
    Allowed,
    /// Can use admin commands without the password.
    Admins,
}

impl List {
    fn path(self, app: &App, server: &str) -> PathBuf {
        let folder = app.config.data_dir.join(servers::folder(server));
        match self {
            Self::Banned => folder.join("lists").join(GAME_FILES[0]),
            Self::Allowed => folder.join("lists").join(GAME_FILES[1]),
            Self::Admins => folder.join("saved/AllowedCheaterAccountIDs.txt"),
        }
    }

    /// The game reads the list of admins only when it starts.
    fn command(self, on: bool) -> Option<&'static str> {
        match (self, on) {
            (Self::Banned, true) => Some("BanPlayer"),
            (Self::Banned, false) => Some("UnbanPlayer"),
            (Self::Allowed, true) => Some("AllowPlayerToJoinNoCheck"),
            (Self::Allowed, false) => Some("DisallowPlayerToJoinNoCheck"),
            (Self::Admins, _) => None,
        }
    }

    fn line(self, player: &str) -> String {
        match self {
            // Identifier, name and an unused number, as the game writes it.
            Self::Banned => format!("{player},{player},0"),
            Self::Allowed | Self::Admins => player.to_owned(),
        }
    }
}

pub fn check_id(player: &str) -> Result<()> {
    let ok = player.len() == 32 && player.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if ok { Ok(()) } else { Err(Error::invalid("bad_player", "A player id has 32 characters, 0 to 9 and a to f")) }
}

fn read(app: &App, server: &str, list: List) -> Result<Vec<String>> {
    let path = list.path(app, server);
    // The game can write in this folder: do not follow what it leaves there.
    if std::fs::symlink_metadata(&path).is_ok_and(|meta| !meta.is_file() || meta.len() > 1 << 20) {
        return Err(Error::internal(format!("{} is not a normal file", path.display())));
    }
    let raw = match std::fs::read(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut seen = HashSet::new();
    Ok(String::from_utf8_lossy(&raw)
        .lines()
        .filter_map(|line| line.trim_start_matches('\u{feff}').split(',').next())
        .map(|id| id.trim().to_lowercase())
        .filter(|id| check_id(id).is_ok() && seen.insert(id.clone()))
        .collect())
}

/// Write over the same file: a running map has this very one mounted.
fn write(app: &App, server: &str, list: List, players: &[String]) -> Result<()> {
    use std::{
        io::Write,
        os::unix::fs::{MetadataExt, OpenOptionsExt},
    };
    let path = list.path(app, server);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let text: String = players.iter().map(|player| list.line(player) + "\r\n").collect();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o644)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(&path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(Error::internal(format!("{} is not a normal file", path.display())));
    }
    file.set_len(0)?;
    file.write_all(text.as_bytes())?;
    files::own(app, &path)
}

/// Give a server the lists of another one.
pub fn copy(app: &App, from: &str, to: &str) -> Result<()> {
    for list in [List::Banned, List::Allowed, List::Admins] {
        let players = read(app, from, list)?;
        if !players.is_empty() {
            write(app, to, list, &players)?;
        }
    }
    Ok(())
}

/// Make sure the files exist before mounting them.
pub fn prepare(app: &App, server: &str) -> Result<()> {
    for list in [List::Banned, List::Allowed] {
        if !files::exists(&list.path(app, server)) {
            write(app, server, list, &[])?;
        }
    }
    for name in GAME_FILES {
        let point = app.config.data_dir.join("server/ShooterGame/Binaries/Win64").join(name);
        if !files::exists(&point) {
            std::fs::write(&point, "")?;
            files::own(app, &point)?;
        }
    }
    Ok(())
}

/// Text that changes when the running map does not have the current admins.
pub fn at_start(app: &App, server: &str) -> Result<String> {
    Ok(read(app, server, List::Admins)?.join(","))
}

pub async fn set(app: &App, server: &Server, list: List, player: &str, on: bool) -> Result<()> {
    check_id(player)?;
    let id = &server.id;
    let running = app.engine.inspect_server(id).await?.is_some_and(|state| state.running);
    if let Some(command) = list.command(on).filter(|_| running) {
        if app.live.with(id, |live| live.phase != Phase::Running) {
            return Err(Error::conflict("not_ready", "The server is not accepting players yet"));
        }
        servers::command(app, id, &format!("{command} {player}")).await?;
        let limit = tokio::time::Instant::now() + WRITTEN;
        while tokio::time::Instant::now() < limit {
            if read(app, id, list)?.iter().any(|other| other == player) == on {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        // A map started by an older version of the panel cannot write it.
    }
    let mut players = read(app, id, list)?;
    players.retain(|other| other != player);
    if on {
        players.push(player.to_owned());
    }
    write(app, id, list, &players)?;
    servers::announce(app, server);
    Ok(())
}

#[derive(Serialize)]
pub struct Known {
    pub id: String,
    pub name: String,
    pub first_at: i64,
    pub last_at: i64,
    /// Seconds played.
    pub played: i64,
    pub visits: i64,
}

#[derive(Serialize)]
pub struct Players {
    pub known: Vec<Known>,
    pub banned: Vec<String>,
    pub allowed: Vec<String>,
    pub admins: Vec<String>,
    /// Names of the ones in the lists, when they have played in some server.
    pub names: BTreeMap<String, String>,
}

pub fn all(app: &App, server: &str) -> Result<Players> {
    let known = app.db.with(|c| {
        let mut query = c.prepare(
            "SELECT player_id, name, first_at, last_at, played, visits FROM players
             WHERE server_id = ?1 ORDER BY last_at DESC LIMIT 1000",
        )?;
        query
            .query_map([server], |row| {
                Ok(Known {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    first_at: row.get(2)?,
                    last_at: row.get(3)?,
                    played: row.get(4)?,
                    visits: row.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()
    })?;
    let [banned, allowed, admins] = [List::Banned, List::Allowed, List::Admins].map(|list| read(app, server, list));
    let (banned, allowed, admins) = (banned?, allowed?, admins?);
    let names = app.db.with(|c| {
        let mut query = c.prepare("SELECT name FROM players WHERE player_id = ?1 ORDER BY last_at DESC LIMIT 1")?;
        let mut names = BTreeMap::new();
        for id in banned.iter().chain(&allowed).chain(&admins) {
            if let Some(name) = query.query_map([id], |row| row.get(0))?.next() {
                names.insert(id.clone(), name?);
            }
        }
        Ok(names)
    })?;
    Ok(Players { known, banned, allowed, admins, names })
}

/// Note who is playing now.
pub fn seen(app: &App, server: &str, players: &[Player]) -> Result<()> {
    let at = now();
    app.db.with(|c| {
        for player in players {
            let last: Option<i64> = c
                .query_row(
                    "SELECT last_at FROM players WHERE server_id = ?1 AND player_id = ?2",
                    params![server, player.id],
                    |row| row.get(0),
                )
                .optional()?;
            // Time between two looks of the same visit.
            let same = last.is_some_and(|last| at - last <= SAME_VISIT);
            let played = last.filter(|_| same).map_or(0, |last| (at - last).max(0));
            c.execute(
                "INSERT INTO players (server_id, player_id, name, first_at, last_at, played, visits)
                 VALUES (?1, ?2, ?3, ?4, ?4, 0, 1)
                 ON CONFLICT(server_id, player_id) DO UPDATE SET
                    name = excluded.name,
                    played = played + ?5,
                    visits = visits + ?6,
                    last_at = ?4",
                params![server, player.id, player.name, at, played, i64::from(!same)],
            )?;
            if played > 0 {
                c.execute(
                    "INSERT INTO play (server_id, player_id, day, seconds) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(server_id, player_id, day) DO UPDATE SET seconds = seconds + ?4",
                    params![server, player.id, at / DAY, played],
                )?;
            }
        }
        Ok(())
    })
}
