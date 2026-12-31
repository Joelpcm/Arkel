//! The way a player follows to a map: from the internet, through the router of
//! the house, to this machine. Nobody can look inside a router, so it is worked
//! out: a message goes to the address of the house and, if the router lets it
//! through, it comes back.

use crate::{
    app::App,
    config::Config,
    crypto,
    db::now,
    error::{Error, Result},
    ops,
    servers::{self, FIRST_GAME_PORT, Server},
    tls,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr},
    time::{Duration, Instant},
};
use tokio::{net::UdpSocket, time::timeout};

const LOOKS: &str = "router";
/// Old answers say little: routers change.
const FORGET: i64 = 90 * 86_400;
/// A port that was open is not tried again on every start.
const TRUST: i64 = 86_400;
const REMEMBER_ADDRESS: Duration = Duration::from_secs(3600);
const RETRY_ADDRESS: Duration = Duration::from_secs(60);
/// Between one message and the next; some may get lost.
const WAITS: [Duration; 3] = [Duration::from_millis(250), Duration::from_millis(350), Duration::from_millis(700)];

/// The address of the house, and when it was asked for.
pub type Known = tokio::sync::Mutex<Option<(Instant, Option<Ipv4Addr>)>>;

/// What was seen in a port the last time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Look {
    came: bool,
    at: i64,
}
type Looks = BTreeMap<u16, Look>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Router {
    Open,
    Closed,
    /// Not tried yet, or this router does not let anything come back.
    Unknown,
    /// This machine has the address of the internet itself.
    None,
}

#[derive(Debug, Serialize)]
pub struct Way {
    pub server: String,
    pub port: u16,
    pub router: Router,
    pub at: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Network {
    /// The house, as the internet sees it.
    pub public: Option<Ipv4Addr>,
    pub gateway: Option<Ipv4Addr>,
    /// This machine at home.
    pub lan: Option<Ipv4Addr>,
    pub ways: Vec<Way>,
}

/// Only its router knows it: it asks a site that repeats the address of who asks.
async fn public(app: &App) -> Option<Ipv4Addr> {
    let mut known = app.address.lock().await;
    if let Some((at, address)) = *known
        && at.elapsed() < if address.is_some() { REMEMBER_ADDRESS } else { RETRY_ADDRESS }
    {
        return address;
    }
    let asked = async {
        let client = reqwest::Client::builder().timeout(Duration::from_secs(4)).build()?;
        client.get(&app.config.outside.address).send().await?.error_for_status()?.text().await
    };
    let address = match asked.await {
        Ok(text) => text.trim().parse().ok(),
        Err(error) => {
            tracing::debug!("the public address: {}", error.without_url());
            None
        }
    };
    *known = Some((Instant::now(), address));
    address
}

/// The panel inside a container sees its own network, not the one at home.
fn at_home(config: &Config) -> bool {
    !tls::contained() || config.network == crate::config::NetworkMode::Host
}

/// The one it would use to go out. Nothing is sent.
async fn lan() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).await.ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(address) if !address.is_unspecified() => Some(address),
        _ => None,
    }
}

/// From the table of routes of the kernel: interface, destination, gateway...
fn gateway(table: &str) -> Option<Ipv4Addr> {
    table.lines().skip(1).find_map(|line| {
        let mut fields = line.split_whitespace().skip(1);
        let (to, by) = (fields.next()?, fields.next()?);
        let by = u32::from_str_radix(by, 16).ok()?;
        (to == "00000000" && by != 0).then(|| Ipv4Addr::from(by.to_le_bytes()))
    })
}

fn looks(app: &App) -> Result<Looks> {
    let mut looks: Looks = app.db.setting(LOOKS)?.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    looks.retain(|_, look| now() - look.at < FORGET);
    Ok(looks)
}

/// That nothing comes back only means something if other port did come back.
fn judge(looks: &Looks, port: u16) -> Router {
    match looks.get(&port) {
        Some(look) if look.came => Router::Open,
        Some(_) if looks.values().any(|other| other.came) => Router::Closed,
        _ => Router::Unknown,
    }
}

/// Send something to that address and see if it arrives here.
async fn comes_back(to: Ipv4Addr, port: u16) -> std::io::Result<bool> {
    let ear = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
    let mouth = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
    let word = format!("arkel {}", crypto::new_id());
    let mut heard = [0; 64];
    for wait in WAITS {
        mouth.send_to(word.as_bytes(), (to, port)).await?;
        let listening = async {
            loop {
                let (size, _) = ear.recv_from(&mut heard).await?;
                if heard[..size] == *word.as_bytes() {
                    return Ok::<_, std::io::Error>(());
                }
            }
        };
        if let Ok(heard) = timeout(wait, listening).await {
            return heard.map(|()| true);
        }
    }
    Ok(false)
}

/// Try the port of a closed map. An open one uses it, and nothing can be seen.
async fn look(app: &App, server: &Server) -> Result<()> {
    if !at_home(&app.config) {
        return Ok(());
    }
    let Some(public) = public(app).await else { return Ok(()) };
    if lan().await == Some(public) {
        return Ok(());
    }
    let port = server.config.game_port;
    let mut found = Looks::new();
    let came = comes_back(public, port).await?;
    found.insert(port, Look { came, at: now() });
    // Is it this port, or does nothing come back in this house? The usual one
    // may tell, if no map has it: another one could be starting there.
    let others = servers::list(app)?;
    let free = others.iter().all(|other| other.config.game_port != FIRST_GAME_PORT);
    if !came
        && free
        && !looks(app)?.values().any(|look| look.came)
        && let Ok(came) = comes_back(public, FIRST_GAME_PORT).await
    {
        found.insert(FIRST_GAME_PORT, Look { came, at: now() });
    }
    let mut looks = looks(app)?;
    looks.extend(found);
    app.db.set_setting(LOOKS, Some(&serde_json::to_string(&looks)?))
}

/// Before a map opens, which is when its port is free. It never stops it.
pub async fn before_start(app: &App, server: &Server) {
    let known = looks(app).ok().and_then(|looks| looks.get(&server.config.game_port).copied());
    if known.is_some_and(|look| look.came && now() - look.at < TRUST) {
        return;
    }
    if let Err(error) = look(app, server).await {
        tracing::debug!(server = server.id, "the way through the router: {error}");
    }
}

/// Because somebody asks.
pub async fn check(app: &App, id: &str) -> Result<()> {
    let (owned, server) = (app.clone(), servers::get(app, id)?);
    // As an operation, so that the map does not start meanwhile.
    ops::run(app, "router", Some(id), |_| async move {
        if owned.engine.inspect_server(&server.id).await?.is_some_and(|state| state.running) {
            return Err(Error::conflict("port_in_use", "The map is using its port: it is checked while closed"));
        }
        *owned.address.lock().await = None;
        look(&owned, &server).await
    })
    .await
}

pub async fn network(app: &App, servers: &[Server]) -> Result<Network> {
    let home = at_home(&app.config);
    let public = public(app).await;
    let lan = if home { lan().await } else { None };
    let table = std::fs::read_to_string("/proc/net/route").unwrap_or_default();
    let direct = public.is_some() && public == lan;
    let looks = looks(app)?;
    let ways = servers.iter().map(|server| {
        let port = server.config.game_port;
        Way {
            server: server.id.clone(),
            port,
            router: if direct { Router::None } else { judge(&looks, port) },
            at: looks.get(&port).map(|look| look.at),
        }
    });
    Ok(Network { public, gateway: gateway(&table).filter(|_| home && !direct), lan, ways: ways.collect() })
}

/// Whether the router is known not to let that port through.
pub fn closed(app: &App, port: u16) -> Result<bool> {
    Ok(judge(&looks(app)?, port) == Router::Closed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_needs_something_to_compare_with() {
        let look = |came| Look { came, at: 1 };
        let mut looks = Looks::from([(7779, look(false))]);
        assert_eq!(judge(&looks, 7779), Router::Unknown);
        looks.insert(7777, look(true));
        assert_eq!((judge(&looks, 7779), judge(&looks, 7777)), (Router::Closed, Router::Open));
        assert_eq!(judge(&looks, 7781), Router::Unknown);
    }

    #[test]
    fn the_gateway_is_in_the_table_of_routes() {
        let table =
            "Iface\tDestination\tGateway\tFlags\neth0\t0001A8C0\t00000000\t0001\neth0\t00000000\t0101A8C0\t0003\n";
        assert_eq!(gateway(table), Some(Ipv4Addr::new(192, 168, 1, 1)));
        assert_eq!(gateway(""), None);
    }

    #[tokio::test]
    async fn a_message_comes_back_or_not() {
        let port = UdpSocket::bind("0.0.0.0:0").await.unwrap().local_addr().unwrap().port();
        assert!(comes_back(Ipv4Addr::LOCALHOST, port).await.unwrap());
        // An address for documentation: it goes nowhere.
        assert!(!comes_back(Ipv4Addr::new(192, 0, 2, 1), port).await.unwrap());
        let _busy = UdpSocket::bind(("0.0.0.0", port)).await.unwrap();
        assert!(comes_back(Ipv4Addr::LOCALHOST, port).await.is_err());
    }
}
