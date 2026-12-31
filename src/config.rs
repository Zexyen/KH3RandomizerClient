//! Seed settings. Field names and enum numbers match the JSON the website and the old client export.

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    None = 0,
    Vanilla = 1,
    Randomize = 2,
    Replace = 3,
    Balanced = 4,
    Boosted = 5,
}

impl Serialize for Mode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i32(*self as i32)
    }
}

impl<'de> Deserialize<'de> for Mode {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use Mode::*;
        let n = usize::deserialize(d)?;
        [None, Vanilla, Randomize, Replace, Balanced, Boosted]
            .get(n)
            .copied()
            .ok_or_else(|| serde::de::Error::custom(format!("unknown pool setting {n}")))
    }
}

pub type Pools = IndexMap<String, Mode>;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "PascalCase")]
pub struct Pool {
    pub selections: Pools,
    pub exceptions: IndexMap<String, bool>,
    pub limiters: IndexMap<String, i32>,
    #[serde(rename = "EXPMultiplier")]
    pub exp_multiplier: f32,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "PascalCase")]
pub struct QoL {
    pub selections: IndexMap<String, IndexMap<String, bool>>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "PascalCase")]
pub struct Hint {
    #[serde(rename = "Type")]
    pub kind: String,
    pub checks: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "PascalCase")]
pub struct ClearCondition {
    #[serde(rename = "Type")]
    pub kind: String,
    pub conditions: IndexMap<String, i32>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Preset {
    #[serde(rename = "Pool")]
    pub pool: Pool,
    #[serde(rename = "QoL")]
    pub qol: QoL,
    #[serde(rename = "Hint")]
    pub hint: Hint,
    #[serde(rename = "Clear")]
    pub clear: ClearCondition,
    /// Missing in presets from 2.0.0 and older.
    #[serde(rename = "Start", default)]
    pub start: IndexMap<String, String>,
}

impl Pool {
    /// Missing keys count as off, so a config from another version still loads.
    pub fn exception(&self, name: &str) -> bool {
        self.exceptions.get(name).copied().unwrap_or(false)
    }

    pub fn limit(&self, name: &str) -> i32 {
        self.limiters.get(name).copied().unwrap_or_else(|| {
            LIMITERS.iter().find(|l| l.0 == name).map_or(0, |l| l.1)
        })
    }
}

pub const WORLD_POOLS: [&str; 13] = [
    "Olympus", "Twilight Town", "Toy Box", "Kingdom of Corona", "Monstropolis", "100 Acre Wood", "Arendelle",
    "San Fransokyo", "The Caribbean", "Keyblade Graveyard", "Re+Mind", "Dark World", "Unreality",
];
pub const MISC_POOLS: [&str; 10] = [
    "Sora", "Equipment Abilities", "Data Battle Rewards", "Moogle Workshop", "Fullcourse Abilities", "Lucky Emblems",
    "Flantastic Flans", "Minigames", "Battlegates", "Always On",
];
pub const STAT_POOLS: [&str; 5] =
    ["Base Sora Stats", "Level Up Stats", "Keyblade Enhance Stats", "Equipment Stats", "Food Effect Stats"];
pub const ENEMY_POOLS: [&str; 3] = ["Enemies", "Bosses", "Party Members"];

/// Name, default, min, max, step.
pub const LIMITERS: [(&str, i32, i32, i32, i32); 3] = [
    ("Level Up Limit", 35, 5, 50, 5),
    ("Lucky Emblem Limit", 50, 10, 90, 10),
    ("Moogle Synthesis Limit", 15, 5, 40, 1),
];

pub const EXCEPTIONS: [(&str, bool, &str); 19] = [
    ("Can Be None", false, "Allows None to appear in all pools. For instance, opening a chest may have nothing in it."),
    ("Default Base Abilities", false, "Prevents default starting abilities like Block, Dodge Roll and Pole Spin from being randomized."),
    ("Default Critical Abilities", true, "Prevents Critical Counter, Critical Recharge and Critical Converter from being randomized."),
    ("Default Bonus Critical Abilities", false, "Prevents abilities from bonuses when starting on Critical Mode, like Aerial Recovery and Combo Master, from being randomized."),
    ("Extra Movement", true, "Adds extra movement abilities like Dodge Roll and Air Slide, overwriting materials in the pools. This can cause empty checks."),
    ("Safe Magic Locations", true, "Tries to put magic only in places where a retry won't remove it from Sora."),
    ("Replace Classic Kingdom Reward", true, "Replaces the reward for high scores on all Classic Kingdom minigames with something unimportant."),
    ("Replace Little Chef's Reward", true, "Replaces the reward for completing all Little Chef recipes with something unimportant."),
    ("Replace Golden Herc Rewards", true, "Replaces the rewards for picking up and returning the Golden Herc statues with something unimportant."),
    ("Replace Sora Collection Rewards", true, "Replaces the rewards for collecting 222 and 333 Soras in the Final World with something unimportant."),
    ("Replace Photo Missions", true, "Replaces the rewards for photo missions with something unimportant."),
    ("Allow All Stats", false, "Allows stats that are 0 to be randomized too."),
    ("Allow Negative Stats", false, "Gives each stat a 50% chance to become negative."),
    ("Default Data Battles", false, "Keeps Data Battles like Data Luxord and Data Xion from being randomized."),
    ("Default End Game Battles", false, "Keeps end game battles like Master Xehanort and Armored Xehanort from being randomized."),
    ("Default Yozora Battle", false, "Keeps Yozora from being encountered outside of his own battle."),
    ("Default Donald & Goofy", false, "Donald & Goofy will always be in your party."),
    ("Enemy Chaos", false, "Each enemy is randomized on its own, instead of per type. Only applies when Enemies is randomized."),
    ("Party Chaos", false, "Party members are randomly assigned on every room change. Only applies when Party Members is randomized."),
];

/// Group, name, id in the mod's table, default, description.
pub const QOL: [(&str, &str, &str, bool, &str); 14] = [
    ("Bosses", "Easier Mini-UFO", "BOSS_001", true, "Stops the UFO from teleporting and zipping around, and it takes 20 hits instead of 40."),
    ("Bosses", "Faster Raging Vulture", "BOSS_002", true, "Lowers the Raging Vulture's health to make the fight faster."),
    ("Bosses", "Faster Lich Sequence", "BOSS_004", true, "Skips the in-between fights against the Lich. Only the first and last battle are required."),
    ("Bosses", "Dark Baymax Phase 1 Skip", "BOSS_003", true, "Skips the on-rails part of the Dark Baymax fight."),
    ("Events", "Frozen Chase Skip", "EVENT_001", true, "Skips the Frozen Slider minigame. Music stops playing during this fight, finish it or die and retry to get it back."),
    ("Events", "Faster Crab Collection", "EVENT_002", true, "The dive box in Port Royal contains all the crabs you need."),
    ("Events", "Big Hero Rescue Skip", "EVENT_003", false, "Skips saving the Big Hero 6 members from the Darkubes."),
    ("Events", "Faster Sora Collection", "EVENT_004", true, "Moves all ghost Soras to Sora when dropping into the Final World."),
    ("Events", "Union χ Skip", "EVENT_005", false, "Skips the tornado sequence in the Keyblade Graveyard. This may skip the Starlight check, and puts Sora back at the beginning of the Keyblade Graveyard."),
    ("Events", "Guardians of Light Skip", "EVENT_006", false, "Skips the fight with the Guardians of Light vs the Replica Xehanorts. Music stops playing during this fight, finish it or die and retry to get it back."),
    ("Events", "Skip Tutorials", "TUTORIAL", false, "Marks the tutorials in Olympus, The Caribbean and 100 Acre Wood, plus the Battle Portal help, as already seen so they don't pop up."),
    ("Items", "All Maps Unlocked", "ITEM_003", true, "Gives Sora all of the maps from the start."),
    ("Items", "Easily Upgraded Keyblades", "ITEM_004", false, "Keyblade upgrades need no materials."),
    ("Items", "Max Level Ship", "ITEM_002", true, "Start with the Black Pearl in Port Royal, for max damage and speed."),
];

/// Name, options, description. The first option is the default.
/// The first two are in the order of the game's own enums, as the position gets written into the seed.
pub const STARTING_CHOICES: [(&str, [&str; 3], &str); 3] = [
    ("Path", ["Warrior", "Mystic", "Guardian"], "Decides what Sora starts out good at."),
    ("Level up route", ["Wisdom", "Vitality", "Balance"], "Decides at which levels you get each level up reward."),
    ("Codes", ["None", "EZ", "PRO"], "EZ Codes make the game easier and PRO Codes make it harder."),
];

pub const HINT_TYPES: [&str; 4] = ["None", "Vague: By Check", "Vague: By Category", "Verbose"];

pub const HINT_GROUPS: [(&str, &[&str]); 5] = [
    ("Proofs", &["Proof of Promises", "Proof of Times Past", "Proof of Fantasy"]),
    ("Secret Reports", &[
        "Secret Report 1", "Secret Report 2", "Secret Report 3", "Secret Report 4", "Secret Report 5",
        "Secret Report 6", "Secret Report 7", "Secret Report 8", "Secret Report 9", "Secret Report 10",
        "Secret Report 11", "Secret Report 12", "Secret Report 13",
    ]),
    ("Magic", &["Magic: Aero", "Magic: Blizzard", "Magic: Cure", "Magic: Fire", "Magic: Thunder", "Magic: Water"]),
    ("Heartbinders", &["'Ohana Heartbinder", "Dream Heartbinder", "Ocean Heartbinder", "Pixel Heartbinder", "Pride Heartbinder"]),
    ("Key Abilities", &[
        "Ability: Pole Spin", "Ability: Block", "Ability: Dodge Roll", "Ability: Air Slide", "Ability: Doubleflight",
        "Ability: Second Chance", "Ability: Withstand Combo",
    ]),
];

pub const CLEAR_PROOFS: [(&str, i32); 3] = [("KEY_ITEM15\0", 1), ("KEY_ITEM16\0", 1), ("KEY_ITEM14\0", 1)];
pub const CLEAR_HEARTS: [(&str, i32); 1] = [("KEY_ITEM17\0", 7)];

pub fn conditions(list: &[(&str, i32)]) -> IndexMap<String, i32> {
    list.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

impl Default for Preset {
    fn default() -> Self {
        let mut selections = Pools::new();
        for name in WORLD_POOLS.iter().chain(&MISC_POOLS).chain(&STAT_POOLS).chain(&ENEMY_POOLS) {
            selections.insert(name.to_string(), match *name {
                "100 Acre Wood" | "Unreality" | "Flantastic Flans" | "Minigames" | "Battlegates" | "Always On" => Mode::Replace,
                "Fullcourse Abilities" | "Enemies" | "Bosses" | "Party Members" => Mode::Vanilla,
                "Keyblade Enhance Stats" => Mode::Boosted,
                n if STAT_POOLS.contains(&n) => Mode::Balanced,
                _ => Mode::Randomize,
            });
        }
        let mut qol: IndexMap<String, IndexMap<String, bool>> = IndexMap::new();
        for (group, name, _, on, _) in QOL {
            qol.entry(group.into()).or_default().insert(name.into(), on);
        }
        Preset {
            pool: Pool {
                selections,
                exceptions: EXCEPTIONS.iter().map(|e| (e.0.to_string(), e.1)).collect(),
                limiters: LIMITERS.iter().map(|l| (l.0.to_string(), l.1)).collect(),
                exp_multiplier: 1.0,
            },
            qol: QoL { selections: qol },
            hint: Hint {
                kind: "Verbose".into(),
                checks: HINT_GROUPS.iter().flat_map(|g| g.1).map(|c| c.to_string()).collect(),
            },
            clear: ClearCondition { kind: "3 Proofs".into(), conditions: conditions(&CLEAR_PROOFS) },
            start: STARTING_CHOICES.iter().map(|(name, options, _)| (name.to_string(), options[0].to_string())).collect(),
        }
    }
}

impl Preset {
    /// Loads a preset, or one of the single-section files the website and the old client export.
    pub fn import(&mut self, text: &str) -> serde_json::Result<()> {
        let v: serde_json::Value = serde_json::from_str(text)?;
        if v.get("Limiters").is_some() {
            self.pool = serde_json::from_value(v)?;
        } else if v.get("Selections").is_some() {
            self.qol = serde_json::from_value(v)?;
        } else if v.get("Checks").is_some() {
            self.hint = serde_json::from_value(v)?;
        } else if v.get("Conditions").is_some() {
            self.clear = serde_json::from_value(v)?;
        } else {
            *self = serde_json::from_value(v)?;
        }
        self.fill_defaults();
        Ok(())
    }

    /// Adds anything a loaded file doesn't have, otherwise the pages would be missing rows.
    pub fn fill_defaults(&mut self) {
        fn fill<V: Clone>(into: &mut IndexMap<String, V>, from: &IndexMap<String, V>) {
            for (k, v) in from {
                into.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        let d = Preset::default();
        fill(&mut self.pool.selections, &d.pool.selections);
        fill(&mut self.pool.exceptions, &d.pool.exceptions);
        fill(&mut self.pool.limiters, &d.pool.limiters);
        fill(&mut self.start, &d.start);
        for (group, options) in &d.qol.selections {
            fill(self.qol.selections.entry(group.clone()).or_default(), options);
        }
        // the old client saved raw item ids for checks picked from the search, and those never matched anything
        for c in &mut self.hint.checks {
            *c = crate::names::value(c).to_string();
        }
    }
}
