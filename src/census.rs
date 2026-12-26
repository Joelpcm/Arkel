//! Which creatures a map has, read from its saved world.
//!
//! A world is an SQLite database with a row for each object. In `SaveHeader`
//! is the table of names that the objects refer to by number. An object starts
//! with its class and continues with its properties, each with its type and
//! size, so those that do not matter can be skipped. A creature has its level
//! in another object, the one of its status.

use crate::{
    app::App,
    backup,
    classes::{self, Bytes},
    db::now,
    error::{Error, Result},
    files, game,
    servers::{self, NEARLY_FULL, Server},
};
use rusqlite::{Connection, OpenFlags, params};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

const DAY: i64 = 86_400;
/// How far back the panel remembers what there was.
const KEEP: i64 = 30 * DAY;
/// A census is not compared with another of the same day.
const APART: i64 = 20 * 3600;
/// Wild ones shown of a species, the highest levels first.
const MOST: usize = 3000;

// ------------------------------------------------------------- Saved world

type Names = HashMap<u32, String>;

/// The versions before 14 write the properties in another way.
fn names(header: &[u8]) -> Option<Names> {
    let version = u16::from_le_bytes(header.get(..2)?.try_into().ok()?);
    if version < 14 {
        return None;
    }
    let start = Bytes(header.get(10..)?).number()?;
    let mut bytes = Bytes(header.get(start as usize..)?);
    let count = bytes.number()?;
    (0..count).map(|_| Some((bytes.number()?, bytes.text()?))).collect()
}

struct Object<'a> {
    bytes: Bytes<'a>,
    names: &'a Names,
}

struct Property<'a> {
    name: &'a str,
    kind: &'a str,
    flags: u8,
    value: &'a [u8],
}

impl<'a> Object<'a> {
    /// After the class, which has been read already.
    fn open(raw: &'a [u8], names: &'a Names) -> Option<Self> {
        let mut bytes = Bytes(raw.get(12..)?);
        for _ in 0..bytes.number()? {
            bytes.text()?;
        }
        bytes.take(6)?;
        Some(Self { bytes, names })
    }
    fn name(&mut self) -> Option<&'a str> {
        let name = self.names.get(&self.bytes.number()?)?;
        self.bytes.take(4)?;
        Some(name)
    }
    /// A type can contain others: `ArrayProperty<StructProperty<Vector>>`.
    fn kind(&mut self, depth: u8) -> Option<&'a str> {
        let name = self.name()?;
        let inside = self.bytes.number()?;
        if depth == 0 || inside > 8 {
            return None;
        }
        for _ in 0..inside {
            self.kind(depth - 1)?;
        }
        Some(name)
    }
    fn property(&mut self) -> Option<Option<Property<'a>>> {
        let name = self.name()?;
        if name == "None" {
            return Some(None);
        }
        let kind = self.kind(8)?;
        let size = self.bytes.number()?;
        let flags = self.bytes.take(1)?[0];
        // Place in a list, identifier, and extensions that are never there.
        if flags & 1 != 0 {
            self.bytes.take(4)?;
        }
        if flags & 2 != 0 {
            self.bytes.take(16)?;
        }
        if flags & 4 != 0 {
            return None;
        }
        Some(Some(Property { name, kind, flags, value: self.bytes.take(size as usize)? }))
    }
    fn each(mut self, mut run: impl FnMut(Property<'a>)) -> Option<()> {
        while let Some(property) = self.property()? {
            run(property);
        }
        Some(())
    }
}

impl Property<'_> {
    fn yes(&self) -> bool {
        self.kind == "BoolProperty" && self.flags & 0x10 != 0
    }
    fn number(&self) -> i64 {
        match *self.value {
            [a] => a.into(),
            [a, b] => u16::from_le_bytes([a, b]).into(),
            [a, b, c, d] => i32::from_le_bytes([a, b, c, d]).into(),
            _ => 0,
        }
    }
    fn text(&self) -> Option<String> {
        Bytes(self.value).text().map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
    }
    fn place(&self) -> Option<[f64; 3]> {
        let (parts, _) = self.value.as_chunks::<8>();
        let [x, y, z] = *parts else { return None };
        let place = [x, y, z].map(f64::from_le_bytes);
        place.iter().all(|part| part.is_finite()).then_some(place)
    }
}

// ------------------------------------------------------------------ Census

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Creature {
    #[serde(skip)]
    class: String,
    pub level: u32,
    pub female: bool,
    pub baby: bool,
    /// Latitude and longitude, as the GPS of the game shows them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 2]>,
    #[serde(skip)]
    pub tamed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tribe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

/// The corners of each official map: west, east, north and south.
fn corners(map: &str, height: f64) -> Option<[f64; 4]> {
    let square = |side: f64| Some([-side, side, -side, side]);
    match map {
        "TheIsland" | "Extinction" => square(342_900.),
        "ScorchedEarth" => Some([-393_650., 393_750., -393_650., 393_750.]),
        "TheCenter" => Some([-524_364., 513_040., -337_215., 700_189.]),
        "Aberration" => square(400_000.),
        "Ragnarok" => square(655_000.),
        "Valguero" | "LostColony" => square(408_000.),
        "Astraeos" => square(800_000.),
        // The ocean is above the other places and has its own coordinates.
        "Genesis" => square(if height >= 129_392. { 1_107_500. } else { 410_000. }),
        "Dragontopia" => square(1_900_000.),
        _ => None,
    }
}

fn gps(map: &str, [x, y, z]: [f64; 3]) -> Option<[f32; 2]> {
    let [west, east, north, south] = corners(map, z)?;
    let share = |value: f64, start: f64, end: f64| ((value - start) / (end - start) * 1000.).round() as f32 / 10.;
    Some([share(y, north, south), share(x, west, east)])
}

type Id = [u8; 16];

/// `/Game/PrimalEarth/Dinos/Dodo/Dodo_Character_BP.Dodo_Character_BP_C`
fn stem(class: &str) -> &str {
    class.rsplit('.').next().unwrap_or(class)
}

fn creature(raw: &[u8], names: &Names, map: &str, class: &str) -> Option<(Option<Id>, Option<Creature>)> {
    let mut found = Creature {
        class: stem(class).to_owned(),
        level: 1,
        female: false,
        baby: false,
        at: None,
        tamed: false,
        name: None,
        tribe: None,
        owner: None,
    };
    let (mut status, mut dead, mut real) = (None, false, false);
    Object::open(raw, names)?.each(|property| match property.name {
        "DinoID1" => real = true,
        "MyCharacterStatusComponent" => status = property.value.last_chunk().copied(),
        "bIsFemale" => found.female = property.yes(),
        "bIsBaby" => found.baby = property.yes(),
        "bIsDead" => dead = property.yes(),
        "SavedBaseWorldLocation" => found.at = property.place().and_then(|place| gps(map, place)),
        "TamedTimeStamp" | "TamingTeamID" => found.tamed = true,
        "TamedName" => found.name = property.text(),
        "TribeName" => found.tribe = property.text(),
        "OwningPlayerName" | "TamerString" if found.owner.is_none() => found.owner = property.text(),
        _ => (),
    })?;
    Some((status, (real && !dead).then_some(found)))
}

fn level(raw: &[u8], names: &Names) -> Option<u32> {
    let (mut base, mut extra) = (1, 0);
    Object::open(raw, names)?.each(|property| match property.name {
        "BaseCharacterLevel" => base = property.number(),
        "ExtraCharacterLevel" => extra = property.number(),
        _ => (),
    })?;
    u32::try_from(base + extra).ok()
}

/// Every creature of a world, and how many could not be understood.
fn count(world: &Path, map: &str) -> Result<(Vec<Creature>, u32)> {
    let unknown = || Error::conflict("world_unknown", "This version of the game saves its worlds in another way");
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(world, flags)?;
    db.execute_batch("PRAGMA trusted_schema = OFF;")?;
    let tables: u32 = db.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name IN ('game', 'custom')",
        [],
        |row| row.get(0),
    )?;
    if tables != 2 {
        return Err(unknown());
    }
    let header: Vec<u8> = db
        .query_row("SELECT value FROM custom WHERE key = 'SaveHeader'", [], |row| row.get(0))
        .map_err(|_| unknown())?;
    let names = names(&header).ok_or_else(unknown)?;
    let (mut found, mut levels, mut lost) = (Vec::new(), HashMap::new(), 0);
    let mut all = db.prepare("SELECT key, value FROM game")?;
    let mut rows = all.query([])?;
    while let Some(row) = rows.next()? {
        let (Ok(key), Ok(raw)) = (row.get_ref(0)?.as_blob(), row.get_ref(1)?.as_blob()) else { continue };
        let Some(class) = Bytes(raw).number().and_then(|id| names.get(&id)) else { continue };
        if class.contains("DinoCharacterStatus") {
            // The level is not worth losing the creature.
            if let (Ok(id), Some(level)) = (Id::try_from(key), level(raw, &names)) {
                levels.insert(id, level);
            }
        } else if stem(class).contains("_Character") {
            match creature(raw, &names, map, class) {
                Some((status, Some(creature))) => found.push((status, creature)),
                Some(_) => (),
                None => lost += 1,
            }
        }
    }
    let known = |(status, mut creature): (Option<Id>, Creature)| {
        if let Some(level) = status.and_then(|id| levels.get(&id)) {
            creature.level = *level;
        }
        creature
    };
    Ok((found.into_iter().map(known).collect(), lost))
}

// ------------------------------------------------------------------- Panel

pub struct Census {
    server: String,
    stamp: (SystemTime, u64),
    pub saved_at: i64,
    creatures: Vec<Creature>,
    lost: u32,
}

#[derive(Default)]
pub struct Cache {
    /// While one is being made the others wait for it.
    latest: tokio::sync::Mutex<Option<Arc<Census>>>,
    /// When a server could not be counted, not to insist all day.
    failed: parking_lot::Mutex<HashMap<String, i64>>,
}

fn world(app: &App, server: &Server) -> Result<Option<(PathBuf, (SystemTime, u64))>> {
    let saved = app.config.data_dir.join(servers::folder(&server.id)).join("saved");
    let map = &server.config.map;
    let path = files::no_links(&saved, Path::new(&format!("SavedArks/{map}_WP/{map}_WP.ark")))?;
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => Ok(Some((path, (meta.modified()?, meta.len())))),
        _ => Ok(None),
    }
}

/// What there is in the saved world, if the server has one.
pub async fn read(app: &App, server: &Server) -> Result<Option<Arc<Census>>> {
    let mut cache = app.census.latest.lock().await;
    let Some((path, stamp)) = world(app, server)? else { return Ok(None) };
    if let Some(census) = cache.as_ref().filter(|census| census.server == server.id && census.stamp == stamp) {
        return Ok(Some(census.clone()));
    }
    *cache = None;
    if game::disk_free(app) < stamp.1 * 2 + NEARLY_FULL {
        return Err(Error::disk_full());
    }
    let home = app.config.data_dir.join(servers::folder(&server.id));
    let map = server.config.map.clone();
    let (creatures, lost) = tokio::task::spawn_blocking(move || {
        // The game writes in the world at any moment: count on a copy.
        let copy = tempfile::Builder::new().prefix("counting-").tempdir_in(home)?;
        let copied = copy.path().join("world.ark");
        backup::copy_world(&path, &copied)?;
        count(&copied, &map)
    })
    .await
    .map_err(|error| Error::internal(error.to_string()))??;
    let saved_at = stamp.0.duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64);
    let census = Arc::new(Census { server: server.id.clone(), stamp, saved_at, creatures, lost });
    remember(app, server, &census)?;
    *cache = Some(census.clone());
    Ok(Some(census))
}

impl Census {
    /// How many wild ones there are of each class.
    fn wild(&self) -> BTreeMap<&str, u32> {
        let mut wild = BTreeMap::new();
        for creature in self.creatures.iter().filter(|creature| !creature.tamed) {
            *wild.entry(creature.class.as_str()).or_default() += 1;
        }
        wild
    }
}

/// One a day is enough to see what changes.
fn remember(app: &App, server: &Server, census: &Census) -> Result<()> {
    let wild = serde_json::to_string(&census.wild())?;
    app.db.with(|c| {
        c.execute(
            "INSERT INTO census (server_id, map, saved_at, wild)
             SELECT ?1, ?2, ?3, ?4 WHERE NOT EXISTS (
                 SELECT 1 FROM census WHERE server_id = ?1 AND map = ?2 AND saved_at > ?3 - ?5
             )",
            params![server.id, server.config.map, census.saved_at, wild, APART],
        )?;
        c.execute("DELETE FROM census WHERE server_id = ?1 AND saved_at < ?2", params![server.id, now() - KEEP])
    })?;
    Ok(())
}

/// The earlier ones, the latest first.
fn earlier(app: &App, server: &Server, before: i64) -> Result<Vec<(i64, BTreeMap<String, u32>)>> {
    let rows = app.db.with(|c| {
        c.prepare("SELECT saved_at, wild FROM census WHERE server_id = ?1 AND map = ?2 AND saved_at <= ?3 ORDER BY saved_at DESC")?
            .query_map(params![server.id, server.config.map, before], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()
    })?;
    rows.into_iter().map(|(at, wild)| Ok((at, serde_json::from_str(&wild)?))).collect()
}

#[derive(Debug, Serialize)]
pub struct Species {
    class: String,
    name: String,
    wild: u32,
    tamed: u32,
    /// Highest level among the wild ones.
    top: u32,
    /// Wild ones in the census it is compared with.
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct Gone {
    class: String,
    name: String,
    seen_at: i64,
    count: u32,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    saved_at: i64,
    /// When the census it is compared with was saved.
    compared: Option<i64>,
    wild: u32,
    tamed: u32,
    /// Creatures that could not be read.
    lost: u32,
    species: Vec<Species>,
    /// Those there were in the last month and are no longer there.
    gone: Vec<Gone>,
}

pub async fn summary(app: &App, server: &Server) -> Result<Option<Summary>> {
    let Some(census) = read(app, server).await? else { return Ok(None) };
    let earlier = earlier(app, server, census.saved_at - APART)?;
    let mut species: BTreeMap<&str, Species> = BTreeMap::new();
    for creature in &census.creatures {
        let entry = species.entry(&creature.class).or_insert_with(|| Species {
            class: creature.class.clone(),
            name: classes::creature(&creature.class),
            wild: 0,
            tamed: 0,
            top: 0,
            before: earlier.first().map(|(_, wild)| wild.get(&creature.class).copied().unwrap_or(0)),
        });
        if creature.tamed {
            entry.tamed += 1;
        } else {
            entry.wild += 1;
            entry.top = entry.top.max(creature.level);
        }
    }
    let mut gone: BTreeMap<&str, Gone> = BTreeMap::new();
    for (seen_at, wild) in &earlier {
        for (class, count) in
            wild.iter().filter(|(class, _)| species.get(class.as_str()).is_none_or(|now| now.wild == 0))
        {
            let (class, name) = (class.as_str(), classes::creature(class));
            gone.entry(class).or_insert(Gone { class: class.to_owned(), name, seen_at: *seen_at, count: *count });
        }
    }
    let (mut species, mut gone) = (species.into_values().collect::<Vec<_>>(), gone.into_values().collect::<Vec<_>>());
    species.sort_by(|a, b| b.wild.cmp(&a.wild).then_with(|| a.name.cmp(&b.name)));
    gone.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    Ok(Some(Summary {
        saved_at: census.saved_at,
        compared: earlier.first().map(|(at, _)| *at),
        wild: species.iter().map(|one| one.wild).sum(),
        tamed: species.iter().map(|one| one.tamed).sum(),
        lost: census.lost,
        species,
        gone,
    }))
}

#[derive(Debug, Serialize)]
pub struct Detail {
    wild: Vec<Creature>,
    tamed: Vec<Creature>,
}

/// Each one of a species. Where the tamed ones are gives away the bases, so
/// only those who can give orders to the game see it.
pub async fn detail(app: &App, server: &Server, class: &str, bases: bool) -> Result<Detail> {
    let census = read(app, server).await?.ok_or_else(|| Error::not_found("World"))?;
    let (mut tamed, mut wild): (Vec<_>, Vec<_>) = census
        .creatures
        .iter()
        .filter(|creature| creature.class == class)
        .cloned()
        .partition(|creature| creature.tamed);
    wild.sort_by_key(|creature| std::cmp::Reverse(creature.level));
    wild.truncate(MOST);
    tamed.sort_by(|a, b| a.tribe.cmp(&b.tribe).then(b.level.cmp(&a.level)));
    if !bases {
        tamed.iter_mut().for_each(|creature| creature.at = None);
    }
    Ok(Detail { wild, tamed })
}

/// Count once a day even if nobody looks, to be able to tell what changes.
/// One server each time.
pub async fn look(app: &App) -> Result<()> {
    if app.census.latest.try_lock().is_err() {
        return Ok(());
    }
    for server in servers::list(app)? {
        if app.census.failed.lock().get(&server.id).is_some_and(|at| now() - at < DAY) {
            continue;
        }
        let last: Option<i64> = app.db.with(|c| {
            c.query_row(
                "SELECT max(saved_at) FROM census WHERE server_id = ?1 AND map = ?2",
                params![server.id, server.config.map],
                |row| row.get(0),
            )
        })?;
        let Some((_, (saved, _))) = world(app, &server)? else { continue };
        let saved = saved.duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64);
        if last.is_none_or(|last| saved - last >= DAY) {
            if let Err(error) = read(app, &server).await {
                app.census.failed.lock().insert(server.id.clone(), now());
                return Err(error);
            }
            break;
        }
    }
    Ok(())
}
