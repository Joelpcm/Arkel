//! Servers: one map each, with its configuration and life cycle.

use crate::{
    app::App,
    backup,
    catalog::{self, Files, IniFile},
    changes, clusters, crypto,
    db::now,
    engine::{Mount, ServerSpec},
    error::{Error, Result},
    events, features, files, game,
    ini::{self, Ini},
    live::{Event, Failure, Phase},
    mods,
    ops::{self, Operation, Progress},
    players,
    rcon::{self, Player},
    tasks, versions, way, welcome,
};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    time::Duration,
};

pub const FIRST_GAME_PORT: u16 = 7777;
const FIRST_RCON_PORT: u16 = 27020;
/// Saving a big world and closing can take minutes.
const STOP_GRACE: Duration = Duration::from_secs(300);
/// With less than this a world does not fit.
pub(crate) const NEARLY_FULL: u64 = 200 << 20;
const SETTINGS: &str = "ServerSettings";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub name: String,
    pub map: String,
    pub max_players: u16,
    pub game_port: u16,
    pub rcon_port: u16,
    /// 0 means no limit.
    #[serde(default)]
    pub memory_mb: u32,
    /// Hundredths of a core, as the use of the processor is shown: 150 is one
    /// core and a half. 0 means no limit.
    #[serde(default)]
    pub cpu_limit: u32,
    #[serde(default)]
    pub battleye: bool,
    /// Let consoles join, not only PC.
    #[serde(default = "yes")]
    pub crossplay: bool,
    /// Start when the machine starts, if it was running.
    #[serde(default = "yes")]
    pub auto_start: bool,
    /// Start again after a crash.
    #[serde(default = "yes")]
    pub auto_restart: bool,
    #[serde(default)]
    pub extra_args: Vec<String>,
    #[serde(default)]
    pub cluster: Option<String>,
    /// Mod the map comes from, when it is not an official one.
    #[serde(default)]
    pub map_mod: Option<u64>,
    /// Identifiers in load order.
    #[serde(default)]
    pub mods: Vec<u64>,
    /// Automatic backups to keep.
    #[serde(default = "ten")]
    pub keep_backups: u16,
    /// Language of what the panel writes in the game's chat.
    #[serde(default = "spanish")]
    pub language: String,
}

fn spanish() -> String {
    "es".into()
}

fn ten() -> u16 {
    10
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug)]
pub struct Server {
    pub id: String,
    pub config: Config,
    pub desired: bool,
    pub created_at: i64,
}

/// A server as the interface sees it.
#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub id: String,
    #[serde(flatten)]
    pub config: Config,
    pub created_at: i64,
    pub phase: Phase,
    pub started_at: Option<i64>,
    pub ready_at: Option<i64>,
    pub saved_at: Option<i64>,
    pub version: Option<String>,
    pub players: Vec<Player>,
    pub cpu: Option<f64>,
    pub memory: Option<u64>,
    pub fps: Option<u32>,
    /// The running map still uses an older configuration.
    pub needs_restart: bool,
    /// Names of the active events.
    pub events: Vec<String>,
    pub failure: Option<Failure>,
}

#[derive(Deserialize)]
pub struct New {
    pub name: String,
    pub map: String,
    pub max_players: u16,
    #[serde(default)]
    pub admin_password: String,
    #[serde(default)]
    pub join_password: String,
    #[serde(default)]
    pub game_port: Option<u16>,
    #[serde(default)]
    pub memory_mb: u32,
    #[serde(default)]
    pub cpu_limit: u32,
    #[serde(default)]
    pub battleye: bool,
    #[serde(default = "yes")]
    pub crossplay: bool,
    #[serde(default = "yes")]
    pub auto_start: bool,
    #[serde(default = "yes")]
    pub auto_restart: bool,
    #[serde(default)]
    pub settings: BTreeMap<String, Option<String>>,
    #[serde(default = "spanish")]
    pub language: String,
    #[serde(default)]
    pub cluster: Option<String>,
    #[serde(default)]
    pub map_mod: Option<u64>,
}

/// Fields that can be changed later; missing ones stay as they are.
#[derive(Default, Deserialize)]
pub struct Change {
    pub name: Option<String>,
    /// Together with `map_mod`: without it, the map is official.
    pub map: Option<String>,
    pub map_mod: Option<u64>,
    pub max_players: Option<u16>,
    pub game_port: Option<u16>,
    pub memory_mb: Option<u32>,
    pub cpu_limit: Option<u32>,
    pub battleye: Option<bool>,
    pub crossplay: Option<bool>,
    pub auto_start: Option<bool>,
    pub auto_restart: Option<bool>,
    pub extra_args: Option<Vec<String>>,
    pub keep_backups: Option<u16>,
    pub language: Option<String>,
}

fn read(row: &Row) -> rusqlite::Result<Server> {
    let json: String = row.get(1)?;
    let config = serde_json::from_str(&json)
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(error)))?;
    Ok(Server { id: row.get(0)?, config, desired: row.get(2)?, created_at: row.get(3)? })
}

pub fn list(app: &App) -> Result<Vec<Server>> {
    app.db.with(|c| {
        let mut query = c.prepare("SELECT id, config, desired, created_at FROM servers ORDER BY created_at, id")?;
        query.query_map([], read)?.collect()
    })
}

pub fn get(app: &App, id: &str) -> Result<Server> {
    app.db
        .with(|c| {
            c.query_row("SELECT id, config, desired, created_at FROM servers WHERE id = ?1", [id], read).optional()
        })?
        .ok_or_else(|| Error::not_found("Server"))
}

pub fn save(app: &App, server: &Server) -> Result<()> {
    let json = serde_json::to_string(&server.config)?;
    app.db.with(|c| c.execute("UPDATE servers SET config = ?2 WHERE id = ?1", params![server.id, json]))?;
    Ok(())
}

pub fn set_desired(app: &App, id: &str, desired: bool) -> Result<()> {
    app.db.with(|c| c.execute("UPDATE servers SET desired = ?2 WHERE id = ?1", params![id, desired]))?;
    Ok(())
}

impl Config {
    fn check(&self) -> Result<()> {
        let name = self.name.chars().count();
        if !(1..=63).contains(&name) || self.name.trim() != self.name || self.name.chars().any(char::is_control) {
            return Err(Error::invalid("bad_name", "The name needs 1 to 63 characters"));
        }
        match self.map_mod {
            None if catalog::MAPS.iter().any(|map| map.id == self.map) => {}
            None => return Err(Error::invalid("bad_map", "Unknown map")),
            Some(id) => {
                mods::check_id(id)?;
                // It becomes part of paths and of the command line.
                let clean = self.map.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
                if !clean || !(1..=60).contains(&self.map.len()) {
                    return Err(Error::invalid("bad_map_name", "Use the name of the map as its mod page gives it"));
                }
            }
        }
        if !(1..=127).contains(&self.max_players) {
            return Err(Error::invalid("bad_players", "Use 1 to 127 players"));
        }
        if self.game_port < 1024 {
            return Err(Error::invalid("bad_port", "Use a port from 1024 to 65535"));
        }
        if self.memory_mb != 0 && !(8192..=262_144).contains(&self.memory_mb) {
            return Err(Error::invalid("bad_memory", "A map needs at least 8 GB"));
        }
        if self.cpu_limit != 0 && !(50..=6400).contains(&self.cpu_limit) {
            return Err(Error::invalid("bad_cpu", "Use from half a core to 64 cores"));
        }
        if !matches!(self.language.as_str(), "es" | "en") {
            return Err(Error::invalid("bad_language", "Unknown language"));
        }
        if !(1..=500).contains(&self.keep_backups) {
            return Err(Error::invalid("bad_retention", "Keep 1 to 500 backups"));
        }
        const RESERVED: [&str; 7] =
            ["-port", "-mods", "-clusterid", "-winlivemaxplayers", "-nobattleye", "-serverplatform", "-log"];
        for arg in &self.extra_args {
            let name = arg.split('=').next().unwrap_or_default().to_lowercase();
            let clean = arg.len() <= 200
                && arg.len() > 1
                && arg.starts_with('-')
                && arg.chars().all(|c| c.is_ascii_alphanumeric() || "-_=.,+:/".contains(c));
            if !clean || RESERVED.contains(&name.as_str()) {
                return Err(Error::invalid("bad_argument", format!("Start option not allowed: {arg}")));
            }
        }
        Ok(())
    }
}

fn check_password(password: &str, least: usize) -> Result<()> {
    // Quotes, question marks and semicolons break the game's own parser.
    let clean = password.chars().all(|c| c.is_ascii_alphanumeric() || "-_.!#$%&*+@".contains(c));
    if clean && (least..=64).contains(&password.len()) {
        Ok(())
    } else {
        Err(Error::invalid(
            "bad_password",
            format!("Use {least} to 64 characters: letters, digits and - _ . ! # $ % & * + @"),
        ))
    }
}

fn free_port(used: &HashSet<u16>, first: u16) -> u16 {
    (first..=u16::MAX).step_by(2).find(|port| !used.contains(port)).unwrap_or(first)
}

fn used_ports(servers: &[Server], except: &str) -> HashSet<u16> {
    servers
        .iter()
        .filter(|server| server.id != except)
        .flat_map(|server| [server.config.game_port, server.config.rcon_port])
        .collect()
}

fn check_port(app: &App, port: u16, except: &str) -> Result<()> {
    if used_ports(&list(app)?, except).contains(&port) {
        return Err(Error::conflict("port_taken", format!("Port {port} belongs to another server")));
    }
    Ok(())
}

/// Folder of a server, relative to the data directory.
pub fn folder(id: &str) -> PathBuf {
    Path::new("servers").join(id)
}

fn config_path(app: &App, id: &str, file: IniFile) -> PathBuf {
    app.config.data_dir.join(folder(id)).join("config").join(file.name())
}

/// The panel's copy of the configuration files.
pub fn read_files(app: &App, id: &str) -> Result<Files> {
    let load = |file| -> Result<Ini> {
        match std::fs::read(config_path(app, id, file)) {
            Ok(raw) => Ok(Ini::parse(&ini::decode(&raw).unwrap_or_default())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Ini::default()),
            Err(error) => Err(error.into()),
        }
    };
    Ok(Files { user: load(IniFile::User)?, game: load(IniFile::Game)? })
}

/// Save the files and remember the change.
fn write_files(app: &App, id: &str, content: &Files) -> Result<()> {
    let before = read_files(app, id)?;
    save_files(app, id, content)?;
    if let Err(error) = versions::note(app, id, &before, content) {
        tracing::warn!(server = id, "history of settings: {error}");
    }
    Ok(())
}

fn save_files(app: &App, id: &str, content: &Files) -> Result<()> {
    for file in IniFile::ALL {
        files::write(&config_path(app, id, file), content.get(file).render().as_bytes())?;
    }
    Ok(())
}

/// Values the panel needs, whatever the files say.
fn enforce(config: &Config, content: &mut Files) {
    enforce_ini(config, &mut content.user);
}

fn enforce_ini(config: &Config, user: &mut Ini) {
    user.set("SessionSettings", "SessionName", &config.name);
    user.set(SETTINGS, "RCONEnabled", "True");
    user.set(SETTINGS, "RCONPort", &config.rcon_port.to_string());
    // With the culture of a Spanish machine the server did not show in the
    // list of unofficial servers; with this one it does. Only when nobody
    // chose another.
    if user.get(CULTURE.0, CULTURE.1).is_none_or(str::is_empty) {
        user.set(CULTURE.0, CULTURE.1, "en");
    }
}

const CULTURE: (&str, &str) = ("Internationalization", "Culture");

const ENFORCED: [&str; 2] = ["RCONEnabled", "RCONPort"];

/// Whether a key is a password or one that the panel writes by itself.
pub fn is_reserved(key: &str) -> bool {
    SECRETS.iter().chain(&ENFORCED).any(|reserved| reserved.eq_ignore_ascii_case(key))
}

/// The lines of `enforce`.
pub fn remove_enforced(user: &mut Ini) {
    user.remove("SessionSettings", "SessionName");
    for key in ENFORCED {
        user.remove(SETTINGS, key);
    }
}

pub fn create(app: &App, new: New) -> Result<Server> {
    let servers = list(app)?;
    let mut used = used_ports(&servers, "");
    let game_port = match new.game_port {
        Some(port) => {
            check_port(app, port, "")?;
            port
        }
        None => free_port(&used, FIRST_GAME_PORT),
    };
    used.insert(game_port);
    let config = Config {
        name: new.name.trim().to_owned(),
        map: map_name(new.map, new.map_mod),
        max_players: new.max_players,
        game_port,
        rcon_port: free_port(&used, FIRST_RCON_PORT),
        memory_mb: new.memory_mb,
        cpu_limit: new.cpu_limit,
        battleye: new.battleye,
        crossplay: new.crossplay,
        auto_start: new.auto_start,
        auto_restart: new.auto_restart,
        extra_args: Vec::new(),
        cluster: new.cluster,
        map_mod: new.map_mod,
        mods: Vec::new(),
        keep_backups: ten(),
        language: new.language,
    };
    config.check()?;
    let admin = if new.admin_password.is_empty() { crypto::new_password() } else { new.admin_password };
    if let Some(cluster) = &config.cluster {
        clusters::get(app, cluster)?;
    }
    check_password(&admin, 8)?;
    if !new.join_password.is_empty() {
        check_password(&new.join_password, 1)?;
    }
    let mut content = Files::default();
    content.user.set(SETTINGS, "ServerAdminPassword", &admin);
    if !new.join_password.is_empty() {
        content.user.set(SETTINGS, "ServerPassword", &new.join_password);
    }
    content.apply(&new.settings)?;
    enforce(&config, &mut content);

    register(app, config, &content)
}

/// Folders the game writes in. They may be missing after bringing the panel
/// back from a copy.
fn make_folders(app: &App, id: &str) -> Result<()> {
    for name in ["saved", "saved/Config", "saved/Config/WindowsServer", "saved/clusters", "mods"] {
        files::shared_dir(app, folder(id).join(name))?;
    }
    Ok(())
}

fn register(app: &App, config: Config, content: &Files) -> Result<Server> {
    let server = Server { id: crypto::new_id(), config, desired: false, created_at: now() };
    std::fs::create_dir_all(app.config.data_dir.join(folder(&server.id)).join("config"))?;
    save_files(app, &server.id, content)?;
    make_folders(app, &server.id)?;
    let json = serde_json::to_string(&server.config)?;
    app.db.with(|c| {
        c.execute(
            "INSERT INTO servers (id, config, desired, created_at) VALUES (?1, ?2, 0, ?3)",
            params![server.id, json, server.created_at],
        )
    })?;
    announce(app, &server);
    Ok(server)
}

/// Give a server the settings of another one, except passwords, name and port.
pub fn copy_settings(app: &App, from: &str, to: &str) -> Result<()> {
    let target = get(app, to)?;
    let Files { user, game } = read_files(app, from)?;
    backup::apply_settings(app, &target, Some(user), Some(game))?;
    announce(app, &target);
    Ok(())
}

#[derive(Deserialize)]
pub struct Copy {
    pub name: String,
    /// Another map; without it, the same one.
    pub map: Option<String>,
    pub map_mod: Option<u64>,
    /// Bring the world too, with its characters and tribes.
    #[serde(default)]
    pub world: bool,
    /// Banned, allowed and admin players.
    #[serde(default)]
    pub lists: bool,
    /// Tasks and events.
    #[serde(default)]
    pub tasks: bool,
}

/// Make a server like another one. The world arrives in an operation of the
/// new server.
pub fn copy(app: &App, id: &str, new: Copy) -> Result<Server> {
    let source = get(app, id)?;
    let mut used = used_ports(&list(app)?, "");
    let game_port = free_port(&used, FIRST_GAME_PORT);
    used.insert(game_port);
    let mut config = Config {
        name: new.name.trim().to_owned(),
        game_port,
        rcon_port: free_port(&used, FIRST_RCON_PORT),
        ..source.config.clone()
    };
    if let Some(map) = new.map {
        config.map = map_name(map, new.map_mod);
        config.map_mod = new.map_mod;
    }
    if new.world {
        if config.map != source.config.map {
            return Err(Error::invalid("other_map", "The world only fits in the same map"));
        }
        // Players would find themselves twice in the same cluster.
        config.cluster = None;
    }
    if !new.lists {
        config.extra_args.retain(|arg| !arg.eq_ignore_ascii_case("-exclusivejoin"));
    }
    config.check()?;
    if new.world && app.ops.busy(Some(id)) {
        return Err(Error::conflict("busy", "Another operation is running, wait for it to end"));
    }
    let mut content = read_files(app, id)?;
    enforce(&config, &mut content);
    let server = register(app, config, &content)?;
    if new.lists {
        players::copy(app, id, &server.id)?;
    }
    if new.tasks {
        tasks::copy(app, id, &server.id)?;
        events::copy(app, id, &server.id)?;
        welcome::copy(app, id, &server.id)?;
        features::copy(app, id, &server.id)?;
    }
    if new.world {
        let (owned, to) = (app.clone(), server.clone());
        ops::start(app, "clone", Some(&server.id), |progress| async move {
            backup::copy_world_to(&owned, &source, &to, &progress).await
        })?;
    }
    Ok(server)
}

/// Mod pages give the name with the ending the panel adds by itself.
fn map_name(name: String, map_mod: Option<u64>) -> String {
    let name = name.trim();
    if map_mod.is_none() { name.to_owned() } else { name.strip_suffix("_WP").unwrap_or(name).to_owned() }
}

pub fn change(app: &App, id: &str, change: Change) -> Result<Server> {
    let mut server = get(app, id)?;
    let config = &mut server.config;
    macro_rules! take {
        ($($field:ident),*) => { $(if let Some(value) = change.$field { config.$field = value; })* };
    }
    let port = change.game_port;
    if let Some(map) = change.map {
        config.map = map_name(map, change.map_mod);
        config.map_mod = change.map_mod;
    }
    let closed = |args: &[String]| args.iter().any(|arg| arg.eq_ignore_ascii_case("-exclusivejoin"));
    if change.extra_args.as_ref().is_some_and(|args| closed(args) && !closed(&config.extra_args))
        && players::all(app, id)?.allowed.is_empty()
    {
        return Err(Error::invalid("nobody_allowed", "Add somebody to the list first, or nobody will be able to join"));
    }
    take!(
        name,
        max_players,
        game_port,
        memory_mb,
        cpu_limit,
        battleye,
        crossplay,
        auto_start,
        auto_restart,
        extra_args,
        keep_backups,
        language
    );
    config.name = config.name.trim().to_owned();
    config.check()?;
    if let Some(port) = port {
        check_port(app, port, id)?;
    }
    save(app, &server)?;
    let mut content = read_files(app, id)?;
    enforce(&server.config, &mut content);
    write_files(app, id, &content)?;
    announce(app, &server);
    Ok(server)
}

/// Keys whose value is never shown with the rest of the file.
const SECRETS: [&str; 3] = ["ServerAdminPassword", "ServerPassword", "SpectatorPassword"];
const HIDDEN: &str = "********";
const MAX_FILE: usize = 1 << 20;

#[derive(Serialize)]
pub struct FileText {
    pub content: String,
    /// Sent back when saving, to notice changes made by somebody else.
    pub revision: String,
}

pub fn remove_secrets(user: &mut Ini) {
    for key in SECRETS {
        user.remove(SETTINGS, key);
    }
}

/// Copy the passwords of one file to another.
pub fn keep_secrets(from: &Ini, to: &mut Ini) {
    for key in SECRETS {
        to.remove(SETTINGS, key);
        to.put(SETTINGS, key, from.get(SETTINGS, key));
    }
}

/// Save files that come from elsewhere, with this server's name and ports.
pub fn write_enforced(app: &App, server: &Server, mut content: Files) -> Result<()> {
    enforce(&server.config, &mut content);
    write_files(app, &server.id, &content)
}

pub fn hide_secrets(ini: &Ini) -> Ini {
    let mut ini = ini.clone();
    for key in SECRETS {
        if ini.get(SETTINGS, key).is_some_and(|value| !value.is_empty()) {
            ini.mask(SETTINGS, key, HIDDEN);
        }
    }
    ini
}

pub fn read_file(app: &App, id: &str, file: IniFile) -> Result<FileText> {
    let text = read_files(app, id)?.get(file).render();
    Ok(FileText { content: hide_secrets(&Ini::parse(&text)).render(), revision: crypto::sha256_hex(&text) })
}

/// The file the game is using, with everything it added.
pub fn read_live_file(app: &App, id: &str, file: IniFile) -> Result<FileText> {
    let saved = app.config.data_dir.join(folder(id)).join("saved");
    let path = Path::new("Config/WindowsServer").join(file.name());
    let raw = files::read(&saved, &path, MAX_FILE as u64).map_err(|error| match error.code {
        "internal" => Error::not_found("File"),
        _ => error,
    })?;
    let text = ini::decode(&raw).unwrap_or_default();
    Ok(FileText { content: hide_secrets(&Ini::parse(&text)).render(), revision: String::new() })
}

pub fn write_file(app: &App, id: &str, file: IniFile, content: &str, revision: &str) -> Result<()> {
    let mut server = get(app, id)?;
    if content.len() > MAX_FILE || content.contains('\0') {
        return Err(Error::invalid("bad_file", "The file is too big or is not text"));
    }
    let mut current = read_files(app, id)?;
    if crypto::sha256_hex(current.get(file).render()) != revision {
        return Err(Error::conflict("changed", "Somebody else changed the file meanwhile"));
    }
    let mut new = Ini::parse(content);
    if file == IniFile::User {
        for key in SECRETS {
            if new.get(SETTINGS, key) == Some(HIDDEN) {
                new.put(SETTINGS, key, current.user.get(SETTINGS, key));
            }
        }
        check_password(new.get(SETTINGS, "ServerAdminPassword").unwrap_or_default(), 8)?;
        if let Some(name) = new.get("SessionSettings", "SessionName") {
            server.config.name = name.to_owned();
            server.config.check()?;
        }
        enforce_ini(&server.config, &mut new);
    }
    *current.get_mut(file) = new;
    write_files(app, id, &current)?;
    save(app, &server)?;
    announce(app, &server);
    Ok(())
}

/// Change known settings, leaving the rest of the files as they are.
pub fn change_settings(app: &App, id: &str, changes: &BTreeMap<String, Option<String>>) -> Result<()> {
    let server = get(app, id)?;
    let mut content = read_files(app, id)?;
    content.apply(changes)?;
    write_files(app, id, &content)?;
    announce(app, &server);
    Ok(())
}

#[derive(Serialize)]
pub struct Passwords {
    pub admin: String,
    pub join: String,
}

pub fn passwords(app: &App, id: &str) -> Result<Passwords> {
    let user = read_files(app, id)?.user;
    let value = |key| user.get(SETTINGS, key).unwrap_or_default().to_owned();
    Ok(Passwords { admin: value("ServerAdminPassword"), join: value("ServerPassword") })
}

pub fn set_passwords(app: &App, id: &str, admin: Option<&str>, join: Option<&str>) -> Result<()> {
    let server = get(app, id)?;
    let mut content = read_files(app, id)?;
    if let Some(admin) = admin {
        // Empty asks for a new one, as when creating the server.
        let admin = if admin.is_empty() { crypto::new_password() } else { admin.to_owned() };
        check_password(&admin, 8)?;
        content.user.set(SETTINGS, "ServerAdminPassword", &admin);
    }
    if let Some(join) = join {
        if !join.is_empty() {
            check_password(join, 1)?;
        }
        content.user.put(SETTINGS, "ServerPassword", (!join.is_empty()).then_some(join));
    }
    write_files(app, id, &content)?;
    announce(app, &server);
    Ok(())
}

/// `events` has the mods of the events that are on, and the ones of the
/// events that are over.
fn arguments(config: &Config, (now, mut before): (Vec<u64>, Vec<u64>)) -> Vec<String> {
    let mut args = vec![
        format!("{}_WP?listen", config.map),
        format!("-port={}", config.game_port),
        format!("-WinLiveMaxPlayers={}", config.max_players),
    ];
    if !config.battleye {
        args.push("-NoBattlEye".into());
    }
    if config.crossplay {
        args.push("-ServerPlatform=ALL".into());
    }
    // Needed under Wine, or to follow what happens from the panel.
    args.extend(
        [
            "-servergamelog",
            "-servergamelogincludetribelogs",
            "-ServerRCONOutputTribeLogs",
            "-NoHangDetection",
            "-NOSTEAM",
            "-norhithread",
        ]
        .map(str::to_owned),
    );
    if let Some(cluster) = &config.cluster {
        args.push(format!("-clusterid={cluster}"));
    }
    // The game takes only one list of these.
    let passive = |arg: &str| -> Option<Vec<u64>> {
        let (name, ids) = arg.split_once('=')?;
        name.eq_ignore_ascii_case("-passivemods").then(|| ids.split(',').filter_map(|id| id.parse().ok()).collect())
    };
    before.extend(config.extra_args.iter().filter_map(|arg| passive(arg)).flatten());
    let mut known = Vec::new();
    for (name, ids) in [("mods", [mods::ids(config), now].concat()), ("passivemods", before)] {
        let mut new: Vec<u64> = Vec::new();
        for id in ids {
            if !known.contains(&id) {
                known.push(id);
                new.push(id);
            }
        }
        if !new.is_empty() {
            let new: Vec<String> = new.iter().map(u64::to_string).collect();
            args.push(format!("-{name}={}", new.join(",")));
        }
    }
    args.extend(config.extra_args.iter().filter(|arg| passive(arg).is_none()).cloned());
    args
}

/// The mods of its list and of its events, also the ones that only keep what
/// they brought.
pub fn mods_to_load(app: &App, server: &Server) -> Result<Vec<u64>> {
    let args = arguments(&server.config, events::mods(app, &server.id)?);
    let lists = args.iter().filter_map(|arg| arg.strip_prefix("-mods=").or(arg.strip_prefix("-passivemods=")));
    Ok(lists.flat_map(|ids| ids.split(',')).filter_map(|id| id.parse().ok()).collect())
}

fn spec(app: &App, server: &Server) -> Result<ServerSpec> {
    let base = folder(&server.id);
    let clusters = match &server.config.cluster {
        Some(cluster) => clusters::folder(cluster),
        None => base.join("saved/clusters"),
    };
    let mount = |source, target, read_only| Mount { source, target, read_only };
    let mounts = vec![
        mount("server".into(), "/ark/server", true),
        mount(base.join("saved"), "/ark/server/ShooterGame/Saved", false),
        mount(clusters, "/ark/server/ShooterGame/Saved/clusters", false),
        mount(base.join("mods"), "/ark/server/ShooterGame/Binaries/Win64/ShooterGame", false),
        mount(base.join("lists/BanList.txt"), "/ark/server/ShooterGame/Binaries/Win64/BanList.txt", false),
        mount(
            base.join("lists/PlayersJoinNoCheckList.txt"),
            "/ark/server/ShooterGame/Binaries/Win64/PlayersJoinNoCheckList.txt",
            false,
        ),
    ];
    let args = arguments(&server.config, events::mods(app, &server.id)?);
    let mut content = read_files(app, &server.id)?;
    events::apply(app, &server.id, &mut content)?;
    let everything = format!("{args:?}{mounts:?}{}{}", content.user.render(), content.game.render());
    let everything = everything + &players::at_start(app, &server.id)?;
    Ok(ServerSpec {
        id: server.id.clone(),
        args,
        mounts,
        game_port: server.config.game_port,
        rcon_port: server.config.rcon_port,
        memory_mb: server.config.memory_mb,
        cpu_limit: server.config.cpu_limit,
        // Without a limit it stays as before: no running map needs a restart.
        fingerprint: crypto::sha256_hex(match server.config.cpu_limit {
            0 => format!("{everything}{}", server.config.memory_mb),
            cpu => format!("{everything}{} cpu {cpu}", server.config.memory_mb),
        }),
    })
}

pub fn view(app: &App, server: &Server) -> View {
    let current = spec(app, server).map(|spec| spec.fingerprint).unwrap_or_default();
    let events = events::names(app, &server.id);
    app.live.with(&server.id, |live| {
        let up = matches!(live.phase, Phase::Starting | Phase::Running | Phase::Stopping);
        View {
            id: server.id.clone(),
            config: server.config.clone(),
            created_at: server.created_at,
            phase: live.phase,
            started_at: up.then_some(live.started_at),
            ready_at: live.ready_at.filter(|_| up),
            saved_at: live.saved_at,
            version: live.version.clone(),
            players: if up { live.players.clone() } else { Vec::new() },
            cpu: live.usage.filter(|_| up).map(|usage| (usage.cpu_percent * 10.0).round() / 10.0),
            memory: live.usage.filter(|_| up).map(|usage| usage.memory),
            fps: live.fps.filter(|_| up),
            needs_restart: up && current != live.fingerprint,
            events,
            failure: live.failure.clone(),
        }
    })
}

/// Tell the browsers about a server if something changed.
pub fn announce(app: &App, server: &Server) {
    let view = view(app, server);
    let json = serde_json::to_string(&view).unwrap_or_default();
    let changed = app.live.with(&server.id, |live| {
        let changed = live.sent != json;
        live.sent = json;
        changed
    });
    if changed {
        app.live.send(Event::Server(Box::new(view)));
    }
}

fn announce_id(app: &App, id: &str) {
    if let Ok(server) = get(app, id) {
        announce(app, &server);
    }
}

/// Copy the panel's configuration to where the game reads it.
fn install_config(app: &App, server: &Server) -> Result<()> {
    let saved = app.config.data_dir.join(folder(&server.id)).join("saved");
    let target = files::no_links(&saved, Path::new("Config/WindowsServer"))?;
    std::fs::create_dir_all(&target)?;
    for path in [saved.join("Config"), target.clone()] {
        files::own(app, &path)?;
    }
    let mut content = read_files(app, &server.id)?;
    events::apply(app, &server.id, &mut content)?;
    enforce(&server.config, &mut content);
    for file in IniFile::ALL {
        let path = target.join(file.name());
        files::write(&path, content.get(file).render().as_bytes())?;
        files::own(app, &path)?;
    }
    Ok(())
}

/// `careful`: do not start without the copy that some changes need.
async fn launch(app: &App, id: &str, progress: &Progress, careful: bool) -> Result<()> {
    if app.engine.inspect_server(id).await?.is_some_and(|state| state.running) {
        return Err(Error::conflict("already_running", "The server is already running"));
    }
    game::ensure_image(app, progress).await?;
    let _game = game::ensure(app, progress).await?;
    if let Err(error) = changes::copy_first(app, id, progress).await {
        if careful {
            return Err(error);
        }
        // Being closed is worse for a map that was open.
        tracing::warn!(server = id, "starting without a copy of the world: {error}");
    }
    progress.step("launch");
    // Read after the wait: it may have been edited meanwhile.
    let server = get(app, id)?;
    make_folders(app, id)?;
    if let Some(cluster) = &server.config.cluster {
        files::shared_dir(app, clusters::folder(cluster))?;
    }
    install_config(app, &server)?;
    players::prepare(app, id)?;
    progress.step("router");
    way::before_start(app, &server).await;
    progress.step("launch");
    app.live.with(id, |live| {
        live.epoch += 1;
        live.begin(0);
        live.failure = None;
        live.log.clear();
    });
    app.engine.run_server(&spec(app, &server)?).await?;
    app.live.with(id, |live| (live.phase, live.seen) = (Phase::Starting, true));
    if let Err(error) = changes::started(app, &server) {
        tracing::warn!(server = id, "{error}");
    }
    announce(app, &server);
    Ok(())
}

pub fn start(app: &App, id: &str, kind: &'static str) -> Result<Operation> {
    let (owned, id) = (app.clone(), id.to_owned());
    let server = id.clone();
    ops::start(app, kind, Some(&server), |progress| async move {
        set_desired(&owned, &id, true)?;
        let result = launch(&owned, &id, &progress, kind == "start").await;
        // Asking twice changes nothing.
        if result.as_ref().is_err_and(|error| error.code != "already_running") && kind != "recover" {
            set_desired(&owned, &id, false)?;
        }
        result
    })
}

/// Save, check that it was saved, and close.
async fn shut_down(app: &App, id: &str, progress: &Progress) -> Result<()> {
    let Some(state) = app.engine.inspect_server(id).await?.filter(|state| state.running) else {
        app.live.with(id, |live| live.end());
        announce_id(app, id);
        return Ok(());
    };
    let ready = app.live.with(id, |live| live.ready_at.is_some());
    if ready {
        progress.step("save");
        save_world(app, id).await?;
    }
    progress.step("stop");
    app.live.with(id, |live| live.phase = Phase::Stopping);
    announce_id(app, id);
    app.engine.stop_server(id, STOP_GRACE).await?;
    let end = app.engine.inspect_server(id).await?;
    if end.as_ref().is_some_and(|end| end.running && end.started_at == state.started_at) {
        return Err(Error::engine("the server did not stop"));
    }
    app.live.with(id, |live| live.end());
    announce_id(app, id);
    match end.map(|end| end.exit_code) {
        // The engine had to kill it after the grace period.
        Some(137) if !ready => {
            Err(Error::engine("the server did not close in time and was killed; it had not finished loading"))
        }
        _ => Ok(()),
    }
}

/// Ask the map to save and wait for its log to confirm it.
pub async fn save_world(app: &App, id: &str) -> Result<()> {
    let (code, output) = app.engine.command(id, &["save"]).await?;
    if code == 0 {
        return Ok(());
    }
    tracing::warn!(server = id, "save not confirmed: {output}");
    if game::disk_free(app) < NEARLY_FULL {
        return Err(Error::disk_full());
    }
    Err(Error::conflict("save_failed", "The map did not confirm that the world was saved"))
}

/// Close a map that will be opened again, inside an operation that is already
/// running. It stays wanted, so if the panel dies it opens it on its return.
pub async fn pause(app: &App, id: &str, progress: &Progress) -> Result<()> {
    let result = shut_down(app, id, progress).await;
    if result.is_err() && app.engine.inspect_server(id).await?.is_some_and(|state| state.running) {
        app.live.with(id, |live| {
            live.phase = if live.ready_at.is_some() { Phase::Running } else { Phase::Starting };
        });
    }
    result
}

/// Stop inside an operation that is already running.
pub async fn stop_now(app: &App, id: &str, progress: &Progress) -> Result<()> {
    // Before stopping, so that the monitor does not take it for a crash.
    set_desired(app, id, false)?;
    let result = pause(app, id, progress).await;
    if result.is_err() && app.engine.inspect_server(id).await?.is_some_and(|state| state.running) {
        set_desired(app, id, true)?;
    }
    result
}

/// What the players are being warned about.
#[derive(Clone, Copy)]
pub enum Why {
    Stop,
    Restart,
    Update,
    /// To start or end an event.
    Event,
    /// The panel decided it on its own, to keep the map healthy.
    Care,
}

pub fn check_minutes(minutes: u32) -> Result<()> {
    if minutes <= 60 { Ok(()) } else { Err(Error::invalid("bad_minutes", "Warn up to 60 minutes before")) }
}

fn warning(why: Why, language: &str, seconds: i64) -> String {
    let english = language == "en";
    let (count, unit) = if seconds >= 60 {
        (seconds / 60, if english { "minute" } else { "minuto" })
    } else {
        (seconds, if english { "second" } else { "segundo" })
    };
    let time = format!("{count} {unit}{}", if count == 1 { "" } else { "s" });
    match (why, english) {
        (Why::Stop, false) => format!("El servidor se cerrará en {time}."),
        (Why::Stop, true) => format!("The server will close in {time}."),
        (Why::Restart, false) => format!("El servidor se reiniciará en {time}."),
        (Why::Restart, true) => format!("The server will restart in {time}."),
        (Why::Update, false) => format!("El servidor se cerrará en {time} para actualizarse."),
        (Why::Event, false) => format!("El servidor se reiniciará en {time} por un evento."),
        (Why::Event, true) => format!("The server will restart in {time} for an event."),
        (Why::Care, false) => format!("El servidor se reiniciará en {time} por mantenimiento."),
        (Why::Care, true) => format!("The server will restart in {time} for maintenance."),
        (Why::Update, true) => format!("The server will close in {time} to update."),
    }
}

/// Seconds left at which the players are told.
const MARKS: [i64; 10] = [3600, 1800, 900, 600, 300, 120, 60, 30, 10, 5];

/// Tell the players and give them time. Ends early when nobody is playing.
pub async fn warn(app: &App, id: &str, why: Why, minutes: u32, progress: &Progress) -> Result<()> {
    let cancelled = || Err(Error::conflict("cancelled", "Cancelled"));
    let server = get(app, id)?;
    if minutes == 0 || app.live.with(id, |live| live.ready_at.is_none()) {
        return if progress.cancelled() { cancelled() } else { Ok(()) };
    }
    if let Ok(answer) = rcon_command(app, &server, "ListPlayers", Duration::from_secs(5)).await {
        app.live.with(id, |live| (live.players, live.players_at) = (rcon::parse_players(&answer), now()));
    }
    let whole = i64::from(minutes) * 60;
    let end = now() + whole;
    progress.countdown("warn", end);
    let say = async |text: &str, big: bool| {
        // A message that does not arrive must not stop anything.
        for command in if big { &["ServerChat", "Broadcast"][..] } else { &["ServerChat"] } {
            let _ = rcon_command(app, &server, &format!("{command} {text}"), Duration::from_secs(5)).await;
        }
    };
    let mut told = None;
    loop {
        let wanted = get(app, id)?.desired;
        if progress.cancelled() || !wanted {
            if told.is_some() && wanted {
                let english = server.config.language == "en";
                say(if english { "Cancelled: we stay open." } else { "Cancelado: el servidor sigue abierto." }, false)
                    .await;
            }
            return cancelled();
        }
        let left = end - now();
        let alone = app.live.with(id, |live| live.players.is_empty());
        let running = app.engine.inspect_server(id).await?.is_some_and(|state| state.running);
        if alone || left <= 0 || !running {
            return Ok(());
        }
        let next = match told {
            None => Some(whole),
            Some(told) => MARKS.into_iter().filter(|mark| *mark >= left && *mark < told).min(),
        };
        if let Some(seconds) = next {
            say(&warning(why, &server.config.language, seconds), told.is_none() || seconds <= 60).await;
            told = Some(seconds);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Start inside an operation that is already running.
pub async fn start_now(app: &App, id: &str, progress: &Progress) -> Result<()> {
    set_desired(app, id, true)?;
    launch(app, id, progress, false).await
}

/// Close it, after warning the players for some minutes.
pub fn stop(app: &App, id: &str, minutes: u32) -> Result<Operation> {
    check_minutes(minutes)?;
    let (owned, id) = (app.clone(), id.to_owned());
    let server = id.clone();
    ops::start(app, "stop", Some(&server), |progress| async move {
        warn(&owned, &id, Why::Stop, minutes, &progress).await?;
        stop_now(&owned, &id, &progress).await
    })
}

pub fn restart(app: &App, id: &str, minutes: u32) -> Result<Operation> {
    restart_for(app, id, minutes, Why::Restart)
}

pub fn restart_for(app: &App, id: &str, minutes: u32, why: Why) -> Result<Operation> {
    check_minutes(minutes)?;
    let (owned, id) = (app.clone(), id.to_owned());
    let server = id.clone();
    ops::start(app, "restart", Some(&server), |progress| async move {
        warn(&owned, &id, why, minutes, &progress).await?;
        // While it is still open: if there is no room, nobody loses the map.
        changes::copy_first(&owned, &id, &progress).await?;
        pause(&owned, &id, &progress).await?;
        start_now(&owned, &id, &progress).await
    })
}

/// These close the map behind the panel's back, which would start it again.
const FORBIDDEN: [&str; 3] = ["doexit", "exit", "quit"];

pub fn check_command(command: &str) -> Result<()> {
    if command.trim().is_empty() || command.len() > 1000 || command.contains(['\n', '\r']) {
        return Err(Error::invalid("bad_command", "Write a command of up to 1000 characters"));
    }
    // "cheat DoExit" and "admincheat DoExit" are the same command.
    let name = command.split_whitespace().map(str::to_lowercase).find(|word| word != "cheat" && word != "admincheat");
    if name.is_some_and(|name| FORBIDDEN.contains(&name.as_str())) {
        return Err(Error::invalid("use_stop", "Use the stop button: it saves the world first"));
    }
    Ok(())
}

/// Close without saving. Allowed during other operations: it is the way out
/// of one that hangs.
pub async fn kill(app: &App, id: &str) -> Result<()> {
    set_desired(app, id, false)?;
    app.engine.kill_server(id).await?;
    app.live.with(id, |live| live.end());
    announce_id(app, id);
    app.live.wake();
    Ok(())
}

/// Delete a stopped server and its files.
pub async fn delete(app: &App, id: &str) -> Result<()> {
    let (owned, server) = (app.clone(), id.to_owned());
    ops::run(app, "delete", Some(id), |_| async move {
        if owned.engine.inspect_server(&server).await?.is_some_and(|state| state.running) {
            return Err(Error::conflict("running", "Stop the server first"));
        }
        owned.engine.remove_server(&server).await?;
        let path = owned.config.data_dir.join(folder(&server));
        tokio::task::spawn_blocking(move || match std::fs::remove_dir_all(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        })
        .await??;
        backup::delete_all(&owned, &server)?;
        owned.db.with(|c| {
            c.execute("DELETE FROM role_assignments WHERE server_id = ?1", [&server])?;
            c.execute("DELETE FROM servers WHERE id = ?1", [&server])
        })?;
        Ok(())
    })
    .await?;
    app.live.forget(id);
    Ok(())
}

/// Send a console command to a running server.
pub async fn command(app: &App, id: &str, text: &str) -> Result<String> {
    let server = get(app, id)?;
    if app.live.with(id, |live| live.ready_at.is_none() || live.phase != Phase::Running) {
        return Err(Error::conflict("not_ready", "The server is not accepting players yet"));
    }
    let answer = rcon_command(app, &server, text, Duration::from_secs(15)).await?;
    // It may have kicked somebody.
    app.live.with(id, |live| live.players_at = 0);
    app.live.wake();
    Ok(answer)
}

/// Remove the wild dinos, so that new ones appear. Tamed ones stay.
pub async fn wipe_dinos(app: &App, id: &str) -> Result<()> {
    let text = match get(app, id)?.config.language.as_str() {
        "en" => "Wild dinos are being renewed. Tamed ones are safe.",
        _ => "Se renuevan los dinos salvajes. Los domados no se tocan.",
    };
    command(app, id, &format!("ServerChat {text}")).await?;
    command(app, id, "DestroyWildDinos").await?;
    Ok(())
}

pub async fn rcon_command(app: &App, server: &Server, text: &str, limit: Duration) -> Result<String> {
    // The running game uses the file it was started with, not later edits.
    let saved = app.config.data_dir.join(folder(&server.id)).join("saved");
    let live = Path::new("Config/WindowsServer").join(IniFile::User.name());
    let user = files::read(&saved, &live, MAX_FILE as u64)
        .ok()
        .and_then(|raw| ini::decode(&raw))
        .map(|text| Ini::parse(&text));
    let user = user.unwrap_or(read_files(app, &server.id)?.user);
    let password = user.get(SETTINGS, "ServerAdminPassword").unwrap_or_default();
    let port = user.get(SETTINGS, "RCONPort").and_then(|port| port.parse().ok()).unwrap_or(server.config.rcon_port);
    app.engine.rcon(&server.id, port, password, text, limit).await
}
