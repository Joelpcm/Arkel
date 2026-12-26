//! Mods. The game downloads and updates them by itself each time a map starts;
//! the panel keeps the list and its order, and says what each one is.

use crate::{
    app::App,
    db::now,
    error::{Error, Result},
    files,
    servers::{self, Server},
    update,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, io::Read, path::Path, time::Duration};

/// ARK: Survival Ascended in CurseForge.
const GAME: u64 = 83374;
const KEY: &str = "curseforge.key";
const MOST: usize = 100;
const PAGE: u64 = 20;
const CHECK_EVERY: i64 = 3600;
const MAX_LIBRARY: u64 = 64 << 20;

/// What the panel knows about a mod.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Info {
    pub id: u64,
    pub name: String,
    pub summary: String,
    pub author: String,
    pub url: Option<String>,
    pub logo: Option<String>,
    /// Newest file for servers.
    pub latest: Option<u64>,
}

/// A mod of a server.
#[derive(Serialize)]
pub struct Entry {
    #[serde(flatten)]
    pub info: Info,
    /// The map itself comes from this mod.
    pub map: bool,
    /// Already downloaded by the game.
    pub installed: bool,
    /// There is a newer version: the next start brings it.
    pub outdated: bool,
}

/// Every mod of a server in load order, the one with the map first.
pub fn ids(config: &servers::Config) -> Vec<u64> {
    let mut ids: Vec<u64> = config.map_mod.into_iter().collect();
    ids.extend(config.mods.iter().filter(|id| Some(**id) != config.map_mod));
    ids
}

pub fn check_id(id: u64) -> Result<()> {
    if (1..=u64::from(u32::MAX)).contains(&id) {
        Ok(())
    } else {
        Err(Error::invalid("bad_mod", "That is not the number of a mod"))
    }
}

// ----------------------------------------------------------- What is known

fn text(value: &Value, most: usize) -> String {
    value.as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(most).collect()
}

/// These end up as links and images in the interface.
fn address(value: &Value, host: &str) -> Option<String> {
    let url = reqwest::Url::parse(value.as_str()?).ok()?;
    let name = url.host_str()?;
    let known = name == host || name.strip_suffix(host).is_some_and(|rest| rest.ends_with('.'));
    (url.scheme() == "https" && known).then(|| url.to_string())
}

/// The API and the game's library describe mods alike, but for capitals.
fn describe(value: &Value) -> Option<Info> {
    let id = |value: &Value| value["id"].as_u64().or_else(|| value["iD"].as_u64());
    // The same mod has a file for players and another for servers.
    let server_file = value["latestFiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|file| {
            let name = file["fileName"].as_str().or_else(|| file["filename"].as_str()).unwrap_or_default();
            name.to_lowercase().contains("windowsserver")
        })
        .filter_map(id)
        .max();
    Some(Info {
        id: id(value)?,
        name: text(&value["name"], 100),
        summary: text(&value["summary"], 300),
        author: text(&value["authors"][0]["name"], 60),
        url: address(&value["links"]["websiteUrl"], "curseforge.com"),
        logo: address(&value["logo"]["thumbnailUrl"], "forgecdn.net"),
        latest: server_file.or_else(|| value["mainFileId"].as_u64()),
    })
}

/// What the game downloaded for a server: the file it has of each mod.
fn library(app: &App, server: &str) -> HashMap<u64, (Option<u64>, Info)> {
    let read = || -> Option<Value> {
        let root = app.config.data_dir.join(servers::folder(server)).join("mods");
        let path =
            files::no_links(&root, &Path::new("ModsUserData").join(GAME.to_string()).join("library.json")).ok()?;
        let mut raw = String::new();
        std::fs::File::open(path).ok()?.take(MAX_LIBRARY).read_to_string(&mut raw).ok()?;
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()
    };
    let library = read().unwrap_or_default();
    let mods = library["installedMods"].as_array().into_iter().flatten();
    mods.filter_map(|entry| {
        let info = describe(&entry["details"])?;
        // `83374/929420_9416252`
        let file = entry["pathOnDisk"].as_str().and_then(|path| path.rsplit_once('_')?.1.parse().ok());
        Some((info.id, (file, info)))
    })
    .collect()
}

fn stored(app: &App) -> Result<HashMap<u64, Info>> {
    let rows: Vec<String> =
        app.db.with(|c| c.prepare("SELECT data FROM mods")?.query_map([], |row| row.get(0))?.collect())?;
    Ok(rows.iter().filter_map(|json| serde_json::from_str::<Info>(json).ok()).map(|info| (info.id, info)).collect())
}

fn store(app: &App, mods: &[Info]) -> Result<()> {
    app.db.with(|c| {
        let tx = c.transaction()?;
        for info in mods {
            let json = serde_json::to_string(info).unwrap_or_default();
            tx.execute(
                "INSERT INTO mods (id, data) VALUES (?1, ?2) ON CONFLICT (id) DO UPDATE SET data = excluded.data",
                params![info.id as i64, json],
            )?;
        }
        tx.commit()
    })
}

pub fn list(app: &App, server: &Server) -> Result<Vec<Entry>> {
    entries(app, server, &ids(&server.config))
}

/// The same of any mods, also the ones of an event.
pub fn entries(app: &App, server: &Server, ids: &[u64]) -> Result<Vec<Entry>> {
    let (known, library) = (stored(app)?, library(app, &server.id));
    let entry = |id: u64| {
        let mine = library.get(&id);
        let info = known.get(&id).or(mine.map(|(_, info)| info)).cloned();
        let file = mine.and_then(|(file, _)| *file);
        let info = info.unwrap_or(Info { id, ..Default::default() });
        Entry {
            map: server.config.map_mod == Some(id),
            installed: file.is_some(),
            outdated: file.zip(info.latest).is_some_and(|(file, latest)| file < latest),
            info,
        }
    };
    Ok(ids.iter().copied().map(entry).collect())
}

/// Names for messages; the number when the name is unknown.
pub fn names(app: &App, ids: &[u64]) -> Vec<String> {
    let known = stored(app).unwrap_or_default();
    let name = |id: &u64| known.get(id).map(|info| info.name.clone()).filter(|name| !name.is_empty());
    ids.iter().map(|id| name(id).unwrap_or_else(|| id.to_string())).collect()
}

/// Remember what the game says about the mods of a server, for the others.
pub fn learn(app: &App, server: &str) -> Result<()> {
    let known = stored(app)?;
    let new: Vec<_> =
        library(app, server).into_values().map(|(_, info)| info).filter(|info| !known.contains_key(&info.id)).collect();
    store(app, &new)
}

pub async fn set(app: &App, id: &str, mods: Vec<u64>) -> Result<Server> {
    mods.iter().try_for_each(|id| check_id(*id))?;
    let mut server = servers::get(app, id)?;
    let mut wanted: Vec<u64> = Vec::new();
    for id in mods {
        if !wanted.contains(&id) && server.config.map_mod != Some(id) {
            wanted.push(id);
        }
    }
    if wanted.len() > MOST {
        return Err(Error::invalid("too_many_mods", format!("Use {MOST} mods at most")));
    }
    server.config.mods = wanted;
    servers::save(app, &server)?;
    servers::announce(app, &server);
    look_up(app, &ids(&server.config)).await;
    Ok(server)
}

/// Ask for the mods nobody has described yet. Not knowing them is no problem.
pub async fn look_up(app: &App, ids: &[u64]) {
    let Ok(known) = stored(app) else { return };
    let unknown: Vec<u64> = ids.iter().copied().filter(|id| !known.contains_key(id)).collect();
    if unknown.is_empty() || !configured(app).unwrap_or(false) {
        return;
    }
    if let Err(error) = refresh(app, &unknown).await {
        tracing::warn!("CurseForge: {error}");
    }
}

// -------------------------------------------------------------- CurseForge

pub fn configured(app: &App) -> Result<bool> {
    Ok(app.db.setting(KEY)?.is_some())
}

/// Save the key once CurseForge accepts it. An empty one removes it.
pub async fn set_key(app: &App, key: &str) -> Result<()> {
    let key = key.trim();
    if key.is_empty() {
        return app.db.set_setting(KEY, None);
    }
    if key.len() > 200 || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Error::invalid("bad_curseforge_key", "That is not a CurseForge key"));
    }
    find(app, key, "", 0).await?;
    app.db.set_setting(KEY, Some(&app.vault.seal(key)?))
}

fn key(app: &App) -> Result<String> {
    let sealed = app.db.setting(KEY)?;
    app.vault.unseal(&sealed.ok_or_else(|| Error::invalid("no_curseforge_key", "Set the CurseForge key first"))?)
}

/// Errors never include the key: it travels in a header.
async fn ask(app: &App, key: &str, path: &str, body: Option<Value>) -> Result<Value> {
    let failed = |detail: String| Error::new(axum::http::StatusCode::BAD_GATEWAY, "curseforge", detail);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| Error::internal(format!("http client: {error}")))?;
    let url = format!("{}{path}", app.config.curseforge);
    let request = match body {
        Some(body) => client.post(url).json(&body),
        None => client.get(url),
    };
    let answer = request
        .header("x-api-key", key)
        .send()
        .await
        .map_err(|error| failed(format!("CurseForge does not answer: {}", error.without_url())))?;
    match answer.status().as_u16() {
        200 => answer.json().await.map_err(|error| failed(format!("CurseForge: {}", error.without_url()))),
        401 | 403 => Err(Error::invalid("bad_curseforge_key", "CurseForge does not accept that key for ARK")),
        404 => Err(Error::not_found("Mod")),
        other => Err(failed(format!("CurseForge answered {other}"))),
    }
}

#[derive(Serialize)]
pub struct Found {
    pub mods: Vec<Info>,
    pub total: u64,
}

async fn find(app: &App, key: &str, words: &str, page: u64) -> Result<Found> {
    let mut url = reqwest::Url::parse("http://x/v1/mods/search").map_err(|error| Error::internal(error.to_string()))?;
    url.query_pairs_mut()
        .append_pair("gameId", &GAME.to_string())
        .append_pair("searchFilter", words)
        // The most popular first.
        .append_pair("sortField", "2")
        .append_pair("sortOrder", "desc")
        .append_pair("pageSize", &PAGE.to_string())
        .append_pair("index", &(page.min(400) * PAGE).to_string());
    let answer = ask(app, key, &format!("/v1/mods/search?{}", url.query().unwrap_or_default()), None).await?;
    let mods = answer["data"].as_array().into_iter().flatten().filter_map(describe).collect();
    Ok(Found { mods, total: answer["pagination"]["totalCount"].as_u64().unwrap_or(0) })
}

pub async fn search(app: &App, words: &str, page: u64) -> Result<Found> {
    let words: String = words.chars().take(100).collect();
    let found = find(app, &key(app)?, &words, page).await?;
    // Whatever gets added is known already.
    store(app, &found.mods)?;
    Ok(found)
}

async fn refresh(app: &App, ids: &[u64]) -> Result<()> {
    let key = key(app)?;
    for some in ids.chunks(50) {
        let answer = ask(app, &key, "/v1/mods", Some(json!({ "modIds": some }))).await?;
        let mods: Vec<_> = answer["data"].as_array().into_iter().flatten().filter_map(describe).collect();
        store(app, &mods)?;
    }
    Ok(())
}

// ----------------------------------------------------------------- Updates

/// Look for new versions and, when the panel updates by itself, restart the
/// maps that need them.
pub async fn turn(app: &App) -> Result<()> {
    let servers = servers::list(app)?;
    let mut used: Vec<u64> = servers.iter().flat_map(|server| ids(&server.config)).collect();
    used.sort_unstable();
    used.dedup();
    if used.is_empty() || !configured(app)? {
        return Ok(());
    }
    let checked = app.db.setting("mods.checked_at")?.and_then(|at| at.parse().ok()).unwrap_or(0);
    if now() - checked >= CHECK_EVERY {
        // Also when it fails: no need to insist every minute.
        app.db.set_setting("mods.checked_at", Some(&now().to_string()))?;
        refresh(app, &used).await?;
    }
    let settings = update::settings(app)?;
    if !settings.auto || !update::is_time(&settings, now()) {
        return Ok(());
    }
    // One restart per version, even if the game does not take it.
    let mut tried: HashMap<String, Vec<u64>> =
        app.db.setting("mods.tried")?.and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
    for server in servers {
        let up = app.live.with(&server.id, |live| live.ready_at.is_some());
        let mut new: Vec<u64> =
            list(app, &server)?.iter().filter(|entry| entry.outdated).filter_map(|entry| entry.info.latest).collect();
        new.sort_unstable();
        if !up || new.is_empty() || app.ops.busy(Some(&server.id)) || tried.get(&server.id) == Some(&new) {
            continue;
        }
        tracing::info!(server = server.id, "restarting to update its mods");
        servers::restart(app, &server.id, settings.minutes)?;
        tried.insert(server.id, new);
        app.db.set_setting("mods.tried", Some(&serde_json::to_string(&tried)?))?;
    }
    Ok(())
}

pub async fn run(app: App) {
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        if let Err(error) = turn(&app).await {
            tracing::warn!("looking for new versions of the mods: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_come_from_both_sources() {
        let api = json!({
            "id": 5, "name": "Spy\nglass", "summary": "s", "authors": [{ "name": "k" }], "mainFileId": 90,
            "links": { "websiteUrl": "https://www.curseforge.com/ark-survival-ascended/mods/x" },
            "logo": { "thumbnailUrl": "https://media.forgecdn.net/a.png" },
            "latestFiles": [
                { "id": 91, "fileName": "x-WindowsServer-2.zip" },
                { "id": 88, "fileName": "x-windowsserver-1.zip" },
                { "id": 92, "fileName": "x-windows-2.zip" },
            ],
        });
        let info = describe(&api).unwrap();
        assert_eq!((info.name.as_str(), info.latest, info.author.as_str()), ("Spyglass", Some(91), "k"));
        assert!(info.url.is_some() && info.logo.is_some());
        let game = json!({ "iD": 5, "name": "x", "mainFileId": 90, "latestFiles": [] });
        assert_eq!(describe(&game).unwrap().latest, Some(90));
        assert_eq!(describe(&json!({ "name": "x" })), None);
    }

    #[test]
    fn only_known_addresses_reach_the_interface() {
        for bad in [
            "javascript:alert(1)",
            "http://www.curseforge.com/x",
            "https://evilcurseforge.com/x",
            "https://curseforge.com.evil.com/x",
            "https://curseforge.com@evil.com/",
        ] {
            assert_eq!(address(&json!(bad), "curseforge.com"), None, "{bad}");
        }
    }
}
