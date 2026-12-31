//! Display names for the game's internal ids.

use crate::randomizer::Cat;
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

type Map = HashMap<String, String>;

#[derive(Deserialize)]
struct Names {
    key: Map,
    description: Map,
    value: Map,
    food: Map,
    enemy: Map,
    boss: Map,
    party: Map,
    chest: HashMap<String, Map>,
    location: HashMap<String, (String, String)>,
    equipment: Map,
}

static NAMES: LazyLock<Names> = LazyLock::new(|| crate::assets::json("names"));

fn get<'a>(map: &'static Map, id: &'a str) -> &'a str {
    let id = id.trim_end_matches('\0');
    map.get(id).map_or(id, |s| s.as_str())
}

/// An item, ability or bonus.
pub fn value(id: &str) -> &str {
    get(&NAMES.value, id)
}

pub fn boss(id: &str) -> &str {
    get(&NAMES.boss, id)
}

pub fn party(id: &str) -> &str {
    get(&NAMES.party, id)
}

/// Takes the full blueprint path from the enemy data.
pub fn enemy(path: &str) -> &str {
    let id = path.rsplit('/').nth(1).unwrap_or(path);
    NAMES.enemy.get(id.get(..7).unwrap_or(id)).map_or(id, |s| s.as_str())
}

fn number(s: &str) -> i32 {
    s.parse().unwrap_or(0)
}

/// A place something can be found.
pub fn key(id: &str) -> String {
    let id = id.trim_end_matches('\0');
    match id.split('_').collect::<Vec<_>>()[..] {
        [_, "LBOX", n] => format!("Large Chest {}", number(n)),
        [_, "SBOX", n] => format!("Small Chest {}", number(n)),
        [v, kind, n] if v.eq_ignore_ascii_case("vbonus") => format!("Victory Bonus {kind} {}", number(n)),
        [v, n] if v.eq_ignore_ascii_case("vbonus") && n.contains("Minigame") => format!("Victory Bonus {n}"),
        [v, n] if v.eq_ignore_ascii_case("vbonus") => format!("Victory Bonus {}", number(n)),
        ["IW", n] => format!("{} Level {}", keyblade(number(n) / 10, false), number(n) % 10 + 1),
        ["IS", n] => format!("Synthesis Item {}", number(n) + 1),
        _ => get(&NAMES.key, NAMES.food.get(id).map_or(id, |s| s)).to_string(),
    }
}

/// Where the place is, for the tables in the client.
pub fn describe(cat: Cat, sub: &str) -> String {
    let chest = chest(cat, &key(sub));
    if chest.is_empty() { NAMES.description.get(sub).cloned().unwrap_or_default() } else { chest.to_string() }
}

/// Takes a name like "Small Chest 3".
pub fn chest(cat: Cat, name: &str) -> &'static str {
    NAMES.chest.get(&format!("{cat:?}")).and_then(|m| m.get(name)).map_or("", |s| s)
}

/// World and description of a bonus or event.
pub fn location(id: &str) -> (&'static str, &'static str) {
    NAMES.location.get(id).map_or(("UNKNOWN", ""), |(w, d)| (w, d))
}

pub fn equipment(id: &str) -> &'static str {
    NAMES.equipment.get(id).map_or("UNKNOWN", |s| s)
}

/// Keyblade for a block of ten rows in the upgrade table.
/// The old hints had Grand Chef and Classic Tone the wrong way round, `legacy` keeps that.
pub fn keyblade(block: i32, legacy: bool) -> &'static str {
    match (block, legacy) {
        (0, _) => "Kingdom Key",
        (1, _) => "Shooting Star",
        (2, _) => "Hero's Origin",
        (3, _) => "Favorite Deputy",
        (4, _) => "Ever After",
        (5, _) => "Wheel of Fate",
        (6, _) => "Crystal Snow",
        (7, _) => "Hunny Spout",
        (8, _) => "Nano Gear",
        (9, _) => "Happy Gear",
        (10, false) | (11, true) => "Classic Tone",
        (11, false) | (10, true) => "Grand Chef",
        (12, _) => "Ultima Weapon",
        (15, _) => "Pandora's Power",
        (16, _) => "Starlight",
        (17, _) => "Oathkeeper",
        (18, _) => "Oblivion",
        _ => "UNKNOWN",
    }
}

/// Keyblade name, its item id, and its id in Sora's starting weapon slot.
const KEYBLADES: [(&str, &str, &str); 17] = [
    ("Kingdom Key", "00", "00"),
    ("Hero's Origin", "01", "02"),
    ("Shooting Star", "02", "01"),
    ("Favorite Deputy", "03", "03"),
    ("Ever After", "04", "04"),
    ("Happy Gear", "05", "09"),
    ("Crystal Snow", "06", "06"),
    ("Hunny Spout", "07", "07"),
    ("Nano Gear", "08", "08"),
    ("Wheel of Fate", "09", "05"),
    ("Grand Chef", "011", "11"),
    ("Classic Tone", "012", "10"),
    ("Oathkeeper", "013", "12"),
    ("Oblivion", "014", "13"),
    ("Ultima Weapon", "015", "14"),
    ("Starlight", "018", "17"),
    ("Pandora's Power", "019", "18"),
];

fn find_keyblade(name: &str) -> &'static (&'static str, &'static str, &'static str) {
    KEYBLADES.iter().find(|k| k.0 == name).unwrap_or(&KEYBLADES[0])
}

pub fn keyblade_item(name: &str) -> String {
    format!("WEP_KEYBLADE_SO_{}\0", find_keyblade(name).1)
}

pub fn keyblade_weapon(name: &str) -> String {
    format!("ETresItemDefWeapon::WEP_KEYBLADE{}\0", find_keyblade(name).2)
}
