//! What there is in the installed game: engrams, items, creatures, supply
//! crates and spawn areas, read from the index of its packages. Mods too.
//! That way the lists always match the version each server has.

use crate::{app::App, error::Result, servers};
use parking_lot::Mutex;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
    time::SystemTime,
};

const MAGIC: &[u8; 16] = b"-==--==--==--==-";
const NONE: u32 = u32::MAX;
/// The biggest index of the game has 19 MB.
const MAX_INDEX: u64 = 256 << 20;
const MAX_PACKAGES: usize = 500;

// ---------------------------------------------------------- Package index

/// Reads numbers and texts from bytes that may be wrong.
pub(crate) struct Bytes<'a>(pub &'a [u8]);

impl<'a> Bytes<'a> {
    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (start, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(start)
    }
    pub fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn rows<const N: usize>(&mut self) -> Option<Vec<[u32; N]>> {
        let count = self.number()? as usize;
        let mut rows = Bytes(self.take(count.checked_mul(4 * N)?)?);
        (0..count)
            .map(|_| {
                let mut row = [0; N];
                for value in &mut row {
                    *value = rows.number()?;
                }
                Some(row)
            })
            .collect()
    }
    /// A length, negative for UTF-16, and the text with a zero at the end.
    pub fn text(&mut self) -> Option<String> {
        let length = self.number()? as i32;
        let text = if length < 0 {
            let raw = self.take(length.unsigned_abs().checked_mul(2)? as usize)?;
            let units: Vec<u16> = raw.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
            String::from_utf16_lossy(&units)
        } else {
            String::from_utf8_lossy(self.take(length as usize)?).into_owned()
        };
        Some(text.trim_end_matches('\0').to_owned())
    }
}

/// Where the list of files is inside a `.utoc`.
fn find_index(header: &[u8]) -> Option<(u64, u64)> {
    let mut bytes = Bytes(header);
    if bytes.take(16)? != MAGIC {
        return None;
    }
    let at = |offset: usize| Bytes(header.get(offset..)?).number().map(u64::from);
    let (size, entries, blocks, block, methods, method, index) =
        (at(20)?, at(24)?, at(28)?, at(32)?, at(36)?, at(40)?, at(48)?);
    let flags = *header.get(80)?;
    // Encrypted, or without a list.
    if flags & 2 != 0 || index == 0 || index > MAX_INDEX {
        return None;
    }
    // Identifiers and offsets, seeds of the hash, blocks and their methods.
    let start = size + entries * 22 + (at(84)? + at(96)?) * 4 + blocks * block + methods * method;
    Some((start, index))
}

fn list(index: &[u8]) -> Option<Vec<String>> {
    let mut bytes = Bytes(index);
    let mount = bytes.text()?;
    // Name, first child, next sibling and first file.
    let folders = bytes.rows::<4>()?;
    // Name, next file and where it is.
    let files = bytes.rows::<3>()?;
    let count = bytes.number()?;
    let names = (0..count).map(|_| bytes.text()).collect::<Option<Vec<_>>>()?;

    let mut found = Vec::new();
    let mut visited = 0;
    let mut pending = vec![(0_u32, mount)];
    while let Some((folder, base)) = pending.pop() {
        let [name, child, sibling, mut file] = *folders.get(folder as usize)?;
        visited += 1;
        // A wrong index could go round in circles.
        if visited > folders.len() {
            return None;
        }
        if sibling != NONE {
            pending.push((sibling, base.clone()));
        }
        let path = if name == NONE { base } else { format!("{base}{}/", names.get(name as usize)?) };
        while file != NONE {
            let [name, next, _] = *files.get(file as usize)?;
            found.push(format!("{path}{}", names.get(name as usize)?));
            if found.len() > files.len() {
                return None;
            }
            file = next;
        }
        if child != NONE {
            pending.push((child, path));
        }
    }
    Some(found)
}

/// Every file inside a package.
fn contents(path: &Path) -> std::io::Result<Vec<String>> {
    let mut file = File::open(path)?;
    let mut header = [0; 144];
    file.read_exact(&mut header)?;
    let Some((start, size)) = find_index(&header) else { return Ok(Vec::new()) };
    let read = |file: &mut File, start: u64| -> std::io::Result<Vec<u8>> {
        file.seek(SeekFrom::Start(start))?;
        let mut index = Vec::new();
        file.take(size).read_to_end(&mut index)?;
        Ok(index)
    };
    let mut start = start;
    // Signed packages have the signatures in between.
    if header[80] & 4 != 0 {
        file.seek(SeekFrom::Start(start))?;
        let mut hash = [0; 4];
        file.read_exact(&mut hash)?;
        let blocks = u64::from(u32::from_le_bytes([header[28], header[29], header[30], header[31]]));
        start += 4 + 2 * u64::from(u32::from_le_bytes(hash)) + 20 * blocks;
    }
    Ok(list(&read(&mut file, start)?).unwrap_or_default())
}

// ---------------------------------------------------------------- Classes

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Engrams,
    Items,
    Creatures,
    Crates,
    Areas,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Class {
    /// As the settings of the game name it.
    pub class: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub es: Option<String>,
    /// Map, expansion or mod it comes from.
    pub from: String,
    /// Kind of item, such as `Armor`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Name that creatures of the same family share.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<&'static str>,
    /// Of an item, what the commands that give it ask for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blueprint: Option<String>,
}

pub type Classes = BTreeMap<Kind, Vec<Class>>;

type Names = HashMap<&'static str, (&'static str, Option<&'static str>)>;

fn names(text: &'static str) -> Names {
    let line = |line: &'static str| {
        let mut parts = line.split('|');
        let (key, name) = (parts.next()?, parts.next()?);
        Some((key, (name, parts.next().filter(|text| !text.is_empty()))))
    };
    text.lines().filter_map(line).collect()
}

/// Class, name and family.
static CREATURES: LazyLock<Names> = LazyLock::new(|| names(include_str!("names/creatures.txt")));
/// Class and names.
static CRATES: LazyLock<Names> = LazyLock::new(|| names(include_str!("names/crates.txt")));
/// Spawn areas, without what all of them share.
static AREAS: LazyLock<Names> = LazyLock::new(|| names(include_str!("names/areas.txt")));
/// End of the class, shared by an item and its engram, and its names.
static ITEMS: LazyLock<Names> = LazyLock::new(|| names(include_str!("names/items.txt")));

/// `MetalPick_Large` is `Metal Pick Large`.
fn words(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut text = String::new();
    for (index, &letter) in letters.iter().enumerate() {
        if letter == '_' {
            text.push(' ');
            continue;
        }
        let before = index.checked_sub(1).map(|index| letters[index]);
        let after = letters.get(index + 1);
        let starts = letter.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || before.is_numeric()
                    || (before.is_uppercase() && after.is_some_and(|after| after.is_lowercase()))
            });
        if starts {
            text.push(' ');
        }
        text.push(letter);
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Name of a creature from its class, with or without `_C`.
pub fn creature(class: &str) -> String {
    let stem = class.strip_suffix("_C").unwrap_or(class);
    match CREATURES.get(stem) {
        Some((name, _)) => (*name).to_owned(),
        None => words(&stem.replace("_Character", "").replace("_BP", "")),
    }
}

/// Things of the engine that share names with the ones wanted.
const OTHERS: [&str; 16] = [
    "T_",
    "M_",
    "MI_",
    "SM_",
    "SK_",
    "P_",
    "NS_",
    "NE_",
    "BP_Icon",
    "Curve_",
    "LootItemSet_",
    "ABP_",
    "AnimBP_",
    "Icon_",
    "MIC_",
    "S_",
];

fn origin(path: &str) -> Option<String> {
    let (before, inside) = path.split_once("/Content/")?;
    let mut folders = inside.split('/');
    let folder = match before.rsplit_once('/') {
        // A mod that the server has downloaded.
        Some((parent, name)) if parent.ends_with("Mods") => name,
        _ => match folders.next()? {
            "Mods" | "Packs" => folders.next()?,
            folder => folder,
        },
    };
    Some(match folder {
        "PrimalEarth" => "ARK".to_owned(),
        "ASA" => "Ascended".to_owned(),
        "EndGame" => "Tek Cave".to_owned(),
        "Genesis2" => "Genesis 2".to_owned(),
        "LostIsland" => "Lost Island".to_owned(),
        folder => words(folder),
    })
}

/// `/Game/PrimalEarth/X/PrimalItem_A.PrimalItem_A`: the game's own things are
/// under `/Game`, and those of a mod under its name.
fn blueprint(path: &str, stem: &str) -> Option<String> {
    let (before, inside) = path.split_once("/Content/")?;
    let root = match before.rsplit_once('/') {
        Some((parent, name)) if parent.ends_with("Mods") => name,
        _ => "Game",
    };
    let folder = inside.strip_suffix(".uasset")?;
    Some(format!("/{root}/{folder}.{stem}"))
}

/// Names of an item or its engram, which end the same.
fn item(end: &str) -> (String, Option<String>) {
    if let Some((name, es)) = ITEMS.get(end) {
        return ((*name).to_owned(), es.map(str::to_owned));
    }
    let plain = words(end);
    if let Some(egg) = end.strip_prefix("Egg_") {
        let (egg, es) = match egg.replace("_Fertilized", "") {
            rest if rest == egg => (format!("{} Egg", words(egg)), format!("Huevo de {}", words(egg))),
            rest => (format!("Fertilized {} Egg", words(&rest)), format!("Huevo fertilizado de {}", words(&rest))),
        };
        return (egg, Some(es));
    }
    // `Saddle_Rex_Platform` and `RexSaddle_Platform`.
    if plain.starts_with("Saddle ") || plain.contains(" Saddle") {
        let mut rest: Vec<&str> = plain.split(' ').filter(|word| *word != "Saddle").collect();
        let mut kind = "";
        for special in ["Platform", "Tek"] {
            if let Some(at) = rest.iter().position(|word| *word == special) {
                rest.remove(at);
                kind = special;
            }
        }
        let who = rest.join(" ");
        return match kind {
            "Platform" => (format!("{who} Platform Saddle"), Some(format!("Silla con plataforma de {who}"))),
            "Tek" => (format!("{who} Tek Saddle"), Some(format!("Silla Tek de {who}"))),
            _ => (format!("{who} Saddle"), Some(format!("Silla de {who}"))),
        };
    }
    (plain, None)
}

fn describe(path: &str) -> Option<(Kind, Class)> {
    let (_, file) = path.rsplit_once('/')?;
    let stem = file.strip_suffix(".uasset")?;
    if path.contains("ModTemplates")
        || stem.contains("UnlockedCosmetic")
        || stem.ends_with("CtrlRig")
        || stem.ends_with("AnimBP")
        || OTHERS.iter().any(|other| stem.starts_with(other))
    {
        return None;
    }
    let class = |name: String, es, group, tag| {
        Some(Class { class: format!("{stem}_C"), name, es, from: origin(path)?, group, tag, blueprint: None })
    };
    if let Some(end) = stem.strip_prefix("EngramEntry_") {
        let (name, es) = item(end);
        return Some((Kind::Engrams, class(name, es, None, None)?));
    }
    if let Some(rest) = stem.strip_prefix("PrimalItem") {
        let (group, end) = rest.split_once('_')?;
        // Some weapons are `PrimalItem_WeaponBow`.
        let (group, end) = match end.strip_prefix("Weapon") {
            Some(end) if group.is_empty() && !end.is_empty() => ("Weapon", end),
            _ => (group, end),
        };
        let (name, es) = item(end.trim_start_matches('_'));
        let group = (!group.is_empty()).then(|| words(group));
        // Artifacts only have a number.
        let name = match &group {
            Some(group) if name.starts_with(|letter: char| letter.is_ascii_digit()) => format!("{group} {name}"),
            _ => name,
        };
        let made = Class { blueprint: blueprint(path, stem), ..class(name, es, group, None)? };
        return Some((Kind::Items, made));
    }
    if stem.contains("DinoSpawnEntries") {
        let name = words(&stem.replace("DinoSpawnEntries", "_"));
        let (name, es) = match AREAS.get(stem.trim_start_matches("DinoSpawnEntries").trim_start_matches('_')) {
            Some((name, es)) => ((*name).to_owned(), es.map(str::to_owned)),
            None if name.is_empty() => (words(stem), None),
            None => (name, None),
        };
        return Some((Kind::Areas, class(name, es, None, None)?));
    }
    if ["SupplyCrate", "SupplyCreate", "ArtifactCrate"].iter().any(|part| stem.contains(part)) {
        // Explosions, models, sounds and animations are not crates.
        const PARTS: [&str; 10] =
            ["Explo", "Spawn", "Icon", "Destr", "Emitter", "Material", "FlyBy", "BaseBP", "InventoryBP", "MT_"];
        const ENDS: [&str; 10] =
            ["_Idle", "_Land", "_Open", "_Physics", "_Skeleton", "_Layered", "_N", "_BC", "_BASE", "_Test"];
        if PARTS.iter().any(|part| stem.contains(part)) || ENDS.iter().any(|end| stem.ends_with(end)) {
            return None;
        }
        let (name, es) = match CRATES.get(stem) {
            Some((name, es)) => ((*name).to_owned(), es.map(str::to_owned)),
            None => (words(stem), None),
        };
        return Some((Kind::Crates, class(name, es, None, None)?));
    }
    if stem.contains("_Character") && (path.contains("Dino") || path.contains("Boss") || CREATURES.contains_key(stem)) {
        if ["_Interface", "AnimB", "_Anim", "Settings", "Status", "_Skeleton", "_Physics"]
            .iter()
            .any(|part| stem.contains(part))
        {
            return None;
        }
        let tag = CREATURES.get(stem).and_then(|(_, tag)| *tag);
        return Some((Kind::Creatures, class(creature(stem), None, None, tag)?));
    }
    None
}

// ------------------------------------------------------------------ Cache

type Found = Arc<Vec<(Kind, Class)>>;

/// Classes of each package, while it does not change.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<PathBuf, (SystemTime, u64, Found)>>);

impl Cache {
    fn read(&self, path: &Path) -> std::io::Result<Found> {
        let meta = std::fs::metadata(path)?;
        let (changed, size) = (meta.modified()?, meta.len());
        if let Some((before, length, read)) = self.0.lock().get(path)
            && (*before, *length) == (changed, size)
        {
            return Ok(read.clone());
        }
        let read: Found = Arc::new(contents(path)?.iter().filter_map(|path| describe(path)).collect());
        let mut cache = self.0.lock();
        cache.retain(|path, _| path.exists());
        cache.insert(path.to_owned(), (changed, size, read.clone()));
        Ok(read)
    }
}

/// Packages under a folder, without following links.
fn packages(folder: &Path, depth: u8, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let path = entry.path();
        if kind.is_dir() && depth > 0 {
            packages(&path, depth - 1, found);
        } else if kind.is_file() && path.extension().is_some_and(|end| end == "utoc") && found.len() < MAX_PACKAGES {
            found.push(path);
        }
    }
}

/// Everything a server knows: the game and the mods it has downloaded.
/// Empty until the game is installed. It reads files, so not from async code.
pub fn all(app: &App, server: &str) -> Result<Classes> {
    let data = &app.config.data_dir;
    let mut found = Vec::new();
    packages(&data.join("server/ShooterGame/Content/Paks"), 0, &mut found);
    packages(&data.join(servers::folder(server)).join("mods/Mods"), 6, &mut found);
    found.sort();
    let mut classes = Classes::new();
    for path in found {
        match app.classes.read(&path) {
            Ok(read) => read.iter().cloned().for_each(|(kind, class)| classes.entry(kind).or_default().push(class)),
            Err(error) => tracing::warn!("{}: {error}", path.display()),
        }
    }
    for list in classes.values_mut() {
        list.sort_by(|a, b| a.class.cmp(&b.class));
        list.dedup_by(|a, b| a.class == b.class);
        list.sort_by_cached_key(|class| class.name.to_lowercase());
    }
    Ok(classes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Vec<u8> {
        let mut bytes = (text.len() as u32 + 1).to_le_bytes().to_vec();
        bytes.extend(text.as_bytes());
        bytes.push(0);
        bytes
    }

    fn rows(rows: &[&[u32]]) -> Vec<u8> {
        let mut bytes = (rows.len() as u32).to_le_bytes().to_vec();
        bytes.extend(rows.iter().flat_map(|row| row.iter()).flat_map(|value| value.to_le_bytes()));
        bytes
    }

    fn package(folders: &[&[u32]]) -> Vec<u8> {
        let files: &[&[u32]] = &[&[1, 1, 0], &[2, NONE, 1]];
        let mut index = text("../../../ShooterGame/Content/");
        index.extend(rows(folders));
        index.extend(rows(files));
        index.extend(3_u32.to_le_bytes());
        for name in ["PrimalEarth", "EngramEntry_MetalPick.uasset", "Rex_Character_BP.umap"] {
            index.extend(text(name));
        }
        let mut raw = vec![0; 144];
        raw[..16].copy_from_slice(MAGIC);
        raw[20..24].copy_from_slice(&144_u32.to_le_bytes());
        raw[48..52].copy_from_slice(&(index.len() as u32).to_le_bytes());
        raw.extend(index);
        raw
    }

    #[test]
    fn packages_say_what_they_have() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.utoc");
        let good: &[&[u32]] = &[&[NONE, 1, NONE, NONE], &[0, NONE, NONE, 0]];
        std::fs::write(&path, package(good)).unwrap();
        let read = Cache::default().read(&path).unwrap();
        assert_eq!(read.len(), 1);
        let (kind, class) = &read[0];
        assert_eq!((*kind, class.class.as_str()), (Kind::Engrams, "EngramEntry_MetalPick_C"));
        assert_eq!(
            (class.name.as_str(), class.es.as_deref(), class.from.as_str()),
            ("Metal Pick", Some("Pico de metal"), "ARK")
        );
    }

    #[test]
    fn broken_packages_are_harmless() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.utoc");
        // Folders that contain themselves.
        let round: &[&[u32]] = &[&[NONE, 1, NONE, NONE], &[0, 0, 1, 0]];
        let whole = package(round);
        for raw in [&whole[..], &whole[..200], &[b'x'; 300]] {
            std::fs::write(&path, raw).unwrap();
            assert_eq!(contents(&path).unwrap(), Vec::<String>::new());
        }
    }

    #[test]
    fn each_thing_is_what_it_is() {
        let base = "../../../ShooterGame/Content/";
        let kind = |path: &str| describe(&format!("{base}{path}.uasset")).map(|(kind, class)| (kind, class.name));
        let is = |kind, name: &str| Some((kind, name.to_owned()));
        assert_eq!(kind("PrimalEarth/Dinos/Rex/Rex_Character_BP"), is(Kind::Creatures, "Rex"));
        assert_eq!(kind("PrimalEarth/Structures/SupplyCrate_Level03"), is(Kind::Crates, "White Beacon"));
        assert_eq!(kind("X/PrimalItem_WeaponBow"), is(Kind::Items, "Bow"));
        assert_eq!(kind("X/PrimalItemArmor_RexSaddle_Tek"), is(Kind::Items, "Rex Tek Saddle"));
        assert_eq!(kind("X/AB_DinoSpawnEntries_ElementCave"), is(Kind::Areas, "AB Element Cave"));
        assert_eq!(kind("X/EngramEntry_Saddle_Rex"), is(Kind::Engrams, "Rex Saddle"));
        assert_eq!(kind("X/PrimalItemConsumable_Egg_Rex_Fertilized"), is(Kind::Items, "Fertilized Rex Egg"));
        assert_eq!(kind("X/PrimalItemArtifact_01"), is(Kind::Items, "Artifact 01"));
        assert_eq!(kind("X/T_EngramEntry_Bow"), None);
        assert_eq!(kind("X/SupplyCrateExplosion_Hard"), None);
        let class =
            describe("../../../ShooterGame/Mods/SuperSpyglass/Content/A/PrimalItemWeapon_Glass.uasset").unwrap();
        assert_eq!(class.1.from, "Super Spyglass");
        assert_eq!(
            class.1.blueprint.as_deref(),
            Some("/SuperSpyglass/A/PrimalItemWeapon_Glass.PrimalItemWeapon_Glass")
        );
        let bow = describe(&format!("{base}PrimalEarth/CoreBlueprints/Weapons/PrimalItem_WeaponBow.uasset")).unwrap();
        assert_eq!(
            bow.1.blueprint.as_deref(),
            Some("/Game/PrimalEarth/CoreBlueprints/Weapons/PrimalItem_WeaponBow.PrimalItem_WeaponBow")
        );
        assert_eq!(describe(&format!("{base}X/EngramEntry_Saddle_Rex.uasset")).unwrap().1.blueprint, None);
    }
}
