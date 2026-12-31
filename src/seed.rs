//! Turns a randomized set of options into the files the game loads.

use crate::{
    assets,
    config::*,
    hints,
    randomizer::{Cat, Enemy, Options, Randomized, Slot, each},
    rng::Random,
    tables::{self, Header, Table},
};
use anyhow::{Context, Result};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Path inside the pak, and contents.
pub type Files = BTreeMap<String, Vec<u8>>;

const ROOT: &str = "KINGDOM HEARTS III";

fn add(files: &mut Files, path: &str, table: Table) -> Result<()> {
    let (asset, exp) = table.finish()?;
    files.insert(format!("{ROOT}/{path}.uasset"), asset);
    files.insert(format!("{ROOT}/{path}.uexp"), exp);
    Ok(())
}

pub fn build(seed: &str, r: &Randomized, preset: &Preset, legacy: bool) -> Result<Files> {
    let mut files = Files::new();
    let qol: BTreeMap<&str, bool> = QOL
        .iter()
        .map(|&(group, name, id, on, _)| (id, preset.qol.selections.get(group).and_then(|g| g.get(name)).copied().unwrap_or(on)))
        .collect();
    items(&mut files, &r.options, qol["ITEM_004"])?;
    stats(&mut files, &r.options)?;
    quality_of_life(&mut files, &qol, legacy)?;
    hint_files(&mut files, seed, r, preset, legacy)?;

    let path = "Content/Load/Tres/TresCompletionData";
    let mut t = Table::load(path)?;
    t.set_conditions("CompletionItems_001", "CompletionItems", &preset.clear.conditions)?;
    add(&mut files, path, t)?;

    enemies(&mut files, seed, &r.enemies, preset.pool.exception("Enemy Chaos"))?;

    let path = "Content/Load/Tres/TresBossData";
    let mut t = Table::load(path)?;
    for (id, boss) in &r.bosses {
        t.set_name(id, "RandomizedBoss", boss)?;
    }
    add(&mut files, path, t)?;

    let path = "Content/Load/Tres/TresPartyData";
    let mut t = Table::load(path)?;
    let keep_friends = preset.pool.exception("Default Donald & Goofy");
    for (id, member) in &r.party {
        let name = crate::names::party(id);
        if keep_friends && (name.contains("Donald") || name.contains("Goofy")) {
            continue;
        }
        if preset.pool.exception("Party Chaos") {
            t.set_bool(id, "RandomizeConstantly", true)?;
        } else {
            t.set_name(id, "RandomizedMember", member)?;
        }
    }
    add(&mut files, path, t)?;

    keyblade_color(&mut files, seed)?;
    // legacy mode has to match the old client's files, so those seeds still ask in the game
    if !legacy {
        starting_choices(&mut files, &preset.start)?;
    }
    Ok(files)
}

fn table_path(cat: Cat) -> Option<String> {
    Some(match cat {
        Cat::ChrInit => "Content/Load/Common/TresChrInitData".into(),
        Cat::EquipItem => "Content/Load/Tres/TresEquipItemData".into(),
        Cat::FullcourseAbility => "Content/Load/Tres/TresFullcourseAbilityList".into(),
        Cat::LevelUp => "Content/DataTable/Player/LevelUp/p_ex001_LevelUpData".into(),
        Cat::LuckyMark => "Content/Load/Tres/TresLuckyMarkMilestoneRewardData".into(),
        Cat::VBonus => "Content/Load/Tres/TresVBonusData".into(),
        Cat::WeaponEnhance => "Content/Load/Tres/ItemSynthesis/TresItemWeaponEnhanceData".into(),
        Cat::Event => "Content/Load/Tres/TresEventData".into(),
        Cat::SynthesisItem => "Content/Load/Tres/ItemSynthesis/TresItemSynthesisData".into(),
        c if format!("{c:?}").starts_with("Treasure") => {
            let world = format!("{c:?}").split_off(8);
            format!("Content/Load/Tres/TresTreasureData{world}")
        }
        _ => return None,
    })
}

/// Bonuses and level ups can only hold abilities or bonuses, so the mod reads anything else from a second table.
fn second_table(cat: Cat) -> Option<&'static str> {
    match cat {
        Cat::LevelUp => Some("Content/DataTable/Player/LevelUp/p_ex001_LevelUpLookupData"),
        Cat::VBonus => Some("Content/Load/Tres/TresVBonusTableAlt"),
        Cat::Event => Some("Content/Game/UI/Data/MobilePortal/MobilePortalDataAsset"),
        _ => None,
    }
}

fn items(files: &mut Files, o: &Options, free_upgrades: bool) -> Result<()> {
    for (&cat, table) in o {
        let Some(path) = table_path(cat) else { continue };
        let mut t = Table::load(&path)?;
        let mut second = second_table(cat).map(|p| Table::load(p).map(|t| (p, t))).transpose()?;
        for (sub, row) in table {
            if sub.contains("GIVESORA") {
                continue;
            }
            for (name, value) in row {
                t.name_index(value)?;
                match (cat, name.as_str()) {
                    (Cat::ChrInit, "Weapon") => t.set_name_in_list(sub, "m_Weapons", 0, value)?,
                    (Cat::ChrInit, "HaveAbility") => t.set_name_in_list(sub, "m_HaveAbility", 0, value)?,
                    (Cat::ChrInit, "CritHaveAbility") => t.set_name_in_list(sub, "m_CriticalHaveAbility", 0, value)?,
                    (Cat::ChrInit, n) => {
                        let (list, i) = match n.strip_prefix("Crit") {
                            Some(n) => ("m_CriticalEquipAbility", n),
                            None => ("m_EquipAbility", n),
                        };
                        let i = i.strip_prefix("EquipAbility").and_then(|i| i.parse().ok()).with_context(|| format!("unknown slot {n}"))?;
                        t.set_name_in_list(sub, list, i, value)?;
                    }
                    (Cat::EquipItem, n) => {
                        let i = n.strip_prefix("Ability").and_then(|i| i.parse().ok()).with_context(|| format!("unknown slot {n}"))?;
                        t.set_name_in_list(sub, "m_AppendAbility", i, value)?;
                    }
                    (Cat::FullcourseAbility, _) => t.set_name(sub, "m_AbilityPlus", value)?,
                    (Cat::LuckyMark, _) => t.set_name(sub, "RewardTreasureName", value)?,
                    (Cat::SynthesisItem, _) => t.set_name(sub, "m_RewardItem", value)?,
                    (Cat::WeaponEnhance, _) => {
                        t.set_name(sub, "m_AppendAbility", value)?;
                        if free_upgrades {
                            for i in 0..6 {
                                t.set_i32(sub, &format!("m_MatNum{i}"), 0)?;
                            }
                        }
                    }
                    (Cat::Event, "Reward") => {
                        second.as_mut().unwrap().1.set_name("MobilePortalDataAsset", "LSIGamePlayRewardItemName", value)?;
                    }
                    (Cat::Event, _) => t.set_name(sub, "randomizedItem", value)?,
                    (Cat::LevelUp | Cat::VBonus, n) => {
                        let (kind, prop, alt) = match n {
                            "TypeA" => ("ETresAbilityKind", "m_AbilityKind1", "abilitySlot1"),
                            "TypeB" => ("ETresAbilityKind", "m_AbilityKind2", "abilitySlot2"),
                            "TypeC" => ("ETresAbilityKind", "m_AbilityKind3", "abilitySlot3"),
                            "Sora_Bonus1" => ("ETresVictoryBonusKind", "m_BonusSora1", "m_BonusSora1"),
                            "Sora_Bonus2" => ("ETresVictoryBonusKind", "m_BonusSora2", "m_BonusSora2"),
                            "Sora_Ability1" => ("ETresAbilityKind", "m_AbilitySora1", "m_AbilitySora1"),
                            _ => ("ETresAbilityKind", "m_AbilitySora2", "m_AbilitySora2"),
                        };
                        if value.split("::").next() == Some(kind) {
                            t.set_name(sub, prop, value)?;
                        } else {
                            t.set_name(sub, prop, &format!("{kind}::NONE\0"))?;
                            second.as_mut().unwrap().1.set_name(sub, alt, value)?;
                        }
                    }
                    _ => t.set_name(sub, "m_TreasureName", value)?,
                }
            }
        }
        // these stats are in the same tables as the items
        let stat = match cat {
            Cat::LevelUp => Some(Cat::LevelUpStat),
            Cat::WeaponEnhance => Some(Cat::WeaponEnhanceStat),
            Cat::EquipItem => Some(Cat::EquipItemStat),
            _ => None,
        };
        if let Some(rows) = stat.and_then(|s| o.get(&s)) {
            set_stats(&mut t, rows)?;
        }
        add(files, &path, t)?;
        if let Some((path, t)) = second {
            add(files, path, t)?;
        }
    }
    Ok(())
}

fn set_stats(t: &mut Table, rows: &crate::randomizer::Table) -> Result<()> {
    for (sub, row) in rows {
        let sub = if t.has_row(sub) { sub } else { "Default" };
        for (name, value) in row {
            t.set_i32(sub, &format!("m_{name}"), value.parse().with_context(|| format!("{value} isn't a number"))?)?;
        }
    }
    Ok(())
}

fn stats(files: &mut Files, o: &Options) -> Result<()> {
    for (cat, path) in [
        (Cat::BaseCharStat, "Content/DataTable/Player/Base/p_ex001_BaseParamData"),
        (Cat::FoodItemEffectStat, "Content/Load/Tres/TresFoodItemEffectData"),
    ] {
        if let Some(rows) = o.get(&cat) {
            let mut t = Table::load(path)?;
            set_stats(&mut t, rows)?;
            add(files, path, t)?;
        }
    }
    let multiplier: f32 = o[&Cat::EXP]["EXP"]["Multiplier"].parse().context("the EXP multiplier isn't a number")?;
    for path in assets::tables_in("Content/DataTable/Enemy/Base") {
        // this is the Raging Vulture's quality of life change, not the normal table
        if path.contains("ex021") {
            continue;
        }
        let mut t = Table::load(&path)?;
        for row in t.rows() {
            t.multiply(&row, "m_ExpRate", multiplier)?;
        }
        add(files, &path, t)?;
    }
    Ok(())
}

fn quality_of_life(files: &mut Files, qol: &BTreeMap<&str, bool>, legacy: bool) -> Result<()> {
    let path = "Content/Load/Tres/QualityOfLifeTable";
    // the original table has no tutorial rows, and legacy mode has to match it exactly
    let mut t = if legacy { Table::load(path)? } else { Table::load("Content/Load/Tres/QualityOfLifeTableTutorials")? };
    for (id, on) in qol {
        if *id != "TUTORIAL" {
            t.set_bool(id, "Active", *on)?;
            continue;
        }
        // every tutorial has its own game flag, so this one toggle covers all of their rows
        for row in t.rows().iter().filter(|r| r.starts_with("TUTORIAL_")) {
            t.set_bool(row, "Active", *on)?;
        }
    }
    add(files, path, t)?;
    for (id, path, ext) in [
        ("BOSS_001", "Blueprints/Gimmick/ts/g_ts_UFO/g_ts_UFO", "uasset"),
        ("BOSS_002", "DataTable/Enemy/Base/e_ex021_BaseDataTable", "uasset"),
        ("BOSS_003", "Cutscene/Localization/ja/bx/cutscene_bx02_bx562", "umap"),
        ("BOSS_004", "Maps/ew/umap/ew_28/ew_28_ENV", "umap"),
        ("EVENT_001", "Levels/fz/fz_03/umap/fz_03_gimmick_Avalanche", "umap"),
        ("EVENT_002", "DataTable/Gimmick/Prize/g_ca_KaniDiveGim_PrizeData", "uasset"),
        ("EVENT_003", "Maps/ew/umap/ew_01/QoL_BigSix", "umap"),
        ("EVENT_004", "Maps/ew/umap/ew_02/QoL_SoraCollection", "umap"),
        ("EVENT_005", "Cutscene/Localization/ja/kg/cutscene_kg01_kg852b", "umap"),
        ("EVENT_006", "Cutscene/Localization/ja/kg_DLC/cutscene_kg_06_kg974", "umap"),
        ("ITEM_003", "Maps/ew/umap/ew_01/QoL_Maps", "umap"),
    ] {
        if qol[id] {
            for ext in [ext, "uexp"] {
                files.insert(format!("{ROOT}/Content/{path}.{ext}"), assets::read(&format!("Content/{path}.{ext}"))?.to_vec());
            }
        }
    }
    Ok(())
}

/// Adds the main mod's (release1.3.5) Station of Awakening, with its blueprint edited to apply these choices and go straight
/// to the Garden of Assemblage. The offsets are where each choice sits in it, so they only work with this exact file.
fn starting_choices(files: &mut Files, start: &IndexMap<String, String>) -> Result<()> {
    let path = "Content/Maps/StationOfAwakening/umap/StationOfAwakening";
    let mut picked = [0; 3];
    for (i, (name, options, _)) in STARTING_CHOICES.iter().enumerate() {
        let value = start.get(*name).map_or(options[0], String::as_str);
        picked[i] = options.iter().position(|o| *o == value).with_context(|| format!("unknown {name} {value}"))?;
    }
    let [growth, route, codes] = picked;
    // the script's opcodes for true and false
    let flag = |on: bool| if on { 0x27 } else { 0x28 };

    let mut script = assets::read(&format!("{path}.uexp"))?.to_vec();
    script[0x55C] = growth as u8;
    script[0x576] = route as u8;
    script[0x58B] = flag(codes == 1);
    script[0x5A0] = flag(codes == 2);
    files.insert(format!("{ROOT}/{path}.uexp"), script);
    files.insert(format!("{ROOT}/{path}.umap"), assets::read(&format!("{path}.umap"))?.to_vec());
    Ok(())
}

fn hint_files(files: &mut Files, seed: &str, r: &Randomized, preset: &Preset, legacy: bool) -> Result<()> {
    let reports = hints::generate(seed, &r.options, &preset.pool.selections, &preset.hint, legacy);
    let mut locres = assets::read("Content/Locres/kh3_mobile.locres")?.to_vec();
    hints::write_locres(&mut locres, &reports, legacy);
    files.insert(format!("{ROOT}/Content/Localization/Game/en/kh3_mobile.locres"), locres);

    let path = "Content/Load/Tres/SecretReportInfoTable";
    let mut t = Table::load(path)?;
    let texts: Vec<_> = reports
        .iter()
        .enumerate()
        .map(|(i, hints)| {
            let hints: Vec<_> = hints.iter().filter(|h| !h.is_empty()).map(String::as_str).collect();
            // the first report is number 2 in the game's files
            (format!("SecretReport{:02}", i + 2), hints.join("  -  "))
        })
        .collect();
    t.set_texts("ReportText", &texts)?;
    add(files, path, t)
}

/// Maps that break when their enemies are changed.
const EXCLUDED_MAPS: [&str; 14] = [
    "he_01_enemy_01", "he_01_enemy_02", "ra_01_enemy", "ts_02_enemy_01", "ts_02_enemy_04", "ts_02_enemy_04_Amber",
    "mi_02_enemy_05", "mi_04_enemy_01", "fz_01_enemy_15", "fz_01_enemy_16", "fz_01_enemy_65",
    "ca_02_island01_mission_bigfishbattle", "bx_02_enemy_04", "kg_01_enemy_01",
];

fn enemies(files: &mut Files, seed: &str, enemies: &IndexMap<String, Enemy>, chaos: bool) -> Result<()> {
    let mut rng = Random::from_name(seed);
    let mut maps: BTreeMap<&str, (Vec<u8>, Vec<u8>)> = BTreeMap::new();
    for enemy in enemies.values() {
        for address in &enemy.addresses {
            let path = if chaos { &enemies[rng.index(enemies.len())].enemy_path } else { &enemy.enemy_path };
            if EXCLUDED_MAPS.contains(&enemy.file_path.rsplit('/').next().unwrap()) {
                continue;
            }
            if !maps.contains_key(enemy.file_path.as_str()) {
                let read = |ext| assets::read(&format!("{}.{ext}", enemy.file_path)).map(<[u8]>::to_vec);
                maps.insert(&enemy.file_path, (read("umap")?, read("uexp")?));
            }
            let (map, exp) = maps.get_mut(enemy.file_path.as_str()).unwrap();
            let at = usize::from_str_radix(address.trim_start_matches("0x"), 16)?;
            set_enemy(map, exp, at, path).with_context(|| format!("couldn't change an enemy in {}", enemy.file_path))?;
        }
    }
    for (path, (map, exp)) in maps {
        files.insert(format!("{ROOT}/{path}.umap"), map);
        files.insert(format!("{ROOT}/{path}.uexp"), exp);
    }
    Ok(())
}

/// Replaces a blueprint path in a map, and moves everything that comes after it.
fn set_enemy(map: &mut [u8], exp: &mut Vec<u8>, at: usize, path: &str) -> Result<()> {
    let old = tables::i32_at(exp, at - 4)? as usize;
    let by = path.len() as i32 - old as i32;
    tables::put(exp, at - 4, &(path.len() as i32).to_le_bytes());
    exp.splice(at..at + old, path.bytes());

    let header = Header::new(map)?;
    let pos = (map.len() + at) as i64;
    let start = tables::i32_at(map, header.export_offset)? as usize;
    let mut found = false;
    for i in 0..tables::i32_at(map, header.export_count)? as usize {
        let export = start + i * tables::EXPORT_SIZE;
        let read = |at: usize| i64::from_le_bytes(map[at..at + 8].try_into().unwrap());
        let (size, offset) = (read(export + tables::SERIAL_SIZE), read(export + tables::SERIAL_OFFSET));
        if found {
            tables::add_i64(map, export + tables::SERIAL_OFFSET, by as i64);
        } else if (offset..=offset + size).contains(&pos) {
            tables::add_i64(map, export + tables::SERIAL_SIZE, by as i64);
            found = true;
        }
    }
    tables::add_i32(map, header.total_size, by)
}

/// Pandora's Power gets its own color for every seed.
fn keyblade_color(files: &mut Files, seed: &str) -> Result<()> {
    let path = "Content/Character/wep/w_so120/mdl/mat0/w_so120_mat2_Inst";
    let mut exp = assets::read(&format!("{path}.uexp"))?.to_vec();
    let mut rng = Random::from_name(seed);
    const SHADES: [f32; 21] = [
        0.00, 0.05, 0.10, 0.15, 0.20, 0.25, 0.30, 0.35, 0.40, 0.45, 0.50, 0.55, 0.60, 0.65, 0.70, 0.75, 0.80, 0.85, 0.90, 0.95, 1.00,
    ];
    for at in [0xCCC, 0xCD0, 0xCD4] {
        let shade = SHADES[rng.next() as usize % SHADES.len()];
        tables::put(&mut exp, at, &shade.to_le_bytes());
    }
    files.insert(format!("{ROOT}/{path}.uasset"), assets::read(&format!("{path}.uasset"))?.to_vec());
    files.insert(format!("{ROOT}/{path}.uexp"), exp);
    Ok(())
}

/// One side of a swap: table number, row, slot, value.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LogSlot {
    item1: i32,
    item2: String,
    item3: String,
    item4: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LogSwap {
    item1: LogSlot,
    item2: LogSlot,
}

/// Same format as the website's SpoilerLog.json. The last few fields are new, and older versions ignore them.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SpoilerLog {
    pub seed_name: String,
    available_pools: Pools,
    exceptions: IndexMap<String, bool>,
    limiters: IndexMap<String, i32>,
    #[serde(default)]
    modifications: Vec<LogSwap>,
    /// Missing in logs from 1.3.5 and the website.
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub legacy: Option<bool>,
    #[serde(default, rename = "EXPMultiplier")]
    exp_multiplier: Option<f32>,
    #[serde(default)]
    pub enemies: IndexMap<String, String>,
    #[serde(default)]
    pub bosses: IndexMap<String, String>,
    #[serde(default)]
    pub party_members: IndexMap<String, String>,
}

impl SpoilerLog {
    pub fn new(seed: &str, r: &Randomized, preset: &Preset, edits: &[(Slot, Slot)], legacy: bool) -> Self {
        let slot = |s: &Slot| LogSlot { item1: s.cat as i32, item2: s.sub.clone(), item3: s.name.clone(), item4: s.value.clone() };
        Self {
            seed_name: seed.into(),
            available_pools: preset.pool.selections.clone(),
            exceptions: preset.pool.exceptions.clone(),
            limiters: preset.pool.limiters.clone(),
            modifications: edits.iter().map(|(a, b)| LogSwap { item1: slot(a), item2: slot(b) }).collect(),
            version: Some(env!("CARGO_PKG_VERSION").into()),
            legacy: Some(legacy),
            exp_multiplier: Some(preset.pool.exp_multiplier),
            enemies: r.enemies.iter().map(|(k, e)| (k.clone(), e.enemy_path.clone())).collect(),
            bosses: r.bosses.clone(),
            party_members: r.party.clone(),
        }
    }

    /// Whether the seed was made with the old rules, see [`crate::randomizer::randomize`].
    pub fn is_legacy(&self) -> bool {
        self.legacy.unwrap_or(self.version.is_none())
    }

    pub fn pool(&self) -> Pool {
        Pool {
            selections: self.available_pools.clone(),
            exceptions: self.exceptions.clone(),
            limiters: self.limiters.clone(),
            exp_multiplier: self.exp_multiplier.unwrap_or(1.0),
        }
    }

    /// Edits made by hand. Fails if one points at a slot this version doesn't know.
    pub fn edits(&self, o: &Options) -> Result<Vec<(Slot, Slot)>> {
        let slot = |s: &LogSlot| -> Result<Slot> {
            let (&cat, ..) = each(o)
                .find(|(c, sub, name, _)| **c as i32 == s.item1 && *sub == s.item2 && *name == s.item3)
                .with_context(|| format!("the spoiler log has an unknown slot {} {}", s.item2, s.item3))?;
            Ok(Slot { cat, sub: s.item2.clone(), name: s.item3.clone(), value: s.item4.clone() })
        };
        self.modifications.iter().map(|m| Ok((slot(&m.item1)?, slot(&m.item2)?))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::randomizer::{randomize, swap_slots};

    #[test]
    fn changes_by_hand_reach_the_files_and_the_spoiler_log() {
        let preset = Preset::default();
        let original = randomize("hand", &preset.pool, false).unwrap();
        let slot = |cat, sub: &str| Slot { cat, sub: sub.into(), name: "Treasure".into(), value: original.options[&cat][sub]["Treasure"].clone() };
        let edit = (slot(Cat::TreasureHE, "HE_LBOX_001"), slot(Cat::TreasureTT, "TT_LBOX_001"));
        let mut changed = original.clone();
        swap_slots(&mut changed.options, &edit.0, &edit.1, false);
        assert_eq!(changed.options[&Cat::TreasureHE]["HE_LBOX_001"]["Treasure"], edit.1.value);
        assert_eq!(changed.options[&Cat::TreasureTT]["TT_LBOX_001"]["Treasure"], edit.0.value);

        let [a, b] = [&original, &changed].map(|r| build("hand", r, &preset, false).unwrap());
        for world in ["HE", "TT"] {
            // a new item is a name in the .uasset
            let file = format!("{ROOT}/Content/Load/Tres/TresTreasureData{world}.uasset");
            assert_ne!(a[&file], b[&file]);
        }

        let log = SpoilerLog::new("hand", &changed, &preset, &[edit], false);
        let log: SpoilerLog = serde_json::from_str(&serde_json::to_string(&log).unwrap()).unwrap();
        assert!(!log.is_legacy());
        let mut again = randomize(&log.seed_name, &log.pool(), false).unwrap();
        for (a, b) in log.edits(&again.options).unwrap() {
            swap_slots(&mut again.options, &a, &b, false);
        }
        assert_eq!(again.options, changed.options);
    }

    #[test]
    fn reads_a_log_from_the_website() {
        let text = r#"{"SeedName":"old","AvailablePools":{"Olympus":2,"Sora":1},"Exceptions":{},"Limiters":{},"AvailableOptions":null,
            "Modifications":[{"Item1":{"Item1":12,"Item2":"HE_LBOX_001","Item3":"Treasure","Item4":"a"},"Item2":{"Item1":12,"Item2":"HE_LBOX_002","Item3":"Treasure","Item4":"b"}}]}"#;
        let log: SpoilerLog = serde_json::from_str(text).unwrap();
        assert!(log.is_legacy());
        assert_eq!(log.edits(&crate::randomizer::DEFAULTS).unwrap()[0].1.sub, "HE_LBOX_002");
    }
}
