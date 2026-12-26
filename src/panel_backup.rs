//! Copies of the panel itself: accounts, settings of every server and lists
//! of players. The worlds have their own backups.
//!
//! Here they are plain, like what they copy. They only leave the machine
//! encrypted with the recovery password.

use crate::{
    app::App,
    config::Config,
    crypto,
    db::now,
    error::{Error, Result},
    files, servers,
};
use argon2::Argon2;
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, aead::Aead};
use rusqlite::Connection;
use std::{
    fs,
    io::{Cursor, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const EVERY: i64 = 86400;
const KEEP: usize = 7;
const PASSWORD: &str = "recovery_password";
const MAGIC: &[u8] = b"ARKEL-PANEL-1\n";
const MANIFEST: &str = "arkel-panel.json";

fn folder(app: &App) -> PathBuf {
    app.config.data_dir.join("backups/panel")
}

/// Identifier and time of each one, newest first. The name is `TIME-ID.zip`.
fn list(app: &App) -> Vec<(String, i64)> {
    let mut found: Vec<(String, i64)> = fs::read_dir(folder(app))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let (at, id) = name.strip_suffix(".zip")?.split_once('-')?;
            Some((id.to_owned(), at.parse().ok()?))
        })
        .collect();
    found.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
    found
}

pub fn newest(app: &App) -> Option<(String, i64)> {
    list(app).into_iter().next()
}

pub fn has_password(app: &App) -> Result<bool> {
    Ok(app.db.setting(PASSWORD)?.is_some())
}

pub fn set_password(app: &App, password: &str) -> Result<()> {
    if password.chars().count() < 10 || password.len() > 200 || password.chars().any(char::is_control) {
        return Err(Error::invalid("weak_password", "Use at least 10 characters"));
    }
    app.db.set_setting(PASSWORD, Some(&app.vault.seal(password)?))
}

/// Make a copy if the last one is a day old.
pub async fn turn(app: &App) -> Result<()> {
    if newest(app).is_none_or(|(_, at)| now() - at >= EVERY) { make(app).await } else { Ok(()) }
}

pub async fn make(app: &App) -> Result<()> {
    let owned = app.clone();
    tokio::task::spawn_blocking(move || build(&owned)).await?
}

fn build(app: &App) -> Result<()> {
    let folder = folder(app);
    fs::create_dir_all(&folder)?;
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700))?;
    let work = tempfile::Builder::new().prefix("copying-").tempdir_in(&folder)?;
    let copy = work.path().join("arkel.db");
    app.db.with(|c| c.execute("VACUUM INTO ?1", [copy.to_string_lossy()]))?;
    let database = Connection::open(&copy)?;
    // Open sessions must not come back, and the charts are not worth the space.
    database.execute_batch("PRAGMA journal_mode = DELETE; DELETE FROM sessions; DELETE FROM usage; VACUUM;")?;
    drop(database);

    let data = &app.config.data_dir;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().unix_permissions(0o600);
    let mut add = |name: &str, raw: &[u8]| -> Result<()> {
        zip.start_file(name, options).map_err(|error| Error::internal(error.to_string()))?;
        Ok(zip.write_all(raw)?)
    };
    let manifest = serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "created_at": now() });
    add(MANIFEST, manifest.to_string().as_bytes())?;
    add("arkel.db", &fs::read(&copy)?)?;
    add("secret.key", &fs::read(data.join("secret.key"))?)?;
    for server in servers::list(app)? {
        let base = servers::folder(&server.id);
        for name in SERVER_FILES {
            let relative = base.join(name);
            // The game writes some of these: do not follow its links.
            let Ok(path) = files::no_links(data, &relative) else { continue };
            if fs::metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() <= 1 << 22) {
                add(&relative.to_string_lossy(), &fs::read(path)?)?;
            }
        }
    }
    let raw = zip.finish().map_err(|error| Error::internal(error.to_string()))?.into_inner();
    files::write(&folder.join(format!("{}-{}.zip", now(), crypto::new_id())), &raw)?;
    for (id, at) in list(app).into_iter().skip(KEEP) {
        let _ = fs::remove_file(folder.join(format!("{at}-{id}.zip")));
    }
    app.copying.notify_one();
    Ok(())
}

const SERVER_FILES: [&str; 5] = [
    "config/GameUserSettings.ini",
    "config/Game.ini",
    "lists/BanList.txt",
    "lists/PlayersJoinNoCheckList.txt",
    "saved/AllowedCheaterAccountIDs.txt",
];

/// An encrypted copy ready to leave, or nothing without a recovery password.
pub async fn sealed(app: &App, id: &str) -> Result<Option<NamedTempFile>> {
    let Some(password) = app.db.setting(PASSWORD)? else { return Ok(None) };
    let password = app.vault.unseal(&password)?;
    let Some((id, at)) = list(app).into_iter().find(|(other, _)| other == id) else { return Ok(None) };
    let folder = folder(app);
    tokio::task::spawn_blocking(move || {
        let raw = fs::read(folder.join(format!("{at}-{id}.zip")))?;
        let mut file = NamedTempFile::new_in(&folder)?;
        file.write_all(&seal(&password, &raw)?)?;
        file.flush()?;
        Ok(Some(file))
    })
    .await?
}

fn cipher(password: &str, salt: &[u8]) -> Result<ChaCha20Poly1305> {
    let mut key = [0; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|error| Error::internal(format!("recovery key: {error}")))?;
    ChaCha20Poly1305::new_from_slice(&key).map_err(|error| Error::internal(error.to_string()))
}

fn seal(password: &str, raw: &[u8]) -> Result<Vec<u8>> {
    let (salt, nonce) = (crypto::random_bytes::<16>(), crypto::random_bytes::<12>());
    let body =
        cipher(password, &salt)?.encrypt(&nonce.into(), raw).map_err(|_| Error::internal("could not encrypt"))?;
    Ok([MAGIC, &salt, &nonce, &body].concat())
}

fn unseal(password: &str, sealed: &[u8]) -> Result<Vec<u8>> {
    let damaged = || Error::invalid("bad_archive", "This is not a copy of the panel");
    let rest = sealed.strip_prefix(MAGIC).ok_or_else(damaged)?;
    let (salt, rest) = rest.split_at_checked(16).ok_or_else(damaged)?;
    let (nonce, body) = rest.split_at_checked(12).ok_or_else(damaged)?;
    let nonce: [u8; 12] = nonce.try_into().map_err(|_| damaged())?;
    cipher(password, salt)?
        .decrypt(&nonce.into(), body)
        .map_err(|_| Error::invalid("bad_credentials", "Wrong recovery password, or the file is damaged"))
}

/// Whether a file needs the recovery password.
pub fn is_sealed(raw: &[u8]) -> bool {
    raw.starts_with(MAGIC)
}

/// Put a copy of the panel in the data directory. Whatever it replaces is
/// moved aside; returns where. The panel must be stopped.
pub fn restore(config: &Config, raw: &[u8], password: &str) -> Result<Option<PathBuf>> {
    let plain;
    let raw = if is_sealed(raw) {
        plain = unseal(password, raw)?;
        &plain
    } else {
        raw
    };
    let broken =
        |error: zip::result::ZipError| Error::invalid("bad_archive", format!("Not a copy of the panel: {error}"));
    let mut archive = ZipArchive::new(Cursor::new(raw)).map_err(broken)?;
    let mut wanted: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(broken)?;
        let path = PathBuf::from(entry.name().map_err(broken)?.into_owned());
        let mut content = Vec::new();
        entry.take(1 << 30).read_to_end(&mut content)?;
        if is_known(&path) {
            wanted.push((path, content));
        }
    }
    if !["arkel.db", "secret.key"].iter().all(|name| wanted.iter().any(|(path, _)| path == Path::new(name))) {
        return Err(Error::invalid("bad_archive", "This is not a copy of the panel"));
    }
    let data = &config.data_dir;
    fs::create_dir_all(data)?;
    let aside = data.join(format!("before-restore-{}", now()));
    let mut moved = false;
    let old = ["arkel.db", "arkel.db-wal", "arkel.db-shm"].map(PathBuf::from);
    for name in old.iter().chain(wanted.iter().map(|(path, _)| path)) {
        let from = files::no_links(data, name)?;
        if files::exists(&from) {
            let to = aside.join(name);
            fs::create_dir_all(to.parent().unwrap_or(&aside))?;
            fs::rename(from, to)?;
            moved = true;
        }
    }
    for (name, content) in &wanted {
        let path = data.join(name);
        fs::create_dir_all(path.parent().unwrap_or(data))?;
        let shared = name.components().count() > 1 && !is_config(name);
        let mode = if shared { 0o644 } else { 0o600 };
        fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&path)?.write_all(content)?;
        if shared && let Some(user) = config.game_user {
            // The panel fixes the folders when it starts each map.
            std::os::unix::fs::lchown(&path, Some(user), Some(user))?;
        }
    }
    Ok(moved.then_some(aside))
}

fn is_config(path: &Path) -> bool {
    path.components().nth(2) == Some(Component::Normal("config".as_ref()))
}

/// Only what `build` puts in.
fn is_known(path: &Path) -> bool {
    if ["arkel.db", "secret.key"].iter().any(|name| path == Path::new(name)) {
        return true;
    }
    let pieces: Vec<&str> = path.to_str().map(|text| text.split('/').collect()).unwrap_or_default();
    let [first, id, rest @ ..] = pieces.as_slice() else { return false };
    *first == "servers"
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_hexdigit())
        && SERVER_FILES.contains(&rest.join("/").as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_password_opens_it() {
        let sealed = seal("una contraseña larga", b"hello").unwrap();
        assert_eq!(unseal("una contraseña larga", &sealed).unwrap(), b"hello");
        assert_eq!(unseal("otra", &sealed).unwrap_err().code, "bad_credentials");
        assert!(!sealed.windows(5).any(|part| part == b"hello"));
    }

    #[test]
    fn nothing_else_is_restored() {
        for (path, known) in [
            ("arkel.db", true),
            ("servers/0a1b/config/Game.ini", true),
            ("servers/0a1b/lists/BanList.txt", true),
            ("servers/../config/Game.ini", false),
            ("servers/0a1b/../../etc/passwd", false),
            ("/etc/passwd", false),
        ] {
            assert_eq!(is_known(Path::new(path)), known, "{path}");
        }
        assert!(crate::players::GAME_FILES.iter().all(|name| SERVER_FILES.contains(&format!("lists/{name}").as_str())));
    }
}
