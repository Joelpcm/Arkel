//! Looks over everything Arkel needs, to say what is wrong and how to fix it.
//! The words are in the interface: here each check only has a name, how it
//! ended and the figures that go in its text.

use crate::{
    app::App,
    backup,
    config::{Config, NetworkMode},
    db::now,
    disk::Level,
    error::Result,
    game,
    live::Phase,
    notify,
    servers::{self, Server, View},
    way,
};
use reqwest::header;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{io::Write, time::Duration};

const GB: u64 = 1 << 30;
/// With less than this, a running map may be killed at any moment.
const LITTLE_MEMORY: u64 = 2 * GB;
const DAY: i64 = 86_400;
/// How long the list of servers may take to have a new one.
const LISTED_AFTER: i64 = 15 * 60;
/// The real one is around 50 MB.
const BIGGEST_LIST: usize = 256 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok,
    /// Good to know, nothing is wrong.
    Tip,
    Warn,
    Bad,
}

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    /// What was looked at: `disk`, `memory`...
    pub id: &'static str,
    pub outcome: Outcome,
    /// Which of the things that can be said about it.
    pub says: &'static str,
    /// The map it is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    pub values: Map<String, Value>,
}

fn check(id: &'static str, outcome: Outcome, says: &'static str, values: Value) -> Check {
    let values = match values {
        Value::Object(values) => values,
        _ => Map::new(),
    };
    Check { id, outcome, says, server: None, values }
}

impl Check {
    fn about(mut self, server: &View) -> Self {
        self.values.insert("name".into(), server.config.name.clone().into());
        self.server = Some(server.id.clone());
        self
    }
}

/// Everything, in the order in which it is worth reading.
pub async fn run(app: &App) -> Result<Vec<Check>> {
    // The list of servers is big: once at a time is enough.
    let _one = app.diagnosing.lock().await;
    let all = servers::list(app)?;
    let views: Vec<View> = all.iter().map(|server| servers::view(app, server)).collect();
    let (engine, status, outside, listed) =
        tokio::join!(engine(app), game::status(app), outside(app), listed(app, &views));
    let status = status?;
    let mut checks = engine;
    checks.push(data(&app.config));
    checks.push(match status.disk {
        Level::Fine => check("disk", Outcome::Ok, "fine", json!({ "free": status.disk_free })),
        Level::Low => check("disk", Outcome::Warn, "low", json!({ "free": status.disk_free })),
        Level::Critical => check("disk", Outcome::Bad, "critical", json!({ "free": status.disk_free })),
    });
    checks.push(memory(status.memory_total, status.memory_free, &views));
    checks.push(match (status.installed, &status.latest, &status.build) {
        (false, ..) => check("game", Outcome::Tip, "missing", Value::Null),
        (true, Some(latest), Some(build)) if latest != build => check("game", Outcome::Warn, "old", Value::Null),
        _ => check("game", Outcome::Ok, "fine", json!({ "build": status.build })),
    });
    checks.extend(outside);
    for (server, view) in all.iter().zip(&views) {
        checks.extend(map(app, server, view)?);
    }
    checks.extend(listed);
    if let Some(version) = status.panel {
        checks.push(check("panel", Outcome::Tip, "old", json!({ "version": version })));
    }
    Ok(checks)
}

/// `4.9.3` as something that can be compared.
fn order(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.split(['.', '-']).map(|part| part.parse().ok());
    Some((parts.next()??, parts.next()??))
}

async fn engine(app: &App) -> Vec<Check> {
    let version = match app.engine.ping().await {
        Ok(version) => version,
        Err(error) => {
            return vec![check("engine", Outcome::Bad, "silent", json!({ "error": error.message }))];
        }
    };
    let values = json!({ "version": version });
    let old = order(&version).is_some_and(|version| version < (4, 9));
    let mut checks = vec![match old {
        true => check("engine", Outcome::Warn, "old", values),
        false => check("engine", Outcome::Ok, "fine", values),
    }];
    if let Ok(false) = app.engine.has_image().await {
        checks.push(check("image", Outcome::Tip, "missing", Value::Null));
    }
    checks
}

/// Whether the panel can write where it keeps everything.
fn data(config: &Config) -> Check {
    let tried = tempfile::NamedTempFile::new_in(&config.data_dir).and_then(|mut file| {
        file.write_all(b"arkel")?;
        file.as_file().sync_all()
    });
    match tried {
        Ok(()) => check("data", Outcome::Ok, "fine", Value::Null),
        Err(error) => check("data", Outcome::Bad, "closed", json!({ "error": error.to_string() })),
    }
}

fn memory(total: u64, free: u64, views: &[View]) -> Check {
    let up = views.iter().filter(|view| matches!(view.phase, Phase::Starting | Phase::Running)).count();
    let values = json!({ "free": free, "total": total, "maps": up });
    match free {
        free if free >= LITTLE_MEMORY => check("memory", Outcome::Ok, "fine", values),
        _ if up == 0 => check("memory", Outcome::Warn, "taken", values),
        _ => check("memory", Outcome::Warn, "low", values),
    }
}

fn client(patience: u64) -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(patience))
        .redirect(reqwest::redirect::Policy::none())
        .build()
}

/// Where the image of the game comes from, if it is not made in the machine.
fn registry(image: &str) -> Option<String> {
    let host = image.split_once('/')?.0;
    (host.contains('.') && !host.starts_with("localhost")).then(|| format!("https://{host}/v2/"))
}

/// The sites that are needed, and the time, which one of them tells.
async fn outside(app: &App) -> Vec<Check> {
    let config = &app.config;
    let mut sites = vec![
        ("steam", config.outside.steam.clone()),
        ("epic", config.outside.epic.clone()),
        ("curseforge", config.curseforge.clone()),
    ];
    sites.extend(registry(&config.image).map(|url| ("images", url)));
    if notify::configured(app).unwrap_or(false) {
        sites.push(("discord", format!("{}/api/v10/gateway", config.discord)));
    }
    let Ok(client) = client(15) else { return Vec::new() };
    let asked = sites.into_iter().map(|(id, url)| {
        let client = client.clone();
        async move { (id, client.get(url).send().await) }
    });
    let answers = futures_util::future::join_all(asked).await;
    // Any answer will do: what matters is getting there.
    let reached = answers.iter().filter(|(_, answer)| answer.is_ok()).count();
    let mut checks = Vec::new();
    if reached == 0 {
        checks.push(check("internet", Outcome::Bad, "none", Value::Null));
    } else {
        let lost: Vec<_> = answers.iter().filter(|(_, answer)| answer.is_err()).map(|(id, _)| *id).collect();
        if lost.is_empty() {
            checks.push(check("internet", Outcome::Ok, "fine", Value::Null));
        }
        checks.extend(lost.into_iter().map(|id| check(id, Outcome::Warn, "silent", Value::Null)));
    }
    let date = answers.iter().filter_map(|(_, answer)| answer.as_ref().ok()?.headers().get(header::DATE)).next();
    let date = date.and_then(|date| chrono::DateTime::parse_from_rfc2822(date.to_str().ok()?).ok());
    if let Some(date) = date {
        let seconds = (now() - date.timestamp()).abs();
        checks.push(match seconds > 120 {
            true => check("clock", Outcome::Warn, "off", json!({ "seconds": seconds })),
            false => check("clock", Outcome::Ok, "fine", Value::Null),
        });
    }
    checks
}

/// What only concerns one map.
fn map(app: &App, server: &Server, view: &View) -> Result<Vec<Check>> {
    let mut checks = Vec::new();
    if view.phase == Phase::Crashed {
        checks.push(check("map", Outcome::Bad, "down", Value::Null).about(view));
    }
    if way::closed(app, view.config.game_port)? {
        checks.push(check("router", Outcome::Warn, "closed", json!({ "port": view.config.game_port })).about(view));
    }
    // One that is hardly used needs no copies every week.
    if server.desired && now() - server.created_at > 2 * DAY {
        let last = backup::list(app, &server.id)?.first().map(|backup| backup.created_at);
        if last.is_none() {
            checks.push(check("backup", Outcome::Warn, "never", Value::Null).about(view));
        } else if let Some(at) = last.filter(|at| now() - at > 7 * DAY) {
            checks.push(check("backup", Outcome::Warn, "old", json!({ "seconds": now() - at })).about(view));
        }
    }
    Ok(checks)
}

/// What the game itself publishes about each server that is not official.
#[derive(Deserialize)]
struct Listed {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Port", default)]
    port: u32,
}

async fn list(config: &Config) -> std::result::Result<Vec<Listed>, String> {
    let mut answer = client(60)
        .map_err(|error| error.to_string())?
        .get(&config.outside.servers)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| error.without_url().to_string())?;
    let mut raw = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(|error| error.without_url().to_string())? {
        if raw.len() + chunk.len() > BIGGEST_LIST {
            return Err("it is too big".into());
        }
        raw.extend_from_slice(&chunk);
    }
    let read = tokio::task::spawn_blocking(move || serde_json::from_slice(&raw).map_err(|error| error.to_string()));
    read.await.map_err(|error| error.to_string())?
}

/// Whether players find each running map in the game's list.
async fn listed(app: &App, views: &[View]) -> Vec<Check> {
    let ready: Vec<_> = views
        .iter()
        .filter(|view| view.phase == Phase::Running)
        .filter(|view| view.ready_at.is_some_and(|at| now() - at >= LISTED_AFTER))
        .collect();
    if ready.is_empty() {
        return Vec::new();
    }
    let all = match list(&app.config).await {
        Ok(all) => all,
        Err(error) => {
            tracing::warn!("the list of servers of the game could not be read: {error}");
            return vec![check("listed", Outcome::Tip, "unknown", Value::Null)];
        }
    };
    let is = |view: &View, other: &Listed| {
        other.port == u32::from(view.config.game_port) && other.name.trim() == view.config.name
    };
    ready
        .into_iter()
        .map(|view| {
            let values = json!({ "port": view.config.game_port });
            match all.iter().any(|other| is(view, other)) {
                true => check("listed", Outcome::Ok, "there", values),
                false => check("listed", Outcome::Warn, "missing", values),
            }
            .about(view)
        })
        .collect()
}

/// The part of the configuration that can be told to anybody.
pub fn installation(config: &Config) -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "image": config.image,
        "network": match &config.network {
            NetworkMode::Host => "host",
            NetworkMode::Bridge(_) => "private",
        },
        "https": config.https,
        "secure_cookies": config.secure_cookies,
        "trust_proxy": config.trust_proxy,
        "backup_dir": config.backup_dir.is_some(),
        "updates": config.updates,
        "kernel": rustix::system::uname().release().to_string_lossy(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_registries() {
        assert!(order("4.8.2").unwrap() < (4, 9) && order("5.4.2-dev").unwrap() > (4, 9));
        assert_eq!(order("?"), None);
        assert_eq!(registry("ghcr.io/me/x:1").as_deref(), Some("https://ghcr.io/v2/"));
        assert_eq!(registry("localhost/arkel-server:latest"), None);
        assert_eq!(registry("test"), None);
    }

    #[test]
    fn memory_depends_on_what_runs() {
        let says = |free| memory(16 * GB, free, &[]).says;
        assert_eq!((says(3 * GB), says(GB)), ("fine", "taken"));
    }
}
