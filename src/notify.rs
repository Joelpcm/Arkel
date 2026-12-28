//! Messages to a Discord channel through a webhook.

use crate::{
    app::App,
    disk::Level,
    error::{Error, Result},
    live::Failure,
    ops::Operation,
    servers,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::mpsc;

const SETTINGS: &str = "discord";
/// Whoever has the address can write in the channel, so it is stored encrypted
/// and never shown again.
const WEBHOOK: &str = "discord.webhook";
const QUEUE: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A map stopped by itself.
    Down,
    /// A new version of the game, or it was installed.
    Update,
    /// A backup or an update failed.
    Failed,
    /// The disk is filling up.
    Disk,
    /// A multiplier event starts or ends.
    Event,
    Join,
    Leave,
    /// A player writes in the chat.
    Chat,
    /// How the servers were played, every Monday.
    Weekly,
    /// The panel restarted a map on its own, or saw it slow.
    Care,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub events: Vec<Kind>,
    pub language: String,
    /// Where the owner is, for what is sent at a time of day.
    #[serde(default = "utc")]
    pub timezone: String,
}

fn utc() -> String {
    "UTC".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            events: vec![
                Kind::Down,
                Kind::Update,
                Kind::Failed,
                Kind::Disk,
                Kind::Event,
                Kind::Join,
                Kind::Weekly,
                Kind::Care,
            ],
            language: "es".into(),
            timezone: utc(),
        }
    }
}

pub struct Notice {
    kind: Kind,
    /// Spanish and English.
    text: [String; 2],
}

pub struct Queue {
    sender: mpsc::Sender<Notice>,
    receiver: parking_lot::Mutex<Option<mpsc::Receiver<Notice>>>,
}

impl Default for Queue {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel(QUEUE);
        Self { sender, receiver: parking_lot::Mutex::new(Some(receiver)) }
    }
}

pub fn settings(app: &App) -> Result<Settings> {
    Ok(match app.db.setting(SETTINGS)? {
        Some(json) => serde_json::from_str(&json)?,
        None => Settings::default(),
    })
}

pub fn configured(app: &App) -> Result<bool> {
    Ok(app.db.setting(WEBHOOK)?.is_some())
}

/// The two parts that identify it.
pub(crate) fn webhook(app: &App) -> Result<Option<String>> {
    app.db.setting(WEBHOOK)?.map(|sealed| app.vault.unseal(&sealed)).transpose()
}

/// Keep only the two parts that identify a webhook: with them the panel builds
/// the address itself, so it can never be made to call another site.
fn parts(url: &str) -> Option<String> {
    let rest = url.trim().strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    if !matches!(host, "discord.com" | "discordapp.com" | "ptb.discord.com" | "canary.discord.com") {
        return None;
    }
    let path = path.strip_prefix("api/")?;
    let path = path.split(['?', '#']).next()?.trim_end_matches('/');
    let (id, token) = path.split_once("webhooks/")?.1.split_once('/')?;
    let ok = (15..=25).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_digit())
        && (20..=200).contains(&token.len())
        && token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    ok.then(|| format!("{id}/{token}"))
}

pub fn save(app: &App, settings: &Settings, webhook: Option<&str>) -> Result<()> {
    if let Some(url) = webhook {
        let sealed = match url.trim() {
            "" => None,
            url => {
                let parts = parts(url)
                    .ok_or_else(|| Error::invalid("bad_webhook", "That is not the address of a Discord webhook"))?;
                Some(app.vault.seal(&parts)?)
            }
        };
        app.db.set_setting(WEBHOOK, sealed.as_deref())?;
    }
    app.db.set_setting(SETTINGS, Some(&serde_json::to_string(settings)?))
}

fn send(app: &App, kind: Kind, es: String, en: String) {
    // With a full queue Discord is down: better to lose notices than memory.
    let _ = app.notices.sender.try_send(Notice { kind, text: [es, en] });
}

/// Names come from players: no Markdown and no mentions.
pub(crate) fn plain(text: &str) -> String {
    let mut clean = String::new();
    for c in text.chars().filter(|c| !c.is_control()).take(100) {
        if c.is_ascii_punctuation() {
            clean.push('\\');
        }
        clean.push(c);
    }
    clean
}

fn name(app: &App, server: &str) -> String {
    servers::get(app, server).map(|server| plain(&server.config.name)).unwrap_or_default()
}

pub fn down(app: &App, server: &str, failure: &Failure) {
    let name = name(app, server);
    let (es, en) = match failure.reason {
        "out_of_memory" => ("se quedó sin memoria".into(), "ran out of memory".into()),
        "mods" => {
            let mods = plain(&failure.mods.join(", "));
            (format!("no pudo instalar estos mods: {mods}"), format!("could not install these mods: {mods}"))
        }
        _ => ("se cerró por su cuenta".to_owned(), "stopped by itself".to_owned()),
    };
    let (then_es, then_en) = if failure.retry_at.is_some() {
        ("El panel lo volverá a arrancar.", "The panel will start it again.")
    } else {
        ("El panel ya no lo intentará más.", "The panel will not try again.")
    };
    send(app, Kind::Down, format!("🔴 **{name}** {es}. {then_es}"), format!("🔴 **{name}** {en}. {then_en}"));
}

pub fn new_build(app: &App, build: &str) {
    send(
        app,
        Kind::Update,
        format!("🆕 Hay una versión nueva de ARK (compilación {build})."),
        format!("🆕 There is a new version of ARK (build {build})."),
    );
}

pub fn new_panel(app: &App, version: &str) {
    let version = plain(version);
    send(
        app,
        Kind::Update,
        format!("🆕 Hay una versión nueva de Arkel: {version}. El panel dice qué trae y cómo ponerla."),
        format!("🆕 There is a new version of Arkel: {version}. The panel says what it brings and how to install it."),
    );
}

/// How an operation ended.
pub fn operation(app: &App, operation: &Operation) {
    let server = operation.server.as_deref().map(|id| name(app, id));
    match (&operation.error, operation.kind, server) {
        (None, "update", None) => send(
            app,
            Kind::Update,
            "✅ ARK actualizado. Los servidores que estaban en marcha vuelven a arrancar.".into(),
            "✅ ARK updated. The servers that were running are starting again.".into(),
        ),
        (Some(("cancelled" | "up_to_date" | "busy", _)), ..) => {}
        (Some(_), "update", None) => send(
            app,
            Kind::Failed,
            "⚠️ No se pudo actualizar ARK. Mira el panel.".into(),
            "⚠️ ARK could not be updated. Check the panel.".into(),
        ),
        (Some(_), "verify", None) => send(
            app,
            Kind::Failed,
            "⚠️ No se pudieron comprobar los archivos de ARK. Mira el panel.".into(),
            "⚠️ The files of ARK could not be checked. Check the panel.".into(),
        ),
        (Some(_), "backup", Some(name)) => send(
            app,
            Kind::Failed,
            format!("⚠️ Falló la copia de **{name}**. Mira el panel."),
            format!("⚠️ The backup of **{name}** failed. Check the panel."),
        ),
        (Some(_), "update" | "verify" | "restart" | "start" | "recover", Some(name)) => send(
            app,
            Kind::Failed,
            format!("⚠️ **{name}** no pudo arrancar o reiniciarse. Mira el panel."),
            format!("⚠️ **{name}** could not start or restart. Check the panel."),
        ),
        _ => {}
    }
}

/// Checking the files of the game found some that were wrong.
pub fn repaired(app: &App) {
    send(
        app,
        Kind::Update,
        "🔧 Se comprobaron los archivos de ARK y se volvieron a descargar los que estaban mal.".into(),
        "🔧 The files of ARK were checked and the wrong ones were downloaded again.".into(),
    );
}

pub fn disk(app: &App, level: Level, free: u64) {
    let gb = format!("{:.1}", free as f64 / f64::from(1 << 30));
    let (es, en) = match level {
        Level::Critical => (
            "🔴 Casi no queda sitio en el disco: {} GB. Las copias fallan y pronto el juego no podrá guardar.",
            "🔴 The disk is almost full: {} GB left. Backups fail and soon the game will not be able to save.",
        ),
        _ => ("🟠 Queda poco sitio en el disco: {} GB.", "🟠 The disk is filling up: {} GB left."),
    };
    send(app, Kind::Disk, es.replace("{}", &gb.replace('.', ",")), en.replace("{}", &gb));
}

pub fn copy_failed(app: &App, place: &str) {
    let place = plain(place);
    send(
        app,
        Kind::Failed,
        format!("⚠️ No se han podido enviar las copias a **{place}**. Lo volveré a intentar."),
        format!("⚠️ Could not send the backups to **{place}**. I will try again."),
    );
}

pub fn event(app: &App, server: &str, event: &str, on: bool) {
    let (name, event) = (name(app, server), plain(event));
    let (es, en) = if on { ("Empieza", "is starting") } else { ("Termina", "is ending") };
    send(app, Kind::Event, format!("🎉 {es} **{event}** en **{name}**"), format!("🎉 **{event}** {en} on **{name}**"));
}

pub fn player(app: &App, server: &str, who: &str, joined: bool) {
    let (name, who) = (name(app, server), plain(who));
    if joined {
        let (es, en) = (format!("🟢 **{who}** ha entrado en **{name}**"), format!("🟢 **{who}** joined **{name}**"));
        send(app, Kind::Join, es, en);
    } else {
        let (es, en) = (format!("⚪ **{who}** ha salido de **{name}**"), format!("⚪ **{who}** left **{name}**"));
        send(app, Kind::Leave, es, en);
    }
}

pub fn said(app: &App, server: &str, who: &str, text: &str) {
    let text = format!("💬 **{}** ({}): {}", plain(who), name(app, server), plain(text));
    send(app, Kind::Chat, text.clone(), text);
}

pub fn weekly(app: &App, es: String, en: String) {
    send(app, Kind::Weekly, es, en);
}

/// What the panel did or saw on its own; `{name}` is the server.
pub fn care(app: &App, server: &str, es: &str, en: &str) {
    let name = format!("**{}**", name(app, server));
    send(app, Kind::Care, es.replace("{name}", &name), en.replace("{name}", &name));
}

fn body(text: &str) -> Value {
    json!({ "username": "Arkel", "content": text, "allowed_mentions": { "parse": [] } })
}

/// Errors never include the address.
async fn post(app: &App, client: &reqwest::Client, text: &str) -> Result<()> {
    let sealed = app.db.setting(WEBHOOK)?.ok_or_else(|| Error::invalid("no_webhook", "Set the webhook first"))?;
    let url = format!("{}/api/webhooks/{}", app.config.discord, app.vault.unseal(&sealed)?);
    let failed = |detail: String| Error::new(axum::http::StatusCode::BAD_GATEWAY, "discord", detail);
    for _ in 0..3 {
        let answer = client
            .post(&url)
            .json(&body(text))
            .send()
            .await
            .map_err(|error| failed(format!("Discord does not answer: {}", error.without_url())))?;
        match answer.status().as_u16() {
            200..300 => return Ok(()),
            429 => {
                let wait = answer.json::<Value>().await.ok().and_then(|json| json["retry_after"].as_f64());
                tokio::time::sleep(Duration::from_secs_f64(wait.unwrap_or(5.0).clamp(0.1, 60.0))).await;
            }
            401 | 404 => return Err(Error::invalid("bad_webhook", "Discord does not know that webhook")),
            other => return Err(failed(format!("Discord answered {other}"))),
        }
    }
    Err(failed("Discord asks to wait".into()))
}

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| Error::internal(format!("http client: {error}")))
}

pub async fn test(app: &App) -> Result<()> {
    let text = match settings(app)?.language.as_str() {
        "en" => "👋 Arkel will write here.",
        _ => "👋 Arkel escribirá por aquí.",
    };
    post(app, &client()?, text).await
}

pub async fn run(app: App) {
    let Some(mut receiver) = app.notices.receiver.lock().take() else { return };
    let client = match client() {
        Ok(client) => client,
        Err(error) => return tracing::error!("notices are off: {error}"),
    };
    while let Some(notice) = receiver.recv().await {
        let wanted = match settings(&app) {
            Ok(settings) if settings.events.contains(&notice.kind) => settings.language,
            _ => continue,
        };
        if !configured(&app).unwrap_or(false) {
            continue;
        }
        let text = &notice.text[usize::from(wanted == "en")];
        if let Err(error) = post(&app, &client, text).await {
            tracing::warn!("notice not sent: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_discord_webhooks_are_accepted() {
        let token = "abcDEF-_123456789012345678901234567890";
        let good = Some(format!("123456789012345678/{token}"));
        for host in ["discord.com/api", "discordapp.com/api", "ptb.discord.com/api/v10"] {
            assert_eq!(parts(&format!(" https://{host}/webhooks/123456789012345678/{token}?wait=true ")), good);
        }
        for bad in [
            format!("http://discord.com/api/webhooks/123456789012345678/{token}"),
            format!("https://evil.com/api/webhooks/123456789012345678/{token}"),
            format!("https://discord.com@evil.com/api/webhooks/123456789012345678/{token}"),
            format!("https://discord.com/api/webhooks/123456789012345678/{token}/../../x"),
            "https://discord.com/api/webhooks/123456789012345678".into(),
        ] {
            assert_eq!(parts(&bad), None, "{bad}");
        }
    }

    #[test]
    fn names_cannot_format_or_mention() {
        assert_eq!(plain("a*b_@everyone\n"), "a\\*b\\_\\@everyone");
    }
}
