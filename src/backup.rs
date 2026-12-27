//! Copies of a server's world and settings, restoring them, and importing
//! worlds from elsewhere. Everything ends up as the same kind of `.zip`:
//!
//! ```text
//! arkel.json            what it is
//! SavedArks/<map>/...   world, characters and tribes
//! SaveGames/...         data of mods
//! Config/*.ini          the panel's settings, without passwords
//! ```

use crate::{
    app::App,
    catalog::{self, Files, IniFile},
    crypto,
    db::now,
    engine::ContainerState,
    error::{Error, Result},
    files, game,
    ini::{self, Ini},
    ops::{self, Operation, Progress},
    people::{self, Person, Wanted},
    servers::{self, Server},
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    time::{Duration, SystemTime},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

/// Folders of `Saved` worth keeping.
const FOLDERS: [&str; 2] = ["SavedArks", "SaveGames"];
const MAX_FILES: usize = 50_000;
/// Uncompressed, for one archive.
const MAX_TOTAL: u64 = 100 << 30;
const SQLITE: &[u8] = b"SQLite format 3\0";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Manual,
    Scheduled,
    BeforeRestore,
    BeforeUpdate,
    /// Before starting with other mods, or newer ones.
    BeforeMods,
    /// Before checking every file of the game.
    BeforeVerify,
}

impl Reason {
    fn name(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Scheduled => "scheduled",
            Self::BeforeRestore => "before_restore",
            Self::BeforeUpdate => "before_update",
            Self::BeforeMods => "before_mods",
            Self::BeforeVerify => "before_verify",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Backup {
    pub id: String,
    pub server: String,
    pub created_at: i64,
    pub reason: String,
    pub size: u64,
    pub sha256: String,
    pub map: String,
    pub build: Option<String>,
    pub note: String,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    arkel: u32,
    server: String,
    map: String,
    build: Option<String>,
    created_at: i64,
}

fn read(row: &Row) -> rusqlite::Result<Backup> {
    Ok(Backup {
        id: row.get(0)?,
        server: row.get(1)?,
        created_at: row.get(2)?,
        reason: row.get(3)?,
        size: row.get::<_, i64>(4)? as u64,
        sha256: row.get(5)?,
        map: row.get(6)?,
        build: row.get(7)?,
        note: row.get(8)?,
    })
}

const COLUMNS: &str = "id, server_id, created_at, reason, size, sha256, map, build, note";

/// Newest first.
pub fn list(app: &App, server: &str) -> Result<Vec<Backup>> {
    app.db.with(|c| {
        let mut query = c.prepare(&format!(
            "SELECT {COLUMNS} FROM backups WHERE server_id = ?1 ORDER BY created_at DESC, rowid DESC"
        ))?;
        query.query_map([server], read)?.collect()
    })
}

pub fn get(app: &App, server: &str, id: &str) -> Result<Backup> {
    app.db
        .with(|c| {
            let sql = format!("SELECT {COLUMNS} FROM backups WHERE server_id = ?1 AND id = ?2");
            c.query_row(&sql, [server, id], read).optional()
        })?
        .ok_or_else(|| Error::not_found("Backup"))
}

fn folder(app: &App, server: &str) -> PathBuf {
    app.config.data_dir.join("backups").join(server)
}

pub fn path(app: &App, backup: &Backup) -> PathBuf {
    folder(app, &backup.server).join(format!("{}.zip", backup.id))
}

pub fn delete(app: &App, server: &str, id: &str) -> Result<()> {
    let backup = get(app, server, id)?;
    match fs::remove_file(path(app, &backup)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    app.db.with(|c| c.execute("DELETE FROM backups WHERE id = ?1", [id]))?;
    Ok(())
}

pub fn set_note(app: &App, server: &str, id: &str, note: &str) -> Result<()> {
    get(app, server, id)?;
    let note: String = note.trim().chars().filter(|c| !c.is_control()).take(200).collect();
    app.db.with(|c| c.execute("UPDATE backups SET note = ?2 WHERE id = ?1", params![id, note]))?;
    Ok(())
}

/// Delete everything kept for a server that is being deleted.
pub fn delete_all(app: &App, server: &str) -> Result<()> {
    match fs::remove_dir_all(folder(app, server)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    app.db.with(|c| c.execute("DELETE FROM backups WHERE server_id = ?1", [server]))?;
    // The files in other places stay there, for whoever regrets it.
    app.db.with(|c| c.execute("DELETE FROM copies WHERE server_id = ?1", [server]))?;
    Ok(())
}

fn damaged(detail: impl std::fmt::Display) -> Error {
    Error::invalid("damaged_world", format!("The world file is damaged: {detail}"))
}

/// Files the game makes for its own rollback, as big as the world itself.
fn is_leftover(name: &str) -> bool {
    let name = name.to_lowercase();
    [".arkrbf", ".bak", ".profilebak", ".tribebak", ".tmp", ".arkel-tmp"].iter().any(|end| name.ends_with(end))
}

/// `TheIsland_WP_26.12.2026_04.52.34.ark` is an older copy of the world.
fn is_dated(stem: &str) -> bool {
    let digits = |text: &str| text.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    let mut parts = stem.rsplit('_');
    let (time, date) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    date.split('.').count() == 3 && digits(date) && digits(time)
}

/// Regular files under a folder, as paths relative to it. Links are skipped:
/// the game could point them anywhere.
fn walk(root: &Path, relative: &Path, found: &mut Vec<(PathBuf, u64)>) -> io::Result<()> {
    let entries = match fs::read_dir(root.join(relative)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        let meta = fs::symlink_metadata(root.join(&path))?;
        if meta.is_dir() {
            walk(root, &path, found)?;
        } else if meta.is_file() {
            found.push((path, meta.len()));
        }
    }
    Ok(())
}

fn stamp(path: &Path) -> io::Result<(u64, SystemTime)> {
    let meta = fs::metadata(path)?;
    Ok((meta.len(), meta.modified()?))
}

/// The game writes these folders: never follow a link left there.
fn open_plain(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let flags = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
    File::options().read(true).custom_flags(flags.bits() as i32).open(path)
}

fn copy_plain(source: &Path, target: &Path) -> io::Result<u64> {
    io::copy(&mut open_plain(source)?, &mut File::create(target)?)
}

/// Copy a world and its journal at a moment when the game is not writing,
/// and check that the copy can be read.
pub(crate) fn copy_world(source: &Path, target: &Path) -> Result<()> {
    let side = |path: &Path| path.with_extension("ark-journal");
    for attempt in 0..20 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_secs(3));
        }
        let before = (stamp(source)?, stamp(&side(source)).ok());
        copy_plain(source, target)?;
        let _ = fs::remove_file(side(target));
        if files::exists(&side(source)) {
            copy_plain(&side(source), &side(target))?;
        }
        if before == (stamp(source)?, stamp(&side(source)).ok()) {
            return check_world(target);
        }
    }
    Err(Error::conflict("world_busy", "The game kept writing to the world, try again"))
}

/// Worlds are SQLite databases. Opening one also finishes or undoes whatever
/// its journal says.
fn check_world(path: &Path) -> Result<()> {
    let mut start = [0; 16];
    File::open(path)?.read_exact(&mut start).map_err(|_| damaged("it is too small"))?;
    if start != SQLITE {
        return Err(damaged("it is not an ASA world"));
    }
    let world = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(damaged)?;
    world.execute_batch("PRAGMA trusted_schema = OFF;").map_err(damaged)?;
    let answer: String = world.query_row("PRAGMA quick_check(1)", [], |row| row.get(0)).map_err(damaged)?;
    if answer == "ok" { Ok(()) } else { Err(damaged(answer)) }
}

/// Counts the bytes of an archive while they are written.
struct Hashing<W> {
    inner: W,
    hash: Sha256,
    size: u64,
}

impl<W: Write> Write for Hashing<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(data)?;
        self.hash.update(&data[..written]);
        self.size += written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn zip_error(error: zip::result::ZipError) -> Error {
    match error {
        zip::result::ZipError::Io(error) => error.into(),
        other => Error::invalid("bad_archive", format!("The archive cannot be read: {other}")),
    }
}

/// Build the archive of a server. Blocking.
fn build(app: &App, server: &Server, target: &Path, progress: &Progress) -> Result<(u64, String)> {
    let saved = app.config.data_dir.join(servers::folder(&server.id)).join("saved");
    let staging = tempfile::Builder::new().prefix("copying-").tempdir_in(target.parent().unwrap_or(target))?;
    let mut found = Vec::new();
    for name in FOLDERS {
        files::no_links(&saved, Path::new(name))?;
        walk(&saved, Path::new(name), &mut found)?;
    }
    found.retain(|(path, _)| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        !is_leftover(&name) && !is_dated(&stem) && !name.ends_with(".ark-journal")
    });
    found.sort();
    let total: u64 = found.iter().map(|(_, size)| size).sum();
    if game::disk_free(app) < total * 2 + (1 << 30) {
        return Err(Error::disk_full());
    }

    // Stream output: the size of each entry goes after its data.
    let sink = Hashing { inner: io::BufWriter::new(File::create(target)?), hash: Sha256::new(), size: 0 };
    let mut zip = ZipWriter::new_stream(sink);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).unix_permissions(0o600);
    let manifest = Manifest {
        arkel: 1,
        server: server.config.name.clone(),
        map: server.config.map.clone(),
        build: game::build(app),
        created_at: now(),
    };
    zip.start_file("arkel.json", options).map_err(zip_error)?;
    zip.write_all(&serde_json::to_vec_pretty(&manifest)?)?;

    let mut content = servers::read_files(app, &server.id)?;
    servers::remove_secrets(&mut content.user);
    for file in IniFile::ALL {
        zip.start_file(format!("Config/{}", file.name()), options).map_err(zip_error)?;
        zip.write_all(content.get(file).render().as_bytes())?;
    }

    let mut done = 0;
    for (path, size) in &found {
        let mut source = saved.join(path);
        if path.extension().is_some_and(|end| end == "ark") {
            let copy = staging.path().join("world.ark");
            copy_world(&source, &copy)?;
            source = copy;
        }
        let mut file = match open_plain(&source) {
            // The game replaces characters and tribes while it saves.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            file => file?,
        };
        zip.start_file(path.to_string_lossy(), options.large_file(*size > u32::MAX.into())).map_err(zip_error)?;
        let mut buffer = vec![0; 1 << 20];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            zip.write_all(&buffer[..count])?;
            done += count as u64;
            if total > 20 << 20 {
                progress.percent(100.0 * done.min(total) as f64 / total as f64);
            }
        }
    }
    let mut sink = zip.finish().map_err(zip_error)?.into_inner();
    sink.flush()?;
    sink.inner.get_ref().sync_all()?;
    Ok((sink.size, hex::encode(sink.hash.finalize())))
}

/// Make a backup inside an operation that is already running.
pub async fn make(app: &App, id: &str, reason: Reason, note: &str, progress: &Progress) -> Result<Backup> {
    let server = servers::get(app, id)?;
    let running = app.engine.inspect_server(id).await?.is_some_and(|state| state.running);
    if running && app.live.with(id, |live| live.ready_at.is_some()) {
        progress.step("save");
        servers::save_world(app, id).await?;
    }
    // Two at once only fight for the disk.
    let _one = app.backing_up.lock().await;
    progress.step("backup");
    let backup = Backup {
        id: crypto::new_id(),
        server: id.to_owned(),
        created_at: now(),
        reason: reason.name().to_owned(),
        size: 0,
        sha256: String::new(),
        map: server.config.map.clone(),
        build: game::build(app),
        note: note.to_owned(),
    };
    fs::create_dir_all(folder(app, id))?;
    let target = path(app, &backup);
    let partial = target.with_extension("partial");
    let (owned, work, from) = (app.clone(), partial.clone(), progress.clone());
    let result = tokio::task::spawn_blocking(move || build(&owned, &server, &work, &from)).await?;
    let (size, sha256) = match result {
        Ok(result) => result,
        Err(error) => {
            let _ = fs::remove_file(&partial);
            return Err(error);
        }
    };
    fs::rename(&partial, &target)?;
    let backup = Backup { size, sha256, ..backup };
    insert(app, &backup)?;
    app.copying.notify_one();
    if reason != Reason::Manual {
        prune(app, id)?;
    }
    Ok(backup)
}

/// Note down a file that is already in its place.
pub fn insert(app: &App, backup: &Backup) -> Result<()> {
    app.db.with(|c| {
        c.execute(
            "INSERT OR REPLACE INTO backups (id, server_id, created_at, reason, size, sha256, map, build, note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                backup.id,
                backup.server,
                backup.created_at,
                backup.reason,
                backup.size as i64,
                backup.sha256,
                backup.map,
                backup.build,
                backup.note
            ],
        )
    })?;
    Ok(())
}

/// Drop the oldest automatic backups. The ones made by hand stay, and the ones
/// made before a change count apart: one every hour would soon push them out.
fn prune(app: &App, server: &str) -> Result<()> {
    let keep = servers::get(app, server)?.config.keep_backups as usize;
    let (scheduled, before): (Vec<_>, Vec<_>) = list(app, server)?
        .into_iter()
        .filter(|backup| backup.reason != Reason::Manual.name())
        .partition(|backup| backup.reason == Reason::Scheduled.name());
    for old in scheduled.iter().skip(keep).chain(before.iter().skip(keep)) {
        delete(app, server, &old.id)?;
    }
    Ok(())
}

pub fn start(app: &App, id: &str, reason: Reason, note: String) -> Result<Operation> {
    let (owned, server) = (app.clone(), id.to_owned());
    ops::start(app, "backup", Some(id), |progress| async move {
        make(&owned, &server, reason, &note, &progress).await.map(|_| ())
    })
}

/// Whether anything was saved since the last backup. `lasting`: without
/// counting the scheduled ones, that newer ones soon push out.
pub fn is_stale(app: &App, id: &str, lasting: bool) -> Result<bool> {
    let counts = |backup: &&Backup| !lasting || backup.reason != Reason::Scheduled.name();
    let last = list(app, id)?.iter().find(counts).map_or(0, |backup| backup.created_at);
    let saved = app.config.data_dir.join(servers::folder(id)).join("saved");
    let mut found = Vec::new();
    for name in FOLDERS {
        walk(&saved, Path::new(name), &mut found)?;
    }
    Ok(found.iter().any(|(path, _)| {
        let modified = fs::metadata(saved.join(path)).and_then(|meta| meta.modified()).ok();
        let seconds =
            modified.and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |at| at.as_secs());
        seconds as i64 > last
    }))
}

// ---------------------------------------------------------------- Archives

type Archive = ZipArchive<io::BufReader<File>>;

/// Open an archive and refuse anything strange before reading its content.
fn open(path: &Path) -> Result<Archive> {
    let mut archive = ZipArchive::new(io::BufReader::new(File::open(path)?)).map_err(zip_error)?;
    if archive.len() > MAX_FILES {
        return Err(Error::invalid("bad_archive", "The archive has too many files"));
    }
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(zip_error)?;
        if entry.is_symlink() || entry_path(&entry_name(&entry)?).is_none() {
            return Err(Error::invalid("bad_archive", "The archive has paths that are not allowed"));
        }
        total = total.saturating_add(entry.size());
    }
    if total > MAX_TOTAL {
        return Err(Error::invalid("bad_archive", "The archive is too big"));
    }
    Ok(archive)
}

fn entry_name<R: Read>(entry: &zip::read::ZipFile<'_, R>) -> Result<String> {
    entry.name().map(|name| name.into_owned()).map_err(zip_error)
}

/// A plain relative path, or nothing if it tries to go elsewhere. Archives
/// made on Windows may use backslashes.
fn entry_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(name.replace('\\', "/"));
    let plain = !name.contains('\0')
        && !name.contains(':')
        && path.components().all(|piece| matches!(piece, Component::Normal(_) | Component::CurDir));
    plain.then(|| path.components().filter(|piece| matches!(piece, Component::Normal(_))).collect())
}

fn is_allowed(path: &Path) -> bool {
    const ENDINGS: [&str; 7] = ["ark", "ark-journal", "arkprofile", "arktribe", "arktributetribe", "sav", "json"];
    path.extension()
        .and_then(|end| end.to_str())
        .is_some_and(|end| ENDINGS.iter().any(|allowed| end.eq_ignore_ascii_case(allowed)))
}

/// Write some entries under `target`. `place` says where each one goes.
fn extract(
    app: &App,
    archive: &mut Archive,
    target: &Path,
    place: impl Fn(&Path) -> Option<PathBuf>,
    progress: &Progress,
) -> Result<Vec<PathBuf>> {
    let mut wanted = Vec::new();
    let mut total = 0;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(zip_error)?;
        if entry.is_dir() {
            continue;
        }
        let Some(path) = entry_path(&entry_name(&entry)?).and_then(|path| place(&path)) else { continue };
        total += entry.size();
        wanted.push((index, path, entry.size()));
    }
    if game::disk_free(app) < total + (1 << 30) {
        return Err(Error::disk_full());
    }
    let (mut done, mut written) = (0, Vec::new());
    for (index, path, size) in wanted {
        let file = target.join(&path);
        fs::create_dir_all(file.parent().unwrap_or(target))?;
        let mut output = File::create_new(&file)?;
        // The declared size may be a lie; never write more than it says.
        let mut entry = archive.by_index(index).map_err(zip_error)?.take(size + 1);
        let copied = io::copy(&mut entry, &mut output)
            .map_err(|error| Error::invalid("bad_archive", format!("The archive is damaged: {error}")))?;
        if copied != size {
            return Err(Error::invalid("bad_archive", "The archive is damaged"));
        }
        done += size;
        if total > 20 << 20 {
            progress.percent(100.0 * done as f64 / total as f64);
        }
        written.push(path);
    }
    Ok(written)
}

/// Text of an INI inside the archive.
fn read_ini(archive: &mut Archive, name: &str) -> Result<Option<Ini>> {
    let Ok(entry) = archive.by_name(name) else { return Ok(None) };
    let mut raw = Vec::new();
    entry.take(4 << 20).read_to_end(&mut raw)?;
    Ok(ini::decode(&raw).map(|text| Ini::parse(&text)))
}

/// What a replacement is about to change and whether it was there before.
/// While this file exists the replacement is halfway.
const PLAN: &str = "plan.json";
type Plan = Vec<(PathBuf, bool)>;

/// Put extracted folders in place of the current ones, or leave everything as
/// it was. If the machine goes off in the middle, `recover` puts it back.
fn swap(app: &App, saved: &Path, staging: &Path, names: &[PathBuf]) -> Result<()> {
    let old = tempfile::Builder::new().prefix("replaced-").tempdir_in(saved.parent().unwrap_or(saved))?;
    let plan: Plan = names
        .iter()
        .map(|name| Ok((name.clone(), files::exists(&files::no_links(saved, name)?))))
        .collect::<Result<_>>()?;
    files::write(&old.path().join(PLAN), &serde_json::to_vec(&plan)?)?;
    // The new files must be on the disk before the old ones leave their place.
    rustix::fs::syncfs(File::open(old.path())?).map_err(io::Error::from)?;
    let result = (|| -> Result<()> {
        for (name, there) in &plan {
            let current = files::no_links(saved, name)?;
            if *there {
                let aside = old.path().join("old").join(name);
                fs::create_dir_all(aside.parent().unwrap_or(old.path()))?;
                fs::rename(&current, &aside)?;
            }
            let new = staging.join(name);
            if files::exists(&new) {
                fs::create_dir_all(current.parent().unwrap_or(saved))?;
                files::own_tree(app, &new)?;
                fs::rename(&new, &current)?;
                files::own(app, current.parent().unwrap_or(saved))?;
            }
        }
        Ok(fs::remove_file(old.path().join(PLAN))?)
    })();
    if result.is_err()
        && let Err(error) = undo(saved, old.path())
    {
        // Keep the folder: it holds the only copy.
        tracing::error!("could not put back {}: {error}", old.keep().display());
    }
    result
}

/// Put back what a replacement that did not finish had moved. It can be cut
/// too and done again.
fn undo(saved: &Path, old: &Path) -> Result<()> {
    let plan: Plan = match fs::read(old.join(PLAN)) {
        Ok(raw) => serde_json::from_slice(&raw)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    for (name, there) in plan.iter().rev() {
        let (current, aside) = (files::no_links(saved, name)?, old.join("old").join(name));
        let moved = files::exists(&aside);
        if (moved || !there) && files::exists(&current) {
            fs::remove_dir_all(&current).or_else(|_| fs::remove_file(&current))?;
        }
        if moved {
            fs::rename(aside, current)?;
        }
    }
    Ok(fs::remove_file(old.join(PLAN))?)
}

/// Finish what was halfway when the panel was cut off. Before anything else
/// starts: a server could be without its world.
pub fn recover(app: &App) {
    let folders = |path: PathBuf| fs::read_dir(path).into_iter().flatten().flatten();
    for server in folders(app.config.data_dir.join("servers")) {
        for entry in folders(server.path()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("replaced-") {
                let halfway = files::exists(&entry.path().join(PLAN));
                if let Err(error) = undo(&server.path().join("saved"), &entry.path()) {
                    tracing::error!("could not put back {}: {error}", entry.path().display());
                    continue;
                }
                if halfway {
                    tracing::warn!("{} has its world again: replacing it was cut", server.path().display());
                }
            } else if !["restoring-", "importing-", "counting-"].iter().any(|start| name.starts_with(start)) {
                continue;
            }
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    for server in folders(app.config.data_dir.join("backups")) {
        for entry in folders(server.path()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".partial") {
                let _ = fs::remove_file(entry.path());
            } else if name.starts_with("copying-") {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Stop the server, make a backup, let `work` replace the files, and leave it
/// as it was: running or stopped.
async fn replacing<Work>(app: &App, id: &str, progress: &Progress, work: Work) -> Result<()>
where
    Work: FnOnce(App, Server, Progress) -> Result<()> + Send + 'static,
{
    let running = app.engine.inspect_server(id).await?.is_some_and(|state: ContainerState| state.running);
    if running {
        // It stays wanted: if the panel is cut off it opens it on its return.
        servers::pause(app, id, progress).await?;
    }
    let result = async {
        make(app, id, Reason::BeforeRestore, "", progress).await?;
        progress.step("restore");
        let (owned, server, from) = (app.clone(), servers::get(app, id)?, progress.clone());
        tokio::task::spawn_blocking(move || work(owned, server, from)).await?
    }
    .await;
    servers::announce(app, &servers::get(app, id)?);
    // Also after an error: the old world is still there. Somebody may have
    // closed it by force meanwhile.
    if running && servers::get(app, id)?.desired {
        servers::start_now(app, id, progress).await?;
    }
    result
}

/// Open a backup after making sure that it is the one that was made.
pub fn check_file(file: &Path, expected: &str) -> Result<File> {
    let mut hash = Hashing { inner: io::sink(), hash: Sha256::new(), size: 0 };
    let mut open = File::open(file).map_err(|_| Error::not_found("Backup file"))?;
    io::copy(&mut open, &mut hash)?;
    if hex::encode(hash.hash.finalize()) != expected {
        return Err(Error::invalid("bad_archive", "The backup file is damaged"));
    }
    Ok(open)
}

/// Put the world of a server in another one that is stopped.
pub async fn copy_world_to(app: &App, from: &Server, to: &Server, progress: &Progress) -> Result<()> {
    if app.live.with(&from.id, |live| live.ready_at.is_some() && live.phase == crate::live::Phase::Running) {
        progress.step("save");
        servers::save_world(app, &from.id).await?;
    }
    let _one = app.backing_up.lock().await;
    progress.step("backup");
    let (app, from, to, progress) = (app.clone(), from.clone(), to.clone(), progress.clone());
    tokio::task::spawn_blocking(move || {
        let folder = folder(&app, &to.id);
        fs::create_dir_all(&folder)?;
        let work = tempfile::Builder::new().prefix("copying-").tempdir_in(folder)?;
        let file = work.path().join("world.zip");
        build(&app, &from, &file, &progress)?;
        progress.step("restore");
        apply_backup(&app, &to, &mut open(&file)?, false, &progress)
    })
    .await?
}

/// Everybody inside a backup. Blocking.
pub fn people(app: &App, server: &Server, backup: &str) -> Result<Vec<Person>> {
    let file = path(app, &get(app, &server.id, backup)?);
    if !files::exists(&file) {
        return Err(Error::not_found("Backup file"));
    }
    let mut archive = open(&file)?;
    let mut found = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(zip_error)?;
        let Some(path) = entry_path(&entry_name(&entry)?).filter(|path| people::Kind::of(path).is_some()) else {
            continue;
        };
        let mut raw = Vec::new();
        entry.take(people::MAX_FILE).read_to_end(&mut raw)?;
        found.extend(people::describe(app, server, &path, &raw)?);
    }
    Ok(found)
}

/// What to bring back: everything, or a single character or tribe.
#[derive(Default, Deserialize)]
pub struct Choice {
    /// Also the settings.
    #[serde(default)]
    pub settings: bool,
    #[serde(default)]
    pub only: Option<Wanted>,
}

pub fn restore(app: &App, id: &str, backup: &str, choice: Choice) -> Result<Operation> {
    let backup = get(app, id, backup)?;
    if choice.only.is_some() && backup.map != servers::get(app, id)?.config.map {
        return Err(Error::conflict("other_map", "The backup is from another map"));
    }
    let (owned, server) = (app.clone(), id.to_owned());
    ops::start(app, "restore", Some(id), |progress| async move {
        progress.step("check");
        let file = path(&owned, &backup);
        let expected = backup.sha256.clone();
        // The backup made before restoring could push this one out.
        let held = tokio::task::spawn_blocking(move || check_file(&file, &expected)).await??;
        let work = move |app: App, server: Server, progress: Progress| {
            use std::os::fd::AsRawFd;
            let mut archive = open(Path::new(&format!("/proc/self/fd/{}", held.as_raw_fd())))?;
            match &choice.only {
                Some(wanted) => apply_person(&app, &server, &mut archive, wanted, &progress),
                None => apply_backup(&app, &server, &mut archive, choice.settings, &progress),
            }
        };
        replacing(&owned, &server, &progress, work).await
    })
}

/// The rest of the world stays as it is.
fn apply_person(app: &App, server: &Server, archive: &mut Archive, wanted: &Wanted, progress: &Progress) -> Result<()> {
    let home = app.config.data_dir.join(servers::folder(&server.id));
    let staging = tempfile::Builder::new().prefix("restoring-").tempdir_in(&home)?;
    let place = |path: &Path| (path.starts_with(FOLDERS[0]) && wanted.is(path)).then(|| path.to_owned());
    let file = people::single(extract(app, archive, staging.path(), place, progress)?)?;
    swap(app, &home.join("saved"), staging.path(), &[file])
}

fn apply_backup(app: &App, server: &Server, archive: &mut Archive, settings: bool, progress: &Progress) -> Result<()> {
    let home = app.config.data_dir.join(servers::folder(&server.id));
    let staging = tempfile::Builder::new().prefix("restoring-").tempdir_in(&home)?;
    let written = extract(
        app,
        archive,
        staging.path(),
        |path| FOLDERS.iter().any(|name| path.starts_with(name)).then(|| path.to_owned()),
        progress,
    )?;
    for path in written.iter().filter(|path| path.extension().is_some_and(|end| end == "ark")) {
        check_world(&staging.path().join(path))?;
    }
    swap(app, &home.join("saved"), staging.path(), &FOLDERS.map(PathBuf::from))?;
    if settings {
        let read = |archive: &mut Archive, file: IniFile| read_ini(archive, &format!("Config/{}", file.name()));
        let (user, game) = (read(archive, IniFile::User)?, read(archive, IniFile::Game)?);
        apply_settings(app, server, user, game)?;
    }
    Ok(())
}

/// Use other INI files, keeping this server's passwords, name and ports.
pub fn apply_settings(app: &App, server: &Server, user: Option<Ini>, game: Option<Ini>) -> Result<()> {
    let mut content: Files = servers::read_files(app, &server.id)?;
    if let Some(mut user) = user {
        servers::keep_secrets(&content.user, &mut user);
        content.user = user;
    }
    if let Some(game) = game {
        content.game = game;
    }
    servers::write_enforced(app, server, content)
}

// ------------------------------------------------------------------ Imports

/// A world found in an uploaded file.
#[derive(Clone, Debug, Serialize)]
pub struct World {
    /// Path of the `.ark` inside the archive.
    pub path: String,
    /// `None` when the panel does not know the map.
    pub map: Option<&'static str>,
    pub file: String,
    pub size: u64,
    pub characters: usize,
    pub tribes: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Upload {
    pub id: String,
    pub worlds: Vec<World>,
    pub user_ini: Option<String>,
    pub game_ini: Option<String>,
}

pub fn uploads(app: &App) -> PathBuf {
    app.config.data_dir.join("imports")
}

fn upload_path(app: &App, id: &str) -> Result<PathBuf> {
    // Becomes part of a path, so only what `new_id` makes.
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::not_found("Upload"));
    }
    let path = uploads(app).join(id);
    if files::exists(&path) { Ok(path) } else { Err(Error::not_found("Upload")) }
}

pub fn discard(app: &App, id: &str) -> Result<()> {
    Ok(fs::remove_file(upload_path(app, id)?)?)
}

/// Remove uploads nobody finished importing.
pub fn clean(app: &App, older_than: Duration) {
    let Ok(entries) = fs::read_dir(uploads(app)) else { return };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age >= older_than));
        if old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn known_map(stem: &str) -> Option<&'static str> {
    let stem = stem.to_lowercase();
    let name = stem.strip_suffix("_wp").unwrap_or(&stem);
    catalog::MAPS.iter().find(|map| map.id.eq_ignore_ascii_case(name)).map(|map| map.id)
}

/// Look at an uploaded file without changing anything. Blocking.
pub fn analyze(app: &App, id: &str) -> Result<Upload> {
    let path = upload_path(app, id)?;
    let mut start = [0; 16];
    let read = File::open(&path)?.read(&mut start)?;
    if start == SQLITE {
        // A single world file, without characters.
        check_world(&path)?;
        let world = World {
            path: String::new(),
            map: None,
            file: String::new(),
            size: fs::metadata(&path)?.len(),
            characters: 0,
            tribes: 0,
        };
        return Ok(Upload { id: id.to_owned(), worlds: vec![world], user_ini: None, game_ini: None });
    }
    if read < 4 || &start[..2] != b"PK" {
        return Err(Error::invalid("bad_upload", "Upload a .zip archive or a .ark file"));
    }
    let mut archive = open(&path)?;
    let mut upload = Upload { id: id.to_owned(), worlds: Vec::new(), user_ini: None, game_ini: None };
    let mut people: HashMap<PathBuf, (usize, usize)> = HashMap::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(zip_error)?;
        let Some(path) = entry_path(&entry_name(&entry)?).filter(|_| !entry.is_dir()) else { continue };
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let parent = path.parent().unwrap_or(Path::new("")).to_owned();
        match path.extension().and_then(|end| end.to_str()).unwrap_or("").to_lowercase().as_str() {
            "ark" if !is_dated(&stem) => upload.worlds.push(World {
                path: entry_name(&entry)?,
                map: known_map(&stem),
                file: name,
                size: entry.size(),
                characters: 0,
                tribes: 0,
            }),
            "arkprofile" => people.entry(parent).or_default().0 += 1,
            "arktribe" => people.entry(parent).or_default().1 += 1,
            // The first one found: usually the only one.
            "ini" if name.eq_ignore_ascii_case(IniFile::User.name()) && upload.user_ini.is_none() => {
                upload.user_ini = Some(entry_name(&entry)?);
            }
            "ini" if name.eq_ignore_ascii_case(IniFile::Game.name()) && upload.game_ini.is_none() => {
                upload.game_ini = Some(entry_name(&entry)?);
            }
            _ => {}
        }
    }
    for world in &mut upload.worlds {
        let parent = entry_path(&world.path).and_then(|path| path.parent().map(Path::to_owned)).unwrap_or_default();
        (world.characters, world.tribes) = people.get(&parent).copied().unwrap_or_default();
    }
    if upload.worlds.is_empty() && upload.user_ini.is_none() && upload.game_ini.is_none() {
        return Err(Error::invalid("nothing_to_import", "There is no ARK world or configuration in the file"));
    }
    Ok(upload)
}

#[derive(Deserialize)]
pub struct Import {
    /// Path of the world to import, or none to bring only the settings.
    pub world: Option<String>,
    /// Map it belongs to, when the file does not say.
    pub map: Option<String>,
    #[serde(default)]
    pub settings: bool,
}

pub fn import(app: &App, id: &str, upload: &str, choice: Import) -> Result<Operation> {
    let file = upload_path(app, upload)?;
    let found = analyze(app, upload)?;
    let current = servers::get(app, id)?.config.map;
    let world = match &choice.world {
        None if !choice.settings => return Err(Error::invalid("nothing_to_import", "Choose what to import")),
        None => None,
        Some(path) => {
            let world =
                found.worlds.iter().find(|world| world.path == *path).ok_or_else(|| Error::not_found("World"))?;
            let map = world
                .map
                .or_else(|| choice.map.as_deref().and_then(known_map))
                .map(str::to_owned)
                // The map of a mod is only known by the server that has it.
                .or_else(|| choice.map.clone().filter(|map| *map == current))
                .ok_or_else(|| Error::invalid("bad_map", "Unknown map"))?;
            Some((world.clone(), map))
        }
    };
    let (owned, server) = (app.clone(), id.to_owned());
    ops::start(app, "import", Some(id), |progress| async move {
        let source = file.clone();
        let work = move |app: App, server: Server, progress: Progress| {
            apply_import(&app, server, &source, &found, world, choice.settings, &progress)
        };
        replacing(&owned, &server, &progress, work).await?;
        let _ = fs::remove_file(file);
        Ok(())
    })
}

fn apply_import(
    app: &App,
    mut server: Server,
    source: &Path,
    found: &Upload,
    world: Option<(World, String)>,
    settings: bool,
    progress: &Progress,
) -> Result<()> {
    let home = app.config.data_dir.join(servers::folder(&server.id));
    if let Some((world, map)) = &world {
        let folder = PathBuf::from(format!("SavedArks/{map}_WP"));
        let main = folder.join(format!("{map}_WP.ark"));
        let staging = tempfile::Builder::new().prefix("importing-").tempdir_in(&home)?;
        if world.path.is_empty() {
            fs::create_dir_all(staging.path().join(&folder))?;
            fs::copy(source, staging.path().join(&main))?;
        } else {
            let wanted = entry_path(&world.path).unwrap_or_default();
            let parent = wanted.parent().unwrap_or(Path::new("")).to_owned();
            let place = |path: &Path| {
                if path == wanted {
                    return Some(main.clone());
                }
                if *path == wanted.with_extension("ark-journal") {
                    return Some(main.with_extension("ark-journal"));
                }
                // Characters and tribes sit next to the world.
                let world = path.extension().is_some_and(|end| end == "ark" || end == "ark-journal");
                let name = path.file_name()?;
                (path.parent() == Some(&parent) && !world && is_allowed(path)).then(|| folder.join(name))
            };
            extract(app, &mut open(source)?, staging.path(), place, progress)?;
        }
        check_world(&staging.path().join(&main))?;
        swap(app, &home.join("saved"), staging.path(), &[folder])?;
        if server.config.map != *map {
            server.config.map = map.clone();
            server.config.map_mod = None;
            servers::save(app, &server)?;
        }
    }
    if settings && !found.worlds.iter().any(|world| world.path.is_empty()) {
        let mut archive = open(source)?;
        let mut read = |name: &Option<String>| match name {
            Some(name) => read_ini(&mut archive, name),
            None => Ok(None),
        };
        let (user, game) = (read(&found.user_ini)?, read(&found.game_ini)?);
        apply_settings(app, &server, user, game)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_files() {
        assert!(is_dated("TheIsland_WP_26.12.2026_04.52.34"));
        assert!(!is_dated("TheIsland_WP") && !is_dated("My_Map_2"));
        assert!(is_leftover("TheIsland_WP_AntiCorruptionBackup.bak") && !is_leftover("0002.arkprofile"));
        assert_eq!(known_map("scorchedearth_wp"), Some("ScorchedEarth"));
        assert_eq!(entry_path("a\\b/./c.ark"), Some("a/b/c.ark".into()));
        for bad in ["../a", "/etc/passwd", "a/../../b", "C:\\x", "..\\x", "a\0b"] {
            assert_eq!(entry_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_replacement_that_was_cut_is_undone() {
        let home = tempfile::tempdir().unwrap();
        let (saved, old) = (home.path().join("saved"), home.path().join("replaced-x"));
        let put = |path: PathBuf, text: &str| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        // Three folders: one replaced, one new and one that was still waiting.
        let plan: Plan = vec![("A".into(), true), ("B".into(), false), ("C".into(), true)];
        put(old.join(PLAN), &serde_json::to_string(&plan).unwrap());
        put(old.join("old/A/world"), "old");
        put(saved.join("A/world"), "new");
        put(saved.join("B/world"), "new");
        put(saved.join("C/world"), "old");
        undo(&saved, &old).unwrap();
        let read = |name: &str| fs::read_to_string(saved.join(name).join("world")).ok();
        assert_eq!([read("A"), read("B"), read("C")], [Some("old".into()), None, Some("old".into())]);
        // Without the plan it had finished.
        put(old.join("old/A/world"), "older");
        undo(&saved, &old).unwrap();
        assert_eq!(read("A").as_deref(), Some("old"));
    }

    #[test]
    fn damaged_worlds_are_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.ark");
        fs::write(&path, "short").unwrap();
        assert_eq!(check_world(&path).unwrap_err().code, "damaged_world");
        fs::remove_file(&path).unwrap();
        let world = Connection::open(&path).unwrap();
        world.execute_batch("CREATE TABLE a (x); INSERT INTO a VALUES (zeroblob(100000));").unwrap();
        drop(world);
        check_world(&path).unwrap();
        let mut raw = fs::read(&path).unwrap();
        raw[4096..8192].fill(0xaa);
        fs::write(&path, raw).unwrap();
        assert_eq!(check_world(&path).unwrap_err().code, "damaged_world");
    }
}
