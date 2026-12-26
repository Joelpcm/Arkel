//! A page that anybody with its link can see, without an account.

use crate::{
    app::App,
    crypto,
    db::now,
    error::{Error, Result},
    events,
    live::Phase,
    servers::{self, Server},
    tasks::{self, Action},
};
use serde::{Deserialize, Serialize};

const KEY: &str = "status_page";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    pub enabled: bool,
    /// Servers it shows.
    pub servers: Vec<String>,
    /// Say who is playing, not only how many.
    pub names: bool,
    /// The secret part of the link; it exists once the page has been on.
    #[serde(default)]
    pub link: Option<String>,
}

pub fn settings(app: &App) -> Result<Settings> {
    Ok(match app.db.setting(KEY)? {
        Some(json) => serde_json::from_str(&json)?,
        None => Settings { names: true, ..Settings::default() },
    })
}

/// The link is not chosen: the one there is stays.
pub fn save(app: &App, mut new: Settings) -> Result<()> {
    // Those deleted since then.
    let known = servers::list(app)?;
    new.servers.retain(|id| known.iter().any(|server| server.id == *id));
    new.link = settings(app)?.link;
    if new.enabled && new.link.is_none() {
        new.link = Some(crypto::new_token());
    }
    app.db.set_setting(KEY, Some(&serde_json::to_string(&new)?))
}

/// The old link stops working.
pub fn renew(app: &App) -> Result<()> {
    let link = Some(crypto::new_token());
    app.db.set_setting(KEY, Some(&serde_json::to_string(&Settings { link, ..settings(app)? })?))
}

#[derive(Serialize)]
pub struct Shown {
    name: String,
    map: String,
    phase: Phase,
    max_players: u16,
    online: usize,
    /// Empty when the page does not say who they are.
    players: Vec<String>,
    /// Names of the active events.
    events: Vec<String>,
    /// What the calendar says will happen next.
    next: Option<Next>,
}

#[derive(Serialize)]
struct Next {
    /// `start`, `stop` or `restart`.
    kind: &'static str,
    at: i64,
}

/// What the page shows. A wrong link and a page that is off look the same.
pub fn page(app: &App, link: &str) -> Result<Vec<Shown>> {
    let settings = settings(app)?;
    // Comparing the digests tells nothing about the link by the time it takes.
    let right = settings.link.is_some_and(|known| crypto::sha256_hex(known) == crypto::sha256_hex(link));
    if !settings.enabled || !right {
        return Err(Error::not_found("Page"));
    }
    servers::list(app)?
        .into_iter()
        .filter(|server| settings.servers.contains(&server.id))
        .map(|server| show(app, server, settings.names))
        .collect()
}

fn show(app: &App, server: Server, names: bool) -> Result<Shown> {
    let (phase, players) = app.live.with(&server.id, |live| (live.phase, live.players.clone()));
    let up = matches!(phase, Phase::Starting | Phase::Running);
    let players = if phase == Phase::Running { players } else { Vec::new() };
    Ok(Shown {
        next: next(app, &server.id, up)?,
        events: events::names(app, &server.id),
        name: server.config.name,
        map: server.config.map,
        phase,
        max_players: server.config.max_players,
        online: players.len(),
        players: if names { players.into_iter().map(|player| player.name).collect() } else { Vec::new() },
    })
}

/// When the map will close and open again, if it is planned.
pub fn next_restart(app: &App, server: &str) -> Result<Option<i64>> {
    Ok(next(app, server, true)?.filter(|next| next.kind == "restart").map(|next| next.at))
}

fn next(app: &App, server: &str, up: bool) -> Result<Option<Next>> {
    let tasks = tasks::list(app, server)?.into_iter().filter(|task| task.enabled).filter_map(|task| {
        let kind = match task.action {
            Action::Restart { .. } if up => "restart",
            Action::Stop { .. } if up => "stop",
            Action::Start if !up => "start",
            _ => return None,
        };
        Some(Next { kind, at: task.next_at? })
    });
    // Events begin and end with a restart.
    let events = events::list(app, server)?.into_iter().filter(|_| up);
    let events = events.filter_map(|event| Some(Next { kind: "restart", at: event.next_at? }));
    Ok(tasks.chain(events).filter(|next| next.at > now()).min_by_key(|next| next.at))
}
