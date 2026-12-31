//! Settings that come from the environment.

use std::{net::SocketAddr, path::PathBuf};

/// How game containers reach the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetworkMode {
    /// A private Podman network: only game ports are published.
    Bridge(String),
    /// The host's network. Meant for development: RCON listens on the host.
    Host,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub listen: SocketAddr,
    pub data_dir: PathBuf,
    /// `data_dir` as the container engine sees it. They differ when the panel
    /// itself runs in a container.
    pub host_data_dir: PathBuf,
    pub podman_socket: String,
    pub image: String,
    pub network: NetworkMode,
    /// Encrypt what goes between the browser and the panel.
    pub https: bool,
    /// Always mark cookies as `Secure`, behind a proxy that does not say that
    /// it uses HTTPS.
    pub secure_cookies: bool,
    /// Trust `X-Forwarded-For`, only behind a reverse proxy.
    pub trust_proxy: bool,
    /// User that owns the game's files, as the panel sees it. `None` leaves
    /// ownership alone, for tests that run without privileges.
    pub game_user: Option<u32>,
    /// Free disk needed to install the game: the download plus the staging
    /// copy SteamCMD makes.
    pub install_space: u64,
    /// Another disk or a network share for copies, as the panel sees it.
    pub backup_dir: Option<PathBuf>,
    /// Folder with the source in the machine, to say how to update.
    pub source_dir: Option<String>,
    /// The machine installs new versions of the panel when it asks.
    pub updates: bool,
    /// Where Discord is; only tests change it.
    pub discord: String,
    /// Where CurseForge is; same.
    pub curseforge: String,
    /// Other sites that are only looked at; same.
    pub outside: Outside,
}

#[derive(Clone, Debug)]
pub struct Outside {
    /// Where the game is downloaded from.
    pub steam: String,
    /// What puts players and servers in touch.
    pub epic: String,
    /// The servers that players see in the game's list.
    pub servers: String,
    /// What says the address that this house has in the internet.
    pub address: String,
}

impl Default for Outside {
    fn default() -> Self {
        Self {
            steam: "https://api.steampowered.com/ISteamWebAPIUtil/GetServerInfo/v1/".into(),
            epic: "https://api.epicgames.dev".into(),
            servers: "https://cdn2.arkdedicated.com/servers/asa/unofficialserverlist.json".into(),
            address: "https://checkip.amazonaws.com".into(),
        }
    }
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn flag(name: &str) -> bool {
    var(name).is_some_and(|v| matches!(v.to_lowercase().as_str(), "1" | "true" | "yes"))
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let data_dir = PathBuf::from(var("ARKEL_DATA_DIR").unwrap_or_else(|| "/data".into()));
        let listen = var("ARKEL_LISTEN").unwrap_or_else(|| "0.0.0.0:8080".into());
        let network = match var("ARKEL_NETWORK").as_deref() {
            Some("host") => NetworkMode::Host,
            Some(name) => NetworkMode::Bridge(name.to_owned()),
            None => NetworkMode::Bridge("arkel".into()),
        };
        let socket = match var("ARKEL_PODMAN_SOCKET") {
            Some(socket) => socket,
            None => match var("XDG_RUNTIME_DIR") {
                Some(dir) => format!("{dir}/podman/podman.sock"),
                None => "/run/podman/podman.sock".into(),
            },
        };
        Ok(Self {
            listen: listen.parse().map_err(|_| format!("ARKEL_LISTEN is not an address: {listen}"))?,
            host_data_dir: var("ARKEL_HOST_DATA_DIR").map_or_else(|| data_dir.clone(), PathBuf::from),
            data_dir,
            podman_socket: socket,
            image: var("ARKEL_IMAGE").unwrap_or_else(|| "localhost/arkel-server:latest".into()),
            network,
            https: var("ARKEL_HTTPS").is_none() || flag("ARKEL_HTTPS"),
            secure_cookies: flag("ARKEL_SECURE_COOKIES"),
            trust_proxy: flag("ARKEL_TRUST_PROXY"),
            game_user: Some(1000),
            install_space: 20 << 30,
            backup_dir: var("ARKEL_BACKUP_DIR").map(PathBuf::from),
            source_dir: var("ARKEL_SOURCE_DIR"),
            updates: flag("ARKEL_UPDATES"),
            discord: "https://discord.com".into(),
            curseforge: "https://api.curseforge.com".into(),
            outside: Outside::default(),
        })
    }
}
