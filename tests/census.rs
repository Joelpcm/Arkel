mod common;

use common::{PASSWORD, Panel, code, create, panel};
use reqwest::StatusCode;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    path::PathBuf,
    time::{Duration, SystemTime},
};

/// Writes a world like the game does, only with what matters.
#[derive(Default)]
struct World {
    names: Vec<String>,
    objects: Vec<Vec<u8>>,
}

fn text(text: &str) -> Vec<u8> {
    let mut bytes = if text.is_ascii() {
        let mut bytes = (text.len() as i32 + 1).to_le_bytes().to_vec();
        bytes.extend(text.as_bytes());
        bytes
    } else {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut bytes = (-(units.len() as i32) - 1).to_le_bytes().to_vec();
        bytes.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
        bytes.push(0);
        bytes
    };
    bytes.push(0);
    bytes
}

impl World {
    fn name(&mut self, name: &str) -> Vec<u8> {
        let place = self.names.iter().position(|known| known == name).unwrap_or_else(|| {
            self.names.push(name.to_owned());
            self.names.len() - 1
        });
        let mut bytes = (place as u32 + 100).to_le_bytes().to_vec();
        bytes.extend([0; 4]);
        bytes
    }
    fn property(&mut self, name: &str, kinds: &[&str], flags: u8, value: &[u8]) -> Vec<u8> {
        let mut bytes = self.name(name);
        for (place, kind) in kinds.iter().enumerate() {
            bytes.extend(self.name(kind));
            bytes.extend(u32::from(place + 1 < kinds.len()).to_le_bytes());
        }
        bytes.extend((value.len() as u32).to_le_bytes());
        bytes.push(flags);
        if flags & 1 != 0 {
            bytes.extend([0; 4]);
        }
        if flags & 2 != 0 {
            bytes.extend([0; 16]);
        }
        bytes.extend(value);
        bytes
    }
    fn object(&mut self, class: &str, properties: Vec<u8>) {
        let mut bytes = self.name(&format!("/Game/Dinos/{class}.{class}"));
        bytes.extend([0; 4]);
        bytes.extend(1_u32.to_le_bytes());
        bytes.extend(text(&format!("{class}_1")));
        bytes.extend([0; 6]);
        bytes.extend(properties);
        bytes.extend(self.name("None"));
        self.objects.push(bytes);
    }
    /// Its level goes in another object, that comes later.
    fn creature(&mut self, class: &str, level: u16, extra: &[(&str, &str)]) {
        let status = (self.objects.len() as u128 + 1).to_le_bytes();
        let mut properties = self.property("ColorSetIndices", &["ByteProperty"], 1, &[3]);
        properties.extend(self.property("Buffs", &["ArrayProperty", "StructProperty", "Buff"], 2, &[7; 12]));
        properties.extend(self.property("DinoID1", &["UInt32Property"], 0, &[1, 2, 3, 4]));
        properties.extend(self.property("bIsFemale", &["BoolProperty"], 0x10, &[]));
        let place = [-171_450_f64, 0., 10.].iter().flat_map(|part| part.to_le_bytes()).collect::<Vec<_>>();
        properties.extend(self.property("SavedBaseWorldLocation", &["StructProperty", "Vector"], 8, &place));
        let mut link = vec![1, 0];
        link.extend(status);
        properties.extend(self.property("MyCharacterStatusComponent", &["ObjectProperty"], 0, &link));
        for (name, value) in extra {
            properties.extend(match *value {
                "yes" => self.property(name, &["BoolProperty"], 0x10, &[]),
                value => self.property(name, &["StrProperty"], 0, &text(value)),
            });
        }
        self.object(class, properties);
        let mut properties = self.property("BaseCharacterLevel", &["UInt16Property"], 0, &level.to_le_bytes());
        if extra.iter().any(|(name, _)| *name == "TribeName") {
            properties.extend(self.property("ExtraCharacterLevel", &["UInt16Property"], 0, &5_u16.to_le_bytes()));
        }
        self.object("DinoCharacterStatusComponent_BP_C", properties);
    }
    fn write(&self, panel: &Panel, id: &str, days_ago: u64) -> PathBuf {
        let mut header = 16_u16.to_le_bytes().to_vec();
        header.extend([0; 8]);
        header.extend(14_u32.to_le_bytes());
        header.extend((self.names.len() as u32).to_le_bytes());
        for (place, name) in self.names.iter().enumerate() {
            header.extend((place as u32 + 100).to_le_bytes());
            header.extend(text(name));
        }
        let folder = panel.app.config.data_dir.join(format!("servers/{id}/saved/SavedArks/TheIsland_WP"));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("TheIsland_WP.ark");
        let _ = fs::remove_file(&path);
        let world = rusqlite::Connection::open(&path).unwrap();
        world
            .execute_batch("CREATE TABLE custom (key TEXT, value BLOB); CREATE TABLE game (key BLOB, value BLOB);")
            .unwrap();
        world.execute("INSERT INTO custom VALUES ('SaveHeader', ?1)", [header]).unwrap();
        for (place, object) in self.objects.iter().enumerate() {
            let key = (place as u128).to_le_bytes();
            world.execute("INSERT INTO game VALUES (?1, ?2)", (&key[..], object)).unwrap();
        }
        drop(world);
        let saved = SystemTime::now() - Duration::from_secs(days_ago * 86_400);
        File::options().write(true).open(&path).unwrap().set_modified(saved).unwrap();
        path
    }
}

const REX: &str = "Rex_Character_BP_C";
const TRILOBITE: &str = "Trilobite_Character_C";

#[tokio::test]
async fn a_census_tells_what_there_is_and_what_is_missing() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let path = format!("/servers/{id}/census");
    assert_eq!(client.get(&path).await, (StatusCode::OK, Value::Null));
    assert_eq!(code(&client.get(&format!("{path}/{REX}")).await), "not_found");

    let mut old = World::default();
    old.creature("Spino_Character_BP_C", 40, &[]);
    for level in [10, 20] {
        old.creature(REX, level, &[]);
    }
    old.write(&panel, &id, 3);
    let (_, first) = client.get(&path).await;
    assert_eq!((&first["wild"], &first["compared"], &first["gone"]), (&json!(3), &Value::Null, &json!([])));

    let mut world = World::default();
    for level in [30, 145, 7] {
        world.creature(REX, level, &[]);
    }
    world.creature(TRILOBITE, 1, &[]);
    world.creature(REX, 9, &[("bIsDead", "yes")]);
    let tame = [("TamedTimeStamp", "yes"), ("TribeName", "Ñandúes"), ("TamedName", "Pepa"), ("TamerString", "Joel")];
    world.creature(REX, 100, &tame);
    // Others that are not creatures, and one that cannot be understood.
    world.object("PlayerPawnTest_Male_C", Vec::new());
    world.object("StructureTurret_C", Vec::new());
    let mut broken = world.objects[0].clone();
    broken.truncate(broken.len() - 20);
    world.objects.push(broken);
    world.write(&panel, &id, 0);

    let (_, now) = client.get(&path).await;
    assert_eq!((&now["wild"], &now["tamed"], &now["lost"]), (&json!(4), &json!(1), &json!(1)), "{now}");
    assert_eq!(
        now["species"],
        json!([
            { "class": REX, "name": "Rex", "wild": 3, "tamed": 1, "top": 145, "before": 2 },
            { "class": TRILOBITE, "name": "Trilobite", "wild": 1, "tamed": 0, "top": 1, "before": 0 },
        ])
    );
    assert_eq!((now["compared"].clone(), now["gone"][0]["count"].clone()), (first["saved_at"].clone(), json!(1)));
    assert_eq!(now["gone"][0]["name"], "Spino");

    let (_, each) = client.get(&format!("{path}/{REX}")).await;
    let levels: Vec<_> = each["wild"].as_array().unwrap().iter().map(|one| one["level"].as_i64().unwrap()).collect();
    assert_eq!(levels, [145, 30, 7]);
    assert_eq!(each["wild"][0], json!({ "level": 145, "female": true, "baby": false, "at": [50.0, 25.0] }));
    let tame = json!({ "level": 105, "female": true, "baby": false, "at": [50.0, 25.0],
                       "name": "Pepa", "tribe": "Ñandúes", "owner": "Joel" });
    assert_eq!(each["tamed"], json!([tame]));

    // Who only looks does not see where the bases are.
    let body = json!({ "username": "mira", "password": PASSWORD, "roles": [{ "role": "viewer", "server": null }] });
    assert!(client.post("/users", body).await.0.is_success());
    let mut other = panel.client();
    other.sign_in("/auth/login", json!({ "username": "mira", "password": PASSWORD })).await;
    let (_, each) = other.get(&format!("{path}/{REX}")).await;
    assert_eq!(each["tamed"][0]["at"], Value::Null);
    assert_eq!(each["wild"][0]["at"], json!([50.0, 25.0]));
}

#[tokio::test]
async fn worlds_that_are_not_understood_do_no_harm() {
    let panel = panel().await;
    let client = panel.admin().await;
    let id = create(&client, json!({ "name": "A", "map": "TheIsland", "max_players": 5 })).await;
    let path = format!("/servers/{id}/census");
    let world = World::default().write(&panel, &id, 0);
    // No names at all: an empty map.
    assert_eq!(client.get(&path).await.1["species"], json!([]));
    let change = |sql: &str| rusqlite::Connection::open(&world).unwrap().execute_batch(sql).unwrap();
    for sql in [
        "UPDATE custom SET value = x'1000000000000000000000ffffff7f'",
        "UPDATE custom SET value = x'0500'",
        "DELETE FROM custom",
        "DROP TABLE game; CREATE VIEW game AS SELECT 1 AS key, 2 AS value;",
    ] {
        change(sql);
        assert_eq!(code(&client.get(&path).await), "world_unknown", "{sql}");
    }
    fs::write(&world, "not a world").unwrap();
    assert_eq!(code(&client.get(&path).await), "damaged_world");
    // Nothing is left behind.
    let left = fs::read_dir(panel.app.config.data_dir.join(format!("servers/{id}"))).unwrap();
    assert!(left.flatten().all(|entry| !entry.file_name().to_string_lossy().starts_with("counting-")));
}
