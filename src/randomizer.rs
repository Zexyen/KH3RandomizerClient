//! Decides what goes where. The order of every random call matters, as it's what makes a seed name repeatable.

use crate::{
    assets,
    config::*,
    names,
    rng::Random,
};
use anyhow::{Result, bail};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// Names and numbers are used in the data files and in spoiler logs.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Cat {
    ChrInit = 1,
    FullcourseAbility = 2,
    LevelUp = 3,
    LuckyMark = 4,
    VBonus = 5,
    Event = 6,
    TreasureBT = 7,
    TreasureBX = 8,
    TreasureCA = 9,
    TreasureEW = 10,
    TreasureFZ = 11,
    TreasureHE = 12,
    TreasureKG = 13,
    TreasureMI = 14,
    TreasureRA = 15,
    TreasureTS = 16,
    TreasureTT = 17,
    EquipItem = 18,
    WeaponEnhance = 19,
    SynthesisItem = 20,
    FoodItemEffectStat = 21,
    BaseCharStat = 22,
    LevelUpStat = 23,
    EquipItemStat = 24,
    WeaponEnhanceStat = 25,
    EXP = 30,
}

impl Cat {
    pub fn is_stat(self) -> bool {
        self as i32 >= Cat::FoodItemEffectStat as i32
    }
}

pub type Row = IndexMap<String, String>;
pub type Table = IndexMap<String, Row>;
pub type Options = IndexMap<Cat, Table>;

#[derive(Clone, PartialEq, Debug)]
pub struct Slot {
    pub cat: Cat,
    pub sub: String,
    pub name: String,
    pub value: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "PascalCase")]
pub struct Enemy {
    pub file_path: String,
    pub addresses: Vec<String>,
    pub enemy_path: String,
}

#[derive(Clone, Default)]
pub struct Randomized {
    pub options: Options,
    pub enemies: IndexMap<String, Enemy>,
    pub bosses: IndexMap<String, String>,
    pub party: IndexMap<String, String>,
}

pub static DEFAULTS: LazyLock<Options> = LazyLock::new(|| assets::json("DefaultKH3"));
pub static DEFAULT_BOSSES: LazyLock<IndexMap<String, String>> = LazyLock::new(|| assets::json("DefaultBosses"));
pub static DEFAULT_PARTY: LazyLock<IndexMap<String, String>> = LazyLock::new(|| assets::json("DefaultPartyMembers"));
pub static DEFAULT_ENEMIES: LazyLock<IndexMap<String, Enemy>> = LazyLock::new(|| {
    let worlds: IndexMap<String, IndexMap<String, Enemy>> = assets::json("DefaultEnemies");
    worlds.into_values().flatten().collect()
});

/// Pool name, tables that belong to it entirely, events, victory bonuses.
type PoolDef = (&'static str, &'static [Cat], &'static [&'static str], &'static [&'static str]);

const POOLS: [PoolDef; 23] = [
    ("Olympus", &[Cat::TreasureHE],
        &["EVENT_001", "EVENT_002", "EVENT_003", "EVENT_004", "EVENT_005", "EVENT_006", "EVENT_007", "EVENT_KEYBLADE_001"],
        &["Vbonus_001", "Vbonus_002", "Vbonus_005", "Vbonus_006", "Vbonus_007", "Vbonus_008", "Vbonus_009", "Vbonus_010", "Vbonus_011", "Vbonus_013", "Vbonus_082"]),
    ("Twilight Town", &[Cat::TreasureTT],
        &["EVENT_KEYBLADE_002", "EVENT_KEYBLADE_010", "EVENT_CKGAME_001"],
        &["Vbonus_014", "Vbonus_015", "Vbonus_016"]),
    ("Toy Box", &[Cat::TreasureTS],
        &["EVENT_KEYBLADE_003", "EVENT_HEARTBINDER_002"],
        &["Vbonus_017", "Vbonus_018", "Vbonus_019", "Vbonus_020", "Vbonus_021", "Vbonus_022", "Vbonus_023"]),
    ("Kingdom of Corona", &[Cat::TreasureRA],
        &["EVENT_KEYBLADE_004"],
        &["Vbonus_024", "Vbonus_025", "Vbonus_026", "Vbonus_027", "Vbonus_028", "Vbonus_029", "Vbonus_030"]),
    ("Monstropolis", &[Cat::TreasureMI],
        &["EVENT_008", "EVENT_KEYBLADE_005", "EVENT_HEARTBINDER_003"],
        &["Vbonus_032", "Vbonus_033", "Vbonus_034", "Vbonus_035", "Vbonus_036", "Vbonus_037", "Vbonus_038", "Vbonus_039", "Vbonus_040"]),
    ("100 Acre Wood", &[], &["EVENT_KEYBLADE_006"], &[]),
    ("Arendelle", &[Cat::TreasureFZ],
        &["EVENT_KEYBLADE_007"],
        &["Vbonus_041", "Vbonus_042", "Vbonus_043", "Vbonus_044", "Vbonus_045", "Vbonus_047", "Vbonus_048", "Vbonus_049", "Vbonus_050"]),
    ("San Fransokyo", &[Cat::TreasureBX],
        &["EVENT_009", "EVENT_KEYBLADE_009", "EVENT_HEARTBINDER_004", "EVENT_KEYITEM_002"],
        &["Vbonus_051", "Vbonus_052", "Vbonus_053", "Vbonus_054", "Vbonus_055", "Vbonus_056", "Vbonus_057"]),
    ("The Caribbean", &[Cat::TreasureCA],
        &["EVENT_KEYBLADE_008"],
        &["Vbonus_058", "Vbonus_059", "Vbonus_060", "Vbonus_061", "Vbonus_062", "Vbonus_063", "Vbonus_064", "Vbonus_065", "Vbonus_066"]),
    ("Keyblade Graveyard", &[Cat::TreasureKG, Cat::TreasureEW],
        &["EVENT_KEYBLADE_011"],
        &["Vbonus_068", "Vbonus_069", "Vbonus_070", "Vbonus_071", "Vbonus_072", "Vbonus_073", "Vbonus_074", "Vbonus_075", "Vbonus_076", "Vbonus_083", "Vbonus_084"]),
    ("Re+Mind", &[Cat::TreasureBT], &[],
        &["VBonus_DLC_001", "VBonus_DLC_002", "VBonus_DLC_003", "VBonus_DLC_004", "VBonus_DLC_005", "VBonus_DLC_006", "VBonus_DLC_007", "VBonus_DLC_008",
          "VBonus_DLC_009", "VBonus_DLC_010", "VBonus_DLC_011", "VBonus_DLC_012", "VBonus_DLC_013", "VBonus_DLC_014", "VBonus_DLC_015"]),
    ("Dark World", &[], &[], &["Vbonus_067"]),
    ("Unreality", &[], &["EVENT_KEYITEM_005", "EVENT_YOZORA_001"], &[]),
    ("Sora", &[Cat::LevelUp, Cat::ChrInit], &[], &[]),
    ("Equipment Abilities", &[Cat::EquipItem], &[], &[]),
    ("Data Battle Rewards", &[],
        &["EVENT_DATAB_001", "EVENT_DATAB_002", "EVENT_DATAB_003", "EVENT_DATAB_004", "EVENT_DATAB_005", "EVENT_DATAB_006", "EVENT_DATAB_007",
          "EVENT_DATAB_008", "EVENT_DATAB_009", "EVENT_DATAB_010", "EVENT_DATAB_011", "EVENT_DATAB_012", "EVENT_DATAB_013"], &[]),
    ("Moogle Workshop", &[Cat::SynthesisItem, Cat::WeaponEnhance], &[], &[]),
    ("Fullcourse Abilities", &[Cat::FullcourseAbility], &[], &[]),
    ("Lucky Emblems", &[Cat::LuckyMark], &[], &[]),
    ("Flantastic Flans", &[], &[],
        &["VBonus_Minigame007", "VBonus_Minigame008", "VBonus_Minigame009", "VBonus_Minigame010", "VBonus_Minigame011", "VBonus_Minigame012", "VBonus_Minigame013"]),
    ("Minigames", &[], &[],
        &["VBonus_Minigame001", "VBonus_Minigame002", "VBonus_Minigame003", "VBonus_Minigame004", "VBonus_Minigame005", "VBonus_Minigame006"]),
    ("Battlegates", &[],
        &["EVENT_REPORT_001a", "EVENT_REPORT_001b", "EVENT_REPORT_002a", "EVENT_REPORT_002b", "EVENT_REPORT_003a", "EVENT_REPORT_003b", "EVENT_REPORT_004a", "EVENT_REPORT_004b",
          "EVENT_REPORT_005a", "EVENT_REPORT_005b", "EVENT_REPORT_006a", "EVENT_REPORT_006b", "EVENT_REPORT_007a", "EVENT_REPORT_007b", "EVENT_REPORT_008a", "EVENT_REPORT_008b",
          "EVENT_REPORT_009a", "EVENT_REPORT_009b", "EVENT_REPORT_010a", "EVENT_REPORT_010b", "EVENT_REPORT_011a", "EVENT_REPORT_011b", "EVENT_REPORT_012a", "EVENT_REPORT_012b",
          "EVENT_REPORT_013a", "EVENT_REPORT_013b", "EVENT_REPORT_014"], &[]),
    ("Always On", &[],
        &["EVENT_KEYBLADE_012", "EVENT_KEYBLADE_013", "EVENT_HEARTBINDER_001", "EVENT_KEYITEM_001", "EVENT_KEYITEM_003", "EVENT_KEYITEM_004"], &[]),
];

pub fn pool_of(cat: Cat, sub: &str) -> &'static str {
    match cat {
        Cat::FoodItemEffectStat => return "Food Effect Stats",
        Cat::BaseCharStat => return "Base Sora Stats",
        Cat::LevelUpStat => return "Level Up Stats",
        Cat::EquipItemStat => return "Equipment Stats",
        Cat::WeaponEnhanceStat => return "Keyblade Enhance Stats",
        _ => {}
    }
    let found = POOLS.iter().find(|p| match cat {
        Cat::Event => p.2.contains(&sub),
        Cat::VBonus => p.3.contains(&sub),
        _ => p.1.contains(&cat),
    });
    found.map_or("", |p| p.0)
}

const IMPORTANT: [&str; 17] = [
    "KEY", "REPORT", "LSI", "WEP", "ACC", "PRT", "LIBRA", "DODGE", "AIRSLIDE", "REFLECT_GUARD", "POLE_SPIN", "WALL_KICK",
    "AIR_RECOVERY", "DOUBLEFLIGHT", "LAST_LEAVE", "COMBO_LEAVE", "MELEM",
];

const REPLACEABLE_ABILITIES: [&str; 84] = [
    "SLASH_UPPER", "AIR_ROLL_BEAT", "AIR_DOWN", "TRIPPLE_SLASH", "CHARGE_THRUST", "MAGICFLUSH", "MP_SAFETY", "EXPZERO",
    "FRIEND_AID", "COMBO_PLUS", "AIRCOMBO_PLUS", "FIRE_UP", "BLIZZARD_UP", "THUNDER_UP", "WATER_UP", "AERO_UP",
    "WIZZARD_STAR", "LUCK_UP", "ITEM_UP", "PRIZE_DRAW", "FOCUS_ASPIR", "ATTRACTION_TIME", "LINK_BOOST", "FORM_TIME",
    "DEFENDER", "CRITICAL_HALF", "DAMAGE_ASPIR", "MP_HASTE", "MP_HASTERA", "WALK_REGENE", "WALK_HEALING", "MAGIC_DRAW",
    "ATTRACTION_UP", "BURN_GUARD", "CLOUD_GUARD", "SNEEZE_GUARD", "FREEZE_GUARD", "DISCHARGE_GUARD", "STUN_GUARD",
    "COUNTER_UP", "AUTO_FINISH", "FORM_UP", "MAGIC_TIME", "AUTO_LOCK_MAGIC", "MP_LEAVE", "FULLMP_BURST", "HARVEST",
    "HP_CONVERTER", "MP_CONVERTER", "MUNNY_CONVERTER", "ENDLESS_MAGIC", "FP_CONVERTER", "FIRE_ASPIR", "BLIZZARD_ASPIR",
    "THUNDER_ASPIR", "WATER_ASPIR", "AERO_ASPIR", "DARK_ASPIR", "SONIC_SLASH", "SONIC_DOWN", "SUMMERSALT",
    "BATTLE_GRAPHER", "CHARISMA_CHEF", "POWER_CURE", "LUNCH_TIME", "POWER_LUNCH", "OVER_TIME", "BEST_CONDITION",
    "PRIZE_FEEVER", "MILLIONAIRE", "CURAGAN", "CHARGE_BERSERK", "GRAND_MAGIC", "FIRAGAN", "BLIZZAGAN", "THUNDAGAN",
    "WATAGAN", "AEROGAN", "MAGIC_ROULETTE", "UNISON_FIRE", "UNISON_BLIZZARD", "UNISON_THUNDER", "FUSION_SPIN",
    "FUSION_ROCKET",
];

/// Something you may need to finish the game, or that's worth looking for.
fn is_important(value: &str) -> bool {
    if value.contains("Ability") && REPLACEABLE_ABILITIES.iter().any(|a| value.contains(a)) {
        return false;
    }
    IMPORTANT.iter().any(|i| value.contains(i))
}

/// Bonuses you get early on Critical, with what they hold by default.
const CRITICAL_BONUSES: [(&str, &[(&str, &str)]); 13] = [
    ("Vbonus_017", &[("Sora_Ability1", "ETresAbilityKind::AIR_RECOVERY\0")]),
    ("Vbonus_026", &[("Sora_Ability1", "ETresAbilityKind::GUARD_COUNTER\0")]),
    ("Vbonus_028", &[("Sora_Ability1", "ETresAbilityKind::SLASH_UPPER\0")]),
    ("Vbonus_032", &[("Sora_Ability1", "ETresAbilityKind::REVENGEIMPACT\0")]),
    ("Vbonus_036", &[("Sora_Ability1", "ETresAbilityKind::COMBO_MASTER\0")]),
    ("Vbonus_041", &[("Sora_Ability1", "ETresAbilityKind::AIR_ROLL_BEAT\0")]),
    ("Vbonus_045", &[("Sora_Ability1", "ETresAbilityKind::RISKDODGE\0")]),
    ("Vbonus_049", &[("Sora_Ability1", "ETresAbilityKind::AIRSLIDE\0"), ("Sora_Bonus2", "ETresVictoryBonusKind::ACC_SLOT_UP1\0")]),
    ("Vbonus_050", &[("Sora_Ability1", "ETresAbilityKind::SUPERSLIDE\0"), ("Sora_Bonus2", "ETresVictoryBonusKind::MP_UP5\0")]),
    ("Vbonus_055", &[("Sora_Ability1", "ETresAbilityKind::SUPERSLIDE\0")]),
    ("Vbonus_058", &[("Sora_Ability1", "ETresAbilityKind::REVENGEDIVE\0")]),
    ("Vbonus_060", &[("Sora_Ability1", "ETresAbilityKind::AIRSLIDE\0")]),
    ("Vbonus_069", &[("Sora_Ability1", "ETresAbilityKind::REVENGE_EX\0"), ("Sora_Bonus2", "ETresVictoryBonusKind::ITEM_SLOT_UP1\0")]),
];

/// Chests that have had trouble giving abilities or bonuses.
const PROBLEM_CHESTS: [(Cat, &str); 13] = [
    (Cat::TreasureMI, "MI_SBOX_013"),
    (Cat::TreasureFZ, "FZ_SBOX_005"),
    (Cat::TreasureFZ, "FZ_SBOX_011"),
    (Cat::TreasureFZ, "FZ_SBOX_013"),
    (Cat::TreasureFZ, "FZ_SBOX_015"),
    (Cat::TreasureFZ, "FZ_SBOX_016"),
    (Cat::TreasureBX, "BX_SBOX_016"),
    (Cat::TreasureCA, "CA_SBOX_020"),
    (Cat::TreasureCA, "CA_SBOX_042"),
    (Cat::TreasureCA, "CA_SBOX_043"),
    (Cat::TreasureCA, "CA_SBOX_044"),
    (Cat::TreasureCA, "CA_SBOX_045"),
    (Cat::TreasureBT, "BT_SBOX_003"),
];

/// The levels where the Vitality and Balance routes get what Wisdom gets at `level`.
fn level_routes(level: i32) -> (i32, i32) {
    match level {
        2 => (6, 6),
        4 => (16, 14),
        6 => (4, 12),
        9 => (30, 24),
        12 => (44, 18),
        14 => (9, 16),
        16 => (40, 32),
        18 => (12, 28),
        20 => (46, 36),
        24 => (50, 42),
        26 => (28, 4),
        28 => (14, 26),
        30 => (18, 38),
        32 => (48, 34),
        34 => (34, 40),
        36 => (36, 9),
        38 => (38, 48),
        40 => (24, 20),
        42 => (20, 44),
        44 => (2, 46),
        46 => (26, 50),
        48 => (42, 30),
        50 => (32, 2),
        n => (n, n),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Needs {
    Any,
    Ability,
    Bonus,
    Item,
    Keyblade,
}

impl Needs {
    fn of(cat: Cat, name: &str) -> Self {
        match cat {
            Cat::ChrInit if name == "Weapon" => Needs::Item,
            Cat::ChrInit | Cat::EquipItem | Cat::FullcourseAbility | Cat::WeaponEnhance => Needs::Ability,
            Cat::SynthesisItem | Cat::LuckyMark => Needs::Item,
            _ => Needs::Any,
        }
    }

    fn accepts(self, value: &str) -> bool {
        match self {
            Needs::Any => true,
            Needs::Ability => value.contains("ETresAbilityKind::"),
            Needs::Bonus => value.contains("ETresVictoryBonusKind::"),
            Needs::Item => !value.contains("Ability") && !value.contains("Bonus"),
            Needs::Keyblade => {
                value.contains("KEYBLADE") && !value.contains("KEYBLADE_SO_018") && !value.contains("KEYBLADE_SO_019")
            }
        }
    }
}

/// Whether the game can give `value` from this slot.
pub fn fits(cat: Cat, name: &str, value: &str) -> bool {
    if cat == Cat::ChrInit && name == "Weapon" { Needs::Keyblade.accepts(value) } else { Needs::of(cat, name).accepts(value) }
}

/// Type B and C follow type A, and Sora's keyblade is picked separately.
fn is_derived(cat: Cat, name: &str) -> bool {
    name == "TypeB" || name == "TypeC" || (cat == Cat::ChrInit && name == "Weapon")
}

// A pick usually lands within a few hundred tries, so this only runs out when nothing can fit.
const MAX_TRIES: usize = 1_000_000;

struct Randomizer<'a> {
    rng: Random,
    /// Pools set to Randomize.
    pools: Vec<&'a str>,
    can_be_none: bool,
    legacy: bool,
    /// Tables and rows that are finished, so nothing gets swapped back into them.
    blocked_cats: Vec<Cat>,
    blocked_keys: Vec<String>,
}

impl Randomizer<'_> {
    fn is_empty_slot(&self, value: &str) -> bool {
        value.contains("NONE") && !self.can_be_none
    }

    fn is_random(&self, cat: Cat, sub: &str) -> bool {
        self.pools.contains(&pool_of(cat, sub))
    }

    fn pick<'o, V>(&mut self, map: &'o IndexMap<String, V>) -> (&'o str, &'o V) {
        let (k, v) = map.get_index(self.rng.index(map.len())).unwrap();
        (k, v)
    }

    fn pick_cat<'o>(&mut self, o: &'o Options) -> (Cat, &'o Table) {
        let (cat, table) = o.get_index(self.rng.index(o.len())).unwrap();
        (*cat, table)
    }

    /// Takes a random item out of what's left to hand out.
    fn draw(&mut self, left: &mut Options) -> Result<String> {
        for _ in 0..MAX_TRIES {
            if left.is_empty() {
                break;
            }
            let (cat, table) = self.pick_cat(left);
            let (sub, row) = self.pick(table);
            let (name, value) = self.pick(row);
            if cat == Cat::ChrInit && name == "Weapon" && row.len() > 1 {
                continue;
            }
            let (sub, name, value) = (sub.to_string(), name.to_string(), value.clone());
            left[&cat][&sub].shift_remove(&name);
            if left[&cat][&sub].is_empty() {
                left[&cat].shift_remove(&sub);
            }
            if left[&cat].is_empty() {
                left.shift_remove(&cat);
            }
            return Ok(value);
        }
        bail!("ran out of items to hand out")
    }

    /// Finds a random slot outside of `not`, giving up after 1000 tries.
    fn find(&mut self, o: &Options, needs: Needs, not: Cat, skip_important: bool) -> Option<Slot> {
        for _ in 0..1000 {
            let (cat, table) = self.pick_cat(o);
            if table.is_empty() || cat == not {
                continue;
            }
            let (sub, row) = self.pick(table);
            if sub.contains("GIVESORA") || !self.is_random(cat, sub) || row.is_empty() {
                continue;
            }
            let (name, value) = self.pick(row);
            if self.is_empty_slot(value)
                || is_derived(cat, name)
                || !needs.accepts(value)
                || (needs == Needs::Item && value.contains("NONE"))
                || (skip_important && is_important(value))
            {
                continue;
            }
            return Some(Slot { cat, sub: sub.into(), name: name.into(), value: value.clone() });
        }
        None
    }

    /// Swaps `slot` with a random other slot, as long as each item fits its new place.
    fn swap(&mut self, o: &mut Options, needs: Needs, slot: &Slot, allow_important: bool) -> Result<()> {
        // The old client let some of these through, so Lucky Emblems could end up with an ability they can't give
        let needs = if needs == Needs::Any && !self.legacy { Needs::of(slot.cat, &slot.name) } else { needs };
        for _ in 0..MAX_TRIES {
            let (cat, table) = self.pick_cat(o);
            if table.is_empty() || (cat == slot.cat && cat == Cat::SynthesisItem) {
                continue;
            }
            let (sub, row) = self.pick(table);
            if sub.contains("GIVESORA") || row.is_empty() || !self.is_random(cat, sub) || self.blocked_cats.contains(&cat) {
                continue;
            }
            let (name, value) = self.pick(row);
            let blocked = |k: &str| self.blocked_keys.iter().any(|b| b == k);
            if blocked(sub)
                || (sub == "m_PlayerSora" && blocked(name))
                || self.is_empty_slot(value)
                || is_derived(cat, name)
                || !needs.accepts(value)
                || !Needs::of(cat, name).accepts(&slot.value)
                || (!allow_important && is_important(value))
            {
                continue;
            }
            let (sub, name, value) = (sub.to_string(), name.to_string(), value.clone());
            o[&cat][&sub][&name] = slot.value.clone();
            o[&slot.cat][&slot.sub][&slot.name] = value;
            return Ok(());
        }
        bail!(
            "couldn't find anywhere to move {} from {}, set more pools to Randomize or raise the Moogle Synthesis Limit",
            names::value(&slot.value),
            names::key(&slot.sub)
        )
    }

    /// Swaps a slot for something unimportant and keeps important things from coming back.
    fn replace_reward(&mut self, o: &mut Options, needs: Needs, cat: Cat, sub: &str, name: &str) -> Result<()> {
        let slot = slot(o, cat, sub, name);
        self.swap(o, needs, &slot, false)
    }

    fn run(&mut self, pool: &Pool, replace: &[&str]) -> Result<Options> {
        let mut left = Options::new();
        for (&cat, sub, name, value) in each(&DEFAULTS) {
            if sub.contains("GIVESORA") || !self.is_random(cat, sub) || self.is_empty_slot(value) || name == "TypeB" || name == "TypeC" {
                continue;
            }
            // The old client put Sora's keyblade in here too. There's no slot for it, so every seed lost a random item.
            if cat == Cat::ChrInit && name == "Weapon" && !self.legacy {
                continue;
            }
            put(&mut left, cat, sub, name, value.clone());
        }

        let mut o = Options::new();
        for p in self.pools.clone() {
            for (cat, sub, name, value) in pool_slots(p) {
                if self.is_empty_slot(value) || is_derived(cat, name) {
                    continue;
                }
                let value = self.draw(&mut left)?;
                put(&mut o, cat, sub, name, value);
            }
        }

        for s in all_slots(&o) {
            let s = slot(&o, s.cat, &s.sub, &s.name);
            let needs = Needs::of(s.cat, &s.name);
            if !self.is_empty_slot(&s.value) && !needs.accepts(&s.value) {
                self.swap(&mut o, needs, &s, true)?;
            }
        }

        for p in replace {
            for (cat, sub, name, value) in pool_slots(p) {
                if self.is_empty_slot(value) || name == "TypeB" || name == "TypeC" || name == "Weapon" || !is_important(value) {
                    continue;
                }
                let needs = if cat == Cat::Event { Needs::Item } else { Needs::of(cat, name) };
                let mut found = None;
                for _ in 0..1000 {
                    found = self.find(&o, needs, cat, true);
                    if found.is_some() {
                        break;
                    }
                }
                let Some(found) = found else { bail!("nothing left to replace {} with", names::value(value)) };
                put(&mut o, cat, sub, name, found.value);
                put(&mut o, found.cat, &found.sub, &found.name, value.clone());
            }
        }

        for (&cat, sub, name, value) in each(&DEFAULTS) {
            o.entry(cat).or_default().entry(sub.into()).or_default().entry(name.into()).or_insert_with(|| value.clone());
        }

        self.exceptions(&mut o, pool)?;
        self.limiters(&mut o, pool)?;
        self.clean_up(&mut o)?;
        if !pool.exception("Default Base Abilities") {
            give_default_abilities(&mut o, self.legacy);
        }
        Ok(o)
    }

    /// Puts Sora's default abilities back where they started.
    fn restore_abilities(&mut self, o: &mut Options, critical: bool) -> Result<()> {
        for name in keys(&o[&Cat::ChrInit]["m_PlayerSora"]) {
            if name == "Weapon" || name.contains("Crit") != critical {
                continue;
            }
            let ability = DEFAULTS[&Cat::ChrInit]["m_PlayerSora"][&name].clone();
            self.blocked_keys.push(name.clone());
            let current = slot(o, Cat::ChrInit, "m_PlayerSora", &name);
            if current.value == ability {
                continue;
            }
            let found = first(o, |_, sub, _, v| !sub.contains("GIVESORA") && v == ability);
            o[&Cat::ChrInit]["m_PlayerSora"][&name] = ability;
            if let Some(found) = found {
                let needs = Needs::of(found.cat, &found.name);
                self.swap(o, needs, &Slot { value: current.value, ..found }, false)?;
            }
        }
        Ok(())
    }

    fn restore_critical_bonuses(&mut self, o: &mut Options) -> Result<()> {
        let (mut air_slides, mut super_slides) = (Vec::new(), Vec::new());
        // The old client stopped at the first Vbonus_069 it saw, which skipped worlds that aren't randomized
        let order = keys(&o[&Cat::VBonus]);
        let last = order.iter().position(|k| k == "Vbonus_069").unwrap_or(0);
        let order = if self.legacy { &order[..=last] } else { &order[..] };
        for (sub, defaults) in order.iter().filter_map(|k| CRITICAL_BONUSES.iter().find(|b| b.0 == k)) {
            let sub = *sub;
            self.blocked_keys.push(sub.into());
            for &(name, default) in *defaults {
                // Sora's own Air Slide and Superslide stay with him, and each one found is only used once
                let (sora, seen) = match default {
                    d if d.contains("AIRSLIDE") => ("EquipAbility2", Some(&mut air_slides)),
                    d if d.contains("SUPERSLIDE") => ("EquipAbility5", Some(&mut super_slides)),
                    _ => ("", None),
                };
                let usable = |s: &str, n: &str, v: &str| !s.contains("GIVESORA") && s != sub && n != sora && v == default;
                let cat = first(o, |_, s, n, v| usable(s, n, v) && !seen.as_ref().is_some_and(|l| l.contains(&s.to_string())));
                let Some(Slot { cat, .. }) = cat else { continue };
                let found = first(o, |c, s, n, v| c == cat && usable(s, n, v)).unwrap();
                if let Some(seen) = seen {
                    seen.push(sub.to_string());
                }
                let current = o[&Cat::VBonus][sub][name].clone();
                if current == default {
                    continue;
                }
                o[&Cat::VBonus][sub][name] = default.into();
                let needs = Needs::of(found.cat, &found.name);
                self.swap(o, needs, &Slot { value: current, ..found }, false)?;
            }
        }
        Ok(())
    }

    fn exceptions(&mut self, o: &mut Options, pool: &Pool) -> Result<()> {
        if pool.exception("Default Base Abilities") {
            self.restore_abilities(o, false)?;
        }
        if pool.exception("Default Critical Abilities") {
            self.restore_abilities(o, true)?;
        }
        if pool.exception("Default Bonus Critical Abilities") {
            self.restore_critical_bonuses(o)?;
        }
        if pool.exception("Replace Classic Kingdom Reward") {
            self.replace_reward(o, Needs::Item, Cat::Event, "TresUIMobilePortalDataAsset", "Reward")?;
            self.blocked_keys.push("TresUIMobilePortalDataAsset".into());
        }
        if pool.exception("Replace Little Chef's Reward") {
            self.replace_reward(o, Needs::Item, Cat::Event, "EVENT_KEYBLADE_010", "RandomizedItem")?;
            self.blocked_keys.push("EVENT_KEYBLADE_010".into());
        }
        if pool.exception("Replace Golden Herc Rewards") {
            for key in ["EVENT_002", "EVENT_003", "EVENT_004", "EVENT_005", "EVENT_006", "EVENT_007"] {
                self.replace_reward(o, Needs::Item, Cat::Event, key, "RandomizedItem")?;
                self.blocked_keys.push(key.into());
            }
        }
        if pool.exception("Replace Sora Collection Rewards") {
            for key in ["Vbonus_083", "Vbonus_084"] {
                for name in keys(&o[&Cat::VBonus][key]) {
                    if !self.is_empty_slot(&o[&Cat::VBonus][key][&name]) {
                        self.replace_reward(o, Needs::Any, Cat::VBonus, key, &name)?;
                    }
                }
                self.blocked_keys.push(key.into());
            }
        }
        if pool.exception("Replace Photo Missions") {
            for mission in 61..=80 {
                let key = format!("IS_{mission}");
                for name in keys(&o[&Cat::SynthesisItem][&key]) {
                    self.replace_reward(o, Needs::Item, Cat::SynthesisItem, &key, &name)?;
                }
                self.blocked_keys.push(key);
            }
        }
        if pool.exception("Extra Movement") {
            for ability in ["DODGE", "AIRSLIDE", "AIRDODGE", "SUPERSLIDE", "POLE_SPIN", "WALL_KICK", "GLIDE", "SUPERJUMP"] {
                for _ in 0..2 {
                    self.add_ability(o, ability);
                }
            }
        }
        if pool.exception("Safe Magic Locations") {
            for sub in keys(&o[&Cat::LevelUp]) {
                for name in keys(&o[&Cat::LevelUp][&sub]) {
                    let s = slot(o, Cat::LevelUp, &sub, &name);
                    if !is_derived(s.cat, &name) && s.value.contains("MELEM") {
                        self.swap(o, Needs::Any, &s, true)?;
                    }
                }
            }
            let forbidden = [
                (Cat::TreasureTS, &["TS_LBOX_001", "TS_SBOX_001", "TS_SBOX_002"][..]),
                (Cat::TreasureTT, &["TT_LBOX_001", "TT_SBOX_001", "TT_SBOX_002", "TT_SBOX_003", "TT_SBOX_004"][..]),
            ];
            for (cat, chests) in forbidden {
                for chest in chests {
                    let s = slot(o, cat, chest, "Treasure");
                    if s.value.contains("MELEM") {
                        self.swap(o, Needs::Any, &s, true)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Overwrites a random material. Does nothing if there's no material left, as it's only a bonus.
    fn add_ability(&mut self, o: &mut Options, ability: &str) {
        for _ in 0..MAX_TRIES {
            let (cat, table) = self.pick_cat(o);
            if table.is_empty() {
                continue;
            }
            let (sub, row) = self.pick(table);
            if sub.contains("GIVESORA") || row.is_empty() || !self.is_random(cat, sub) {
                continue;
            }
            let (name, value) = self.pick(row);
            if self.is_empty_slot(value) || is_derived(cat, name) || Needs::of(cat, name) == Needs::Item || !value.contains("MAT") {
                continue;
            }
            let (sub, name) = (sub.to_string(), name.to_string());
            o[&cat][&sub][&name] = format!("ETresAbilityKind::{ability}\0");
            return;
        }
    }

    fn limiters(&mut self, o: &mut Options, pool: &Pool) -> Result<()> {
        let limit = pool.limit("Level Up Limit");
        if limit != 50 {
            for level in 2..=50 {
                let (b, c) = level_routes(level);
                let s = slot(o, Cat::LevelUp, &level.to_string(), "TypeA");
                if level.max(b).max(c) > limit && !self.is_empty_slot(&s.value) {
                    self.swap(o, Needs::Any, &s, false)?;
                }
            }
        }
        self.blocked_cats.push(Cat::LevelUp);

        let limit = pool.limit("Lucky Emblem Limit");
        if limit != 90 {
            for milestone in [10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 80, 90] {
                if milestone >= limit {
                    self.replace_reward(o, Needs::Any, Cat::LuckyMark, &milestone.to_string(), "Reward")?;
                }
            }
        }
        self.blocked_cats.push(Cat::LuckyMark);

        let mut important: Vec<_> = all_slots(o).filter(|s| s.cat == Cat::SynthesisItem && is_important(&s.value)).collect();
        while important.len() as i32 > pool.limit("Moogle Synthesis Limit").max(0) {
            let s = important.remove(self.rng.index(important.len()));
            self.swap(o, Needs::Item, &s, false)?;
        }
        // Heartbinders and the Golden Herc statue don't work from the shop
        for sub in keys(&o[&Cat::SynthesisItem]) {
            for name in keys(&o[&Cat::SynthesisItem][&sub]) {
                let s = slot(o, Cat::SynthesisItem, &sub, &name);
                if ["KEY_ITEM06", "KEY_ITEM07", "KEY_ITEM08", "KEY_ITEM09", "KEY_ITEM10", "KEY_ITEM11"].iter().any(|k| s.value.contains(k)) {
                    self.swap(o, Needs::Item, &s, false)?;
                }
            }
        }
        self.blocked_cats.push(Cat::SynthesisItem);
        Ok(())
    }

    fn clean_up(&mut self, o: &mut Options) -> Result<()> {
        for (cat, chest) in PROBLEM_CHESTS {
            let s = slot(o, cat, chest, "Treasure");
            if s.value.contains("ETresAbilityKind::") || s.value.contains("ETresVictoryBonusKind::") {
                self.swap(o, Needs::Item, &s, true)?;
            }
        }
        for (sub, defaults) in CRITICAL_BONUSES {
            for (name, _) in defaults {
                let needs = if name.contains("Ability") { Needs::Ability } else { Needs::Bonus };
                let s = slot(o, Cat::VBonus, sub, name);
                if !needs.accepts(&s.value) {
                    self.swap(o, needs, &s, true)?;
                }
            }
        }
        share_levels(o);
        // Sora's weapon slot has its own ids for keyblades, so even his default one needs converting
        let mut weapon = slot(o, Cat::ChrInit, "m_PlayerSora", "Weapon").value;
        let found = self.find(o, Needs::Keyblade, Cat::ChrInit, false);
        if let (Some(s), true) = (found, self.pools.contains(&"Sora")) {
            o[&s.cat][&s.sub][&s.name] = names::keyblade_item(names::value(&weapon));
            weapon = s.value;
        }
        o[&Cat::ChrInit]["m_PlayerSora"]["Weapon"] = names::keyblade_weapon(names::value(&weapon));
        // Battlegates 2 and 7 aren't safe for anything important
        for gate in ["EVENT_REPORT_002a", "EVENT_REPORT_002b", "EVENT_REPORT_007a", "EVENT_REPORT_007b"] {
            self.replace_reward(o, Needs::Any, Cat::Event, gate, "RandomizedItem")?;
        }
        Ok(())
    }
}

/// Gives the other two routes what Wisdom gets, at their own levels.
fn share_levels(o: &mut Options) {
    for level in 2..=50 {
        let (b, c) = level_routes(level);
        let levels = &mut o[&Cat::LevelUp];
        let value = levels[&level.to_string()]["TypeA"].clone();
        levels[&b.to_string()]["TypeB"] = value.clone();
        levels[&c.to_string()]["TypeC"] = value;
    }
}

fn give_default_abilities(o: &mut Options, legacy: bool) {
    let has = |a: &str| o[&Cat::ChrInit]["m_PlayerSora"].values().any(|v| v.contains(a));
    let missing = [("EquipAbility0", "POLE_SPIN"), ("EquipAbility1", "DOUBLEFLIGHT"), ("EquipAbility2", "AIRSLIDE")]
        .map(|(name, a)| (name, a, has(a)));
    for (name, ability, has) in missing {
        if has {
            continue;
        }
        // The old client only skipped one of the mod's GIVESORA rows, and an item swapped into the others was gone
        let skip = |sub: &str| if legacy { sub == format!("GIVESORA_{ability}") } else { sub.contains("GIVESORA") };
        if let Some(s) = first(o, |_, sub, name, v| {
            !skip(sub) && v.contains(ability) && (legacy || (name != "TypeB" && name != "TypeC"))
        }) {
            let old = std::mem::replace(&mut o[&Cat::ChrInit]["m_PlayerSora"][name], s.value);
            o[&s.cat][&s.sub][&s.name] = old;
        }
    }
    if !legacy {
        share_levels(o);
    }
}

fn slot(o: &Options, cat: Cat, sub: &str, name: &str) -> Slot {
    Slot { cat, sub: sub.into(), name: name.into(), value: o[&cat][sub][name].clone() }
}

fn put(o: &mut Options, cat: Cat, sub: &str, name: &str, value: String) {
    o.entry(cat).or_default().entry(sub.into()).or_default().insert(name.into(), value);
}

/// A copy, for loops that change values as they go.
fn keys<V>(map: &IndexMap<String, V>) -> Vec<String> {
    map.keys().cloned().collect()
}

pub fn each(o: &Options) -> impl Iterator<Item = (&Cat, &str, &str, &String)> {
    o.iter().flat_map(|(c, t)| t.iter().flat_map(move |(s, r)| r.iter().map(move |(n, v)| (c, s.as_str(), n.as_str(), v))))
}

fn all_slots(o: &Options) -> impl Iterator<Item = Slot> + use<> {
    let all: Vec<_> = each(o).map(|(&cat, s, n, v)| Slot { cat, sub: s.into(), name: n.into(), value: v.clone() }).collect();
    all.into_iter()
}

fn first(o: &Options, mut test: impl FnMut(Cat, &str, &str, &str) -> bool) -> Option<Slot> {
    each(o).find(|&(&c, s, n, v)| test(c, s, n, v)).map(|(&cat, s, n, v)| Slot { cat, sub: s.into(), name: n.into(), value: v.clone() })
}

/// Default slots of a pool: its own tables first, then events, then bonuses.
fn pool_slots(pool: &str) -> impl Iterator<Item = (Cat, &'static str, &'static str, &'static String)> {
    let def = POOLS.iter().find(|p| p.0 == pool);
    let cats = def.into_iter().flat_map(|p| p.1.iter().copied().chain([Cat::Event, Cat::VBonus]));
    cats.flat_map(move |cat| {
        let (events, bonuses) = def.map(|p| (p.2, p.3)).unwrap();
        let rows = DEFAULTS[&cat].iter().filter(move |(sub, _)| match cat {
            Cat::Event => events.contains(&sub.as_str()),
            Cat::VBonus => bonuses.contains(&sub.as_str()),
            _ => true,
        });
        rows.flat_map(move |(sub, row)| row.iter().map(move |(n, v)| (cat, sub.as_str(), n.as_str(), v)))
    })
}

fn pools_with<'a>(pool: &'a Pool, names: &[&str], mode: Mode) -> Vec<&'a str> {
    pool.selections.iter().filter(|(k, m)| names.contains(&k.as_str()) && **m == mode).map(|(k, _)| k.as_str()).collect()
}

fn randomize_options(seed: &str, pool: &Pool, legacy: bool) -> Result<Options> {
    // worlds always go before the rest, whatever order the config file has them in
    let with = |mode| [pools_with(pool, &WORLD_POOLS, mode), pools_with(pool, &MISC_POOLS, mode)].concat();
    let pools: Vec<_> = with(Mode::Randomize);
    if pools.is_empty() {
        return Ok(DEFAULTS.clone());
    }
    let mut r = Randomizer {
        rng: Random::from_name(seed),
        pools,
        can_be_none: pool.exception("Can Be None"),
        legacy,
        blocked_cats: vec![],
        blocked_keys: vec![],
    };
    r.run(pool, &with(Mode::Replace))
}

fn randomize_stats(seed: &str, pool: &Pool, o: &mut Options) -> Result<()> {
    let mut rng = Random::from_name(seed);
    let negative = pool.exception("Allow Negative Stats");
    for boosted in [false, true] {
        let mode = if boosted { Mode::Boosted } else { Mode::Balanced };
        for name in pools_with(pool, &STAT_POOLS, mode) {
            let cat = match name {
                "Base Sora Stats" => Cat::BaseCharStat,
                "Level Up Stats" => Cat::LevelUpStat,
                "Keyblade Enhance Stats" => Cat::WeaponEnhanceStat,
                "Equipment Stats" => Cat::EquipItemStat,
                _ => Cat::FoodItemEffectStat,
            };
            // stats at level 1, every level builds on the one before
            let mut level: IndexMap<&str, i32> =
                [("AttackPower", 11), ("MagicPower", 12), ("DefensePower", 8), ("AbilityPoint", 28)].into();
            for (sub, row) in &DEFAULTS[&cat] {
                for (stat, default) in row {
                    let v: i32 = default.parse()?;
                    if v == 0 && !pool.exception("Allow All Stats") {
                        continue;
                    }
                    let (mut lo, hi) = match cat {
                        Cat::BaseCharStat if boosted => (120, 150),
                        Cat::BaseCharStat => (80, 120),
                        Cat::WeaponEnhanceStat => (v, v + if boosted { 3 } else { 2 }),
                        Cat::EquipItemStat if stat.contains("Resist") => {
                            let by = if boosted { 50 } else { 25 };
                            ((v - by).abs(), v + by)
                        }
                        Cat::LevelUpStat => (level[stat.as_str()], level[stat.as_str()] + if boosted { 7 } else { 3 }),
                        _ => (v, v + if boosted { 6 } else { 4 }),
                    };
                    if !negative {
                        lo = lo.max(0);
                    }
                    let mut new = rng.range(lo, hi);
                    if negative && cat != Cat::BaseCharStat && rng.range(0, 100) % 2 == 0 {
                        new = -new;
                    }
                    if cat == Cat::LevelUpStat {
                        level[stat.as_str()] = new;
                    }
                    put(o, cat, sub, stat, new.to_string());
                }
            }
        }
    }
    Ok(())
}

fn randomize_enemies(seed: &str) -> IndexMap<String, Enemy> {
    let mut rng = Random::from_name(seed);
    let mut shuffled = |kind: Option<&str>| {
        let mut list: Vec<_> = DEFAULT_ENEMIES
            .iter()
            .filter(|(name, _)| match kind {
                Some(k) => name.contains(k),
                None => !name.contains("Boss)"),
            })
            .map(|(_, e)| e.enemy_path.as_str())
            .collect();
        if kind.is_none() {
            // regular enemies are swapped per type
            list = list.into_iter().collect::<indexmap::IndexSet<_>>().into_iter().collect();
        }
        let original = list.clone();
        rng.shuffle(&mut list);
        (original, list)
    };
    let (_, minis) = shuffled(Some("(Mini-Boss)"));
    let (_, bosses) = shuffled(Some("(Boss)"));
    let (types, to) = shuffled(None);
    let (mut minis, mut bosses) = (minis.into_iter(), bosses.into_iter());
    let mut out = DEFAULT_ENEMIES.clone();
    for (name, enemy) in &mut out {
        enemy.enemy_path = if name.contains("(Mini-Boss)") {
            minis.next().unwrap()
        } else if name.contains("(Boss)") {
            bosses.next().unwrap()
        } else {
            to[types.iter().position(|t| *t == enemy.enemy_path).unwrap()]
        }
        .into();
    }
    out
}

fn randomize_bosses(seed: &str, pool: &Pool, legacy: bool) -> IndexMap<String, String> {
    let mut rng = Random::from_name(seed);
    let mut out = DEFAULT_BOSSES.clone();
    let swapped: Vec<String> = keys(&out)
        .into_iter()
        .filter(|id| {
            let name = names::boss(id);
            !(pool.exception("Default Data Battles") && name.contains("Data ")
                || pool.exception("Default End Game Battles") && (name.contains("Armored Xehanort") || name.contains("Master Xehanort "))
                || pool.exception("Default Yozora Battle") && name.contains("Yozora"))
        })
        .collect();
    let mut list: Vec<_> = swapped.iter().map(|id| out[id].clone()).collect();
    rng.shuffle(&mut list);
    for (id, boss) in swapped.iter().zip(list) {
        out[id] = boss;
    }
    // Skoll doesn't work in the Gigas fight. The old client checked for this too, but never matched because of the \0.
    if !legacy && out["BOSS_007"] == "e_ex731_Pawn\0" {
        let others: Vec<_> = swapped.iter().filter(|id| *id != "BOSS_007").collect();
        let other = others[rng.index(others.len())];
        let (a, b) = (out["BOSS_007"].clone(), out[other].clone());
        out["BOSS_007"] = b;
        out[other] = a;
    }
    out
}

fn randomize_party(seed: &str, pool: &Pool) -> IndexMap<String, String> {
    let mut rng = Random::from_name(seed);
    let mut out = DEFAULT_PARTY.clone();
    let keep = |id: &str| {
        let name = names::party(id);
        pool.exception("Default Donald & Goofy") && (name.contains("Donald") || name.contains("Goofy"))
    };
    let mut list: Vec<_> = out.iter().filter(|(id, _)| !keep(id)).map(|(_, v)| v.clone()).collect();
    rng.shuffle(&mut list);
    for ((_, member), new) in out.iter_mut().filter(|(id, _)| !keep(id)).zip(list) {
        *member = new;
    }
    out
}

/// `legacy` gives exactly what version 1.3.5 and the website give, bugs included. It's needed to read their spoiler logs.
pub fn randomize(seed: &str, pool: &Pool, legacy: bool) -> Result<Randomized> {
    let mut options = randomize_options(seed, pool, legacy)?;
    randomize_stats(seed, pool, &mut options)?;
    put(&mut options, Cat::EXP, "EXP", "Multiplier", pool.exp_multiplier.to_string());
    let on = |name: &str| pool.selections.get(name) == Some(&Mode::Randomize);
    Ok(Randomized {
        options,
        enemies: if on("Enemies") { randomize_enemies(seed) } else { Default::default() },
        bosses: if on("Bosses") { randomize_bosses(seed, pool, legacy) } else { Default::default() },
        party: if on("Party Members") { randomize_party(seed, pool) } else { Default::default() },
    })
}

/// Swaps two slots by hand. Sora's weapon slot uses different ids for the same keyblades, so those get converted.
/// The same slot twice sets it to the second value, which is how stats are changed.
pub fn swap_slots(o: &mut Options, a: &Slot, b: &Slot, legacy: bool) {
    let convert = |to: &Slot, value: &str| {
        if to.cat == Cat::ChrInit && to.name == "Weapon" {
            names::keyblade_weapon(names::value(value))
        } else if value.contains("ETresItemDefWeapon") {
            names::keyblade_item(names::value(value))
        } else {
            value.to_string()
        }
    };
    put(o, b.cat, &b.sub, &b.name, convert(b, &a.value));
    put(o, a.cat, &a.sub, &a.name, convert(a, &b.value));
    if !legacy {
        share_levels(o);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(o: &Options) -> Vec<String> {
        let mut all: Vec<_> = each(o)
            .filter(|(c, s, n, v)| !c.is_stat() && !s.contains("GIVESORA") && !matches!(*n, "TypeB" | "TypeC") && is_important(v))
            .map(|(_, _, _, v)| names::value(v).to_string())
            .collect();
        all.sort();
        all
    }

    #[test]
    fn no_important_item_is_lost() {
        let mut pool = Preset::default().pool;
        // these add abilities on purpose
        pool.exceptions["Extra Movement"] = false;
        for i in 0..40 {
            let o = randomize(&format!("seed{i}"), &pool, false).unwrap().options;
            assert_eq!(items(&o), items(&DEFAULTS), "seed{i}");
        }
    }

    #[test]
    fn every_item_fits_its_slot() {
        for i in 0..40 {
            let o = randomize(&format!("fit{i}"), &Preset::default().pool, false).unwrap().options;
            for (&cat, sub, name, value) in each(&o) {
                assert!(cat.is_stat() || value.contains("NONE") || fits(cat, name, value), "{cat:?} {sub} {name} {value}");
            }
        }
    }

    #[test]
    fn skoll_never_replaces_gigas() {
        let mut pool = Preset::default().pool;
        pool.selections["Bosses"] = Mode::Randomize;
        for i in 0..500 {
            let bosses = randomize_bosses(&format!("boss{i}"), &pool, false);
            assert_ne!(bosses["BOSS_007"], "e_ex731_Pawn\0");
        }
    }

    #[test]
    fn impossible_settings_give_an_error_instead_of_hanging() {
        let mut pool = Preset::default().pool;
        for name in WORLD_POOLS.iter().chain(&MISC_POOLS) {
            pool.selections[*name] = Mode::Vanilla;
        }
        pool.selections["Fullcourse Abilities"] = Mode::Randomize;
        assert!(randomize("x", &pool, false).is_err());
    }
}
