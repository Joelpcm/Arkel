//! A file with everything needed to find out what is wrong, that can be given
//! to somebody else: no passwords, keys or addresses of anybody.

use crate::{
    app::App,
    catalog::IniFile,
    copies, diagnosis, disk,
    error::{Error, Result},
    events, files, game, mods, notify,
    place::Place,
    servers, tasks, update,
};
use parking_lot::Mutex;
use serde_json::json;
use std::{
    collections::VecDeque,
    io::{self, Cursor, Write},
    net::{Ipv4Addr, Ipv6Addr},
};
use zip::{ZipWriter, write::SimpleFileOptions};

const LOG_LINES: usize = 2000;
const HIDDEN: &str = "********";

/// The last lines of the panel's own log: what the machine keeps cannot
/// always be read, as from a container.
static LOG: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Where the log is also written. Each write is a whole line.
#[derive(Clone, Copy)]
pub struct Log;

impl Write for Log {
    fn write(&mut self, raw: &[u8]) -> io::Result<usize> {
        let mut log = LOG.lock();
        if log.len() == LOG_LINES {
            log.pop_front();
        }
        log.push_back(String::from_utf8_lossy(raw).trim_end().to_owned());
        Ok(raw.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Everything the panel knows that nobody else should.
struct Cleaner(Vec<String>);

impl Cleaner {
    fn new(app: &App) -> Result<Self> {
        let mut secrets = Vec::new();
        for server in servers::list(app)? {
            let files = servers::read_files(app, &server.id)?;
            for (_, key, value) in files.user.entries().chain(files.game.entries()) {
                if key.to_lowercase().contains("password") {
                    secrets.push(value.to_owned());
                }
            }
            for (name, value) in server.config.extra_args.iter().filter_map(|arg| arg.split_once('=')) {
                let name = name.to_lowercase();
                if ["pass", "token", "key", "secret"].iter().any(|word| name.contains(word)) {
                    secrets.push(value.to_owned());
                }
            }
        }
        for target in copies::targets(app)? {
            match target.place {
                Place::Folder => {}
                Place::S3 { access_key, secret_key, .. } => secrets.extend([access_key, secret_key]),
                Place::Webdav { password, .. } => secrets.push(password),
            }
        }
        secrets.extend(mods::key(app).ok());
        secrets.extend(notify::webhook(app).ok().flatten());
        secrets.extend(crate::status::settings(app)?.link);
        // Shorter ones would also hide pieces of other words. Where the panel
        // knows that something is a password, it goes whatever it is.
        secrets.retain(|secret| secret.len() >= 4);
        secrets.sort_by_key(|secret| std::cmp::Reverse(secret.len()));
        secrets.dedup();
        Ok(Self(secrets))
    }

    fn clean(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for secret in &self.0 {
            if text.contains(secret.as_str()) {
                text = text.replace(secret.as_str(), HIDDEN);
            }
        }
        words(&text)
    }
}

fn is_ours(address: Ipv4Addr) -> bool {
    address.is_private() || address.is_loopback() || address.is_unspecified() || address.is_link_local()
}

/// What to write in the place of a word, if it says who somebody is.
fn anonymous(word: &str) -> Option<String> {
    let bare = word.trim_matches(['.', ':']);
    if bare.len() == 32 && bare.bytes().all(|b| b.is_ascii_hexdigit()) {
        // The number of a player: enough to tell one from another.
        return Some(word.replace(bare, &format!("{}…", &bare[..6])));
    }
    let address = bare.split(':').next().unwrap_or_default();
    if let Ok(found) = address.parse::<Ipv4Addr>() {
        return (!is_ours(found)).then(|| word.replace(address, "x.x.x.x"));
    }
    let found = bare.parse::<Ipv6Addr>().ok().filter(|_| bare.len() > 7)?;
    (!found.is_loopback() && !found.is_unspecified()).then(|| word.replace(bare, "x:x"))
}

/// Without addresses nor numbers of players.
fn words(text: &str) -> String {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | ':');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(|c| !part(c)).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        match anonymous(word) {
            Some(other) => out.push_str(&other),
            None => out.push_str(word),
        }
        let next = after.find(part).unwrap_or(after.len());
        out.push_str(&after[..next]);
        rest = &after[next..];
    }
    out
}

pub async fn build(app: &App) -> Result<Vec<u8>> {
    let checks = diagnosis::run(app).await?;
    let status = game::status(app).await?;
    let usage = disk::usage(app).await?;
    let cleaner = Cleaner::new(app)?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().unix_permissions(0o600);
    let mut add = |name: &str, text: &str| -> Result<()> {
        zip.start_file(name, options).map_err(|error| Error::internal(error.to_string()))?;
        Ok(zip.write_all(cleaner.clean(text).as_bytes())?)
    };
    let mut servers_ = Vec::new();
    for server in servers::list(app)? {
        servers_.push(json!({
            "view": servers::view(app, &server),
            "should_run": server.desired,
            "tasks": tasks::list(app, &server.id)?,
            "events": events::list(app, &server.id)?,
        }));
        let folder = format!("servers/{}", server.id);
        let mut content = servers::read_files(app, &server.id)?;
        content.user = servers::hide_secrets(&content.user);
        for file in IniFile::ALL {
            add(&format!("{folder}/{}", file.name()), &content.get(file).render())?;
        }
        let lines = app
            .live
            .with(&server.id, |live| live.log.iter().flat_map(|line| [line.text.as_str(), "\n"]).collect::<String>());
        add(&format!("{folder}/console.log"), &lines)?;
    }
    let report = json!({
        "at": chrono::Utc::now().to_rfc3339(),
        "installation": diagnosis::installation(&app.config),
        "game": status,
        "disk": usage,
        "updates": update::settings(app)?,
        "discord": notify::configured(app)?,
        "curseforge": mods::configured(app)?,
        "places": copies::views(app)?.iter().map(|place| json!({
            "enabled": place.enabled, "pending": place.pending, "last_error": place.last_error,
        })).collect::<Vec<_>>(),
        "operations": app.ops.list(),
        "servers": servers_,
    });
    add("arkel.json", &serde_json::to_string_pretty(&report)?)?;
    add("diagnosis.json", &serde_json::to_string_pretty(&checks)?)?;
    add("panel.log", &LOG.lock().iter().flat_map(|line| [line.as_str(), "\n"]).collect::<String>())?;
    if let Ok(raw) = files::read(&app.config.data_dir, std::path::Path::new("update/log"), 1 << 20) {
        add("update.log", &String::from_utf8_lossy(&raw))?;
    }
    Ok(zip.finish().map_err(|error| Error::internal(error.to_string()))?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_can_be_told_from_it() {
        let cleaner = Cleaner(vec!["hunter22".into()]);
        for (text, clean) in [
            ("pass=hunter22&x", "pass=********&x"),
            ("from 83.45.1.2:7777.", "from x.x.x.x:7777."),
            ("listening on 0.0.0.0:8080 and 192.168.1.5", "listening on 0.0.0.0:8080 and 192.168.1.5"),
            ("[2026.12.28-15:43:41:123][ 12]Log", "[2026.12.28-15:43:41:123][ 12]Log"),
            ("ip 2a02:9130:80b1::1 ok", "ip x:x ok"),
            ("std::fmt::Error ::add arkel::api", "std::fmt::Error ::add arkel::api"),
            ("ana (0002abcdef0123456789abcdef012345) ñ", "ana (0002ab…) ñ"),
        ] {
            assert_eq!(cleaner.clean(text), clean);
        }
    }
}
