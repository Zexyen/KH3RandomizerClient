//! Writes the hints found in the Secret Reports.

use crate::{
    config::*,
    names,
    randomizer::{Cat, Options, each},
    rng::Random,
};
use indexmap::IndexMap;

pub const REPORTS: usize = 13;

type Found = IndexMap<String, Vec<String>>;

/// Hints for each report. An empty string is a hint that's left blank.
pub fn generate(seed: &str, o: &Options, pools: &Pools, hint: &Hint, legacy: bool) -> Vec<Vec<String>> {
    if hint.kind == "None" {
        return vec![vec![String::new()]; REPORTS];
    }
    let by_category = hint.kind.contains("Category");
    let mut found = Found::new();
    let mut levels_seen: Vec<String> = Vec::new();
    for (&cat, sub, name, value) in each(o) {
        let item = names::value(value);
        if cat.is_stat() || sub.contains("GIVESORA") || !hint.checks.iter().any(|c| c == item) {
            continue;
        }
        if cat == Cat::LevelUp {
            // the same item is on all three routes, one hint covers them
            let route = format!("{sub} ({})", route(name));
            let seen = levels_seen.iter().any(|l| l.contains(&route));
            let all = level_routes(o, value);
            if !levels_seen.contains(&all) {
                levels_seen.push(all);
            } else if seen {
                continue;
            }
        }
        let place = place(o, cat, sub, value, &hint.kind, legacy);
        let item = item.rsplit_once("Magic: ").map(|m| format!("{} Element", m.1)).unwrap_or_else(|| {
            ["Ability: ", "Bonus: "].iter().find_map(|p| item.split_once(p)).map_or(item, |s| s.1).to_string()
        });
        let text = match hint.kind.as_str() {
            "Verbose" => format!("{item} is {place}"),
            k if k.contains("Category") => place,
            _ => format!("There is 1 important check {place}"),
        };
        found.entry(text).or_default().push(item);
    }

    let mut rng = Random::from_name(seed);
    if by_category {
        while found.len() < REPORTS {
            let Some(empty) = empty_category(pools, &found, &mut rng) else { break };
            found.insert(empty, vec![]);
        }
    }

    let total = if by_category { found.len() } else { found.values().map(Vec::len).sum() };
    let mut per_report = total.max(1).div_ceil(REPORTS);
    let mut pass = 1;
    let mut reports = Vec::new();
    // A report never hints at itself. If that can't work out for this set of hints, the last try ignores it.
    for attempt in 1..=1000 {
        if let Some(r) = place_hints(&found, by_category, &mut pass, &mut rng, attempt == 1000) {
            reports = r;
            break;
        }
    }

    if by_category {
        // a report that only talks about Sora's setup or the shop isn't worth much, so it gets one more
        for r in &mut reports {
            if r.len() == 1 && (r[0].contains("Sora's Initial Setup") || r[0].contains("Moogle Synthesis")) {
                if let Some(empty) = empty_category(pools, &found, &mut rng) {
                    r.push(category_text(&empty, 0));
                    found.insert(empty, vec![]);
                    per_report = per_report.max(r.len());
                }
            }
        }
    }
    for r in &mut reports {
        rng.shuffle(r);
        if legacy {
            // the old client only filled up half of what was missing, which shifted hints into the wrong report
            let mut i = 0;
            while i + r.len() < per_report {
                r.push(String::new());
                i += 1;
            }
        } else {
            r.resize(per_report.max(r.len()), String::new());
        }
    }
    reports
}

fn place_hints(found: &Found, by_category: bool, pass: &mut usize, rng: &mut Random, any: bool) -> Option<Vec<Vec<String>>> {
    let mut reports = vec![Vec::new(); REPORTS];
    let mut placed = true;
    for (text, items) in found {
        let itself = |r: usize| !any && items.contains(&format!("Secret Report {}", r + 1));
        'item: for _ in 0..if by_category { 1 } else { items.len() } {
            let mut open: Vec<usize> = (0..REPORTS).filter(|&r| reports[r].len() < *pass).collect();
            if open.is_empty() {
                *pass += 1;
                open = (0..REPORTS).filter(|&r| reports[r].len() < *pass).collect();
            }
            loop {
                let i = rng.index(open.len());
                if !itself(open[i]) {
                    reports[open[i]].push(if by_category { category_text(text, items.len()) } else { text.clone() });
                    break;
                }
                open.remove(i);
                if open.is_empty() {
                    // the rest still gets placed before trying again, so the random numbers stay the same as in the old client
                    placed = false;
                    break 'item;
                }
            }
        }
    }
    placed.then_some(reports)
}

fn category_text(place: &str, count: usize) -> String {
    if count == 1 { format!("There is 1 important check {place}") } else { format!("There are {count} important checks {place}") }
}

/// A place without any checks, preferring one that's randomized.
fn empty_category(pools: &Pools, found: &Found, rng: &mut Random) -> Option<String> {
    const SKIP: [&str; 6] =
        ["Equipment Abilities", "Fullcourse Abilities", "Flantastic Flans", "Minigames", "Battlegates", "Always On"];
    let places = |only_random: bool| -> Vec<String> {
        pools
            .iter()
            .filter(|(name, mode)| !SKIP.contains(&name.as_str()) && (!only_random || **mode == Mode::Randomize))
            .map(|(name, _)| match name.as_str() {
                "Sora" => "on Sora's Level Ups.".into(),
                "Data Battle Rewards" => "in Radiant Garden.".into(),
                "Moogle Workshop" => "in the Moogle Synthesis Shop.".into(),
                "Lucky Emblems" => "on Lucky Emblem Milestones.".into(),
                "Dark World" => "in The Dark World.".into(),
                "Keyblade Graveyard" => "in The Keyblade Graveyard.".into(),
                _ => format!("in {name}."),
            })
            .filter(|p| !found.contains_key(p))
            .collect()
    };
    let mut list = places(true);
    if list.is_empty() {
        list = places(false);
    }
    if list.is_empty() { None } else { Some(list.swap_remove(rng.index(list.len()))) }
}

fn route(name: &str) -> &str {
    match name {
        "TypeA" => "Wisdom",
        "TypeB" => "Vitality",
        "TypeC" => "Balance",
        _ => "",
    }
}

fn level_routes(o: &Options, value: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for (level, row) in &o[&Cat::LevelUp] {
        out.extend(["TypeA", "TypeB", "TypeC"].iter().filter(|t| row[**t] == value).map(|t| format!("{level} ({})", route(t))));
        if out.len() == 3 {
            return format!("[{}]", out.join(" - "));
        }
    }
    "UNKNOWN".into()
}

fn treasure_world(cat: Cat) -> Option<&'static str> {
    Some(match cat {
        Cat::TreasureBT => "Scala ad Caelum",
        Cat::TreasureBX => "San Fransokyo",
        Cat::TreasureCA => "The Caribbean",
        Cat::TreasureEW => "The Final World",
        Cat::TreasureFZ => "Arendelle",
        Cat::TreasureHE => "Olympus",
        Cat::TreasureKG => "The Keyblade Graveyard",
        Cat::TreasureMI => "Monstropolis",
        Cat::TreasureRA => "Kingdom of Corona",
        Cat::TreasureTS => "Toy Box",
        Cat::TreasureTT => "Twilight Town",
        _ => return None,
    })
}

/// World, description, and the description the way the hint shows it.
struct Source {
    world: &'static str,
    description: String,
    detail: String,
}

/// Finds where you get a piece of equipment, so a hint about its ability can point there.
fn source(o: &Options, value: &str, legacy: bool) -> Option<Source> {
    let (&cat, sub, _, _) = each(o).find(|(_, _, _, v)| *v == value)?;
    let (world, description) = match cat {
        Cat::VBonus | Cat::Event => {
            let (w, d) = names::location(sub);
            (w, d.to_string())
        }
        Cat::LevelUp => ("Sora's Level Up", String::new()),
        Cat::SynthesisItem => ("the Moogle Synthesis Shop", String::new()),
        Cat::LuckyMark => ("Lucky Emblem Milestones", String::new()),
        _ => match treasure_world(cat) {
            Some(w) => (w, names::key(sub)),
            None => ("", String::new()),
        },
    };
    // the old client looked chests up by world name, and didn't know the names of these two
    let known = !legacy || !matches!(cat, Cat::TreasureKG | Cat::TreasureBT);
    let chest = if known { names::chest(cat, &description) } else { "" };
    let detail = if chest.is_empty() && !legacy { description.clone() } else { chest.to_string() };
    Some(Source { world, description, detail })
}

fn on_or_in(world: &str) -> String {
    let on = world == "Sora's Initial Setup" || world == "Lucky Emblem Milestones";
    format!("{} {world}.", if on { "on" } else { "in" })
}

fn place(o: &Options, cat: Cat, sub: &str, value: &str, kind: &str, legacy: bool) -> String {
    let verbose = kind == "Verbose";
    match cat {
        Cat::ChrInit => "on Sora's Initial Setup.".into(),
        Cat::FullcourseAbility if verbose => {
            let stars = match sub.trim_start_matches("item").parse().unwrap_or(99) {
                0 => "(Base Pool)",
                1 => "(1 Star Pool)",
                2..=5 => "(2 Star Pool)",
                6..=10 => "(3 Star Pool)",
                11..=12 => "(4 Star Pool)",
                13..=14 => "(5 Star Pool)",
                _ => "UNKNOWN",
            };
            format!("on a Fullcourse Meal {stars}.")
        }
        Cat::FullcourseAbility => "on a Fullcourse Meal.".into(),
        Cat::LevelUp if verbose => format!("on Sora's Level Up {}.", level_routes(o, value)),
        Cat::LevelUp => "on Sora's Level Ups.".into(),
        Cat::LuckyMark if verbose => format!("on Lucky Emblem Milestone {sub}."),
        Cat::LuckyMark => "on Lucky Emblem Milestones.".into(),
        Cat::SynthesisItem => "in the Moogle Synthesis Shop.".into(),
        Cat::VBonus | Cat::Event => {
            let (world, description) = names::location(sub);
            let at = if cat == Cat::Event && sub.contains("KEYITEM_003") { "on" } else { "in" };
            if verbose { format!("{at} {world} {description}.") } else { format!("{at} {world}.") }
        }
        Cat::EquipItem => {
            let equipment = names::equipment(sub);
            let id = match sub.get(..3) {
                Some("I04") => format!("PRT_ITEM{}\0", &sub[sub.len() - 2..]),
                Some("I05") => format!("ACC_ITEM{}\0", &sub[sub.len() - 2..]),
                _ => names::keyblade_item(equipment),
            };
            match source(o, &id, legacy) {
                Some(s) if verbose && s.description.contains(" Chest ") => {
                    format!("in {} found on {equipment} in {}.", s.world, s.detail)
                }
                Some(s) if verbose && legacy => format!("in ({}, {}) found on {equipment}.", s.world, s.description),
                Some(s) if verbose && s.description.is_empty() => format!("in {} found on {equipment}.", s.world),
                Some(s) if verbose => format!("in {} {} found on {equipment}.", s.world, s.description),
                None if verbose && legacy => format!("in  found on {equipment}."),
                Some(s) if kind.contains("Category") => on_or_in(s.world),
                Some(s) => format!("in {} on an Equipment.", s.world),
                None => format!("on {equipment}."),
            }
        }
        Cat::WeaponEnhance => {
            let row: i32 = sub.trim_start_matches("IW_").parse().unwrap_or(0);
            let keyblade = names::keyblade(row / 10, legacy);
            let id = names::keyblade_item(keyblade);
            let s = source(o, &id, legacy).unwrap_or(Source {
                world: "Sora's Initial Setup",
                description: String::new(),
                detail: String::new(),
            });
            if verbose {
                let detail = if s.description.is_empty() { String::new() } else { format!(" in {}", s.detail) };
                format!("in {}{detail} on {keyblade} on Level {}.", s.world, row % 10 + 1)
            } else if kind.contains("Category") {
                on_or_in(s.world)
            } else {
                format!("in {} on {keyblade}.", s.world)
            }
        }
        _ => match treasure_world(cat) {
            Some(world) if verbose => format!("in {world} in {}.", names::chest(cat, &names::key(sub))),
            Some(world) => format!("in {world}."),
            None => String::new(),
        },
    }
}

/// Where the report texts are in kh3_mobile.locres: length in characters, and offset.
const REPORT_TEXTS: [(usize, usize); REPORTS] = [
    (680, 0x1125c), (993, 0x117b0), (1168, 0x11f76), (1078, 0x1289a), (1453, 0x1310a), (971, 0x13c68), (1307, 0x14402),
    (1218, 0x14e3c), (1537, 0x157c4), (1108, 0x163ca), (1140, 0x16c76), (1089, 0x17562), (1290, 0x17de8),
];

/// Overwrites the report texts in the game's text file. Longer hints are cut off, otherwise they'd run into the next text and break the file.
pub fn write_locres(file: &mut [u8], reports: &[Vec<String>], legacy: bool) {
    let mut flat = reports.concat().into_iter();
    let per_report = reports.iter().map(Vec::len).max().unwrap_or(0);
    for (i, (len, offset)) in REPORT_TEXTS.into_iter().enumerate() {
        let hints: Vec<_> = if legacy { flat.by_ref().take(per_report).collect() } else { reports[i].clone() };
        if hints.is_empty() {
            break;
        }
        let text = hints.join("<br><br>");
        let units = text.encode_utf16().take(len - 1).chain(std::iter::repeat(0)).take(len);
        for (at, unit) in file[offset..].chunks_exact_mut(2).zip(units) {
            at.copy_from_slice(&unit.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_get_the_same_number_of_hints_and_never_hint_at_themselves() {
        let mut preset = Preset::default();
        for kind in &HINT_TYPES[1..] {
            preset.hint.kind = kind.to_string();
            for seed in 0..20 {
                let seed = format!("hint{seed}");
                let o = crate::randomizer::randomize(&seed, &preset.pool, false).unwrap().options;
                let reports = generate(&seed, &o, &preset.pool.selections, &preset.hint, false);
                assert_eq!(reports.len(), REPORTS);
                for (i, hints) in reports.iter().enumerate() {
                    assert_eq!(hints.len(), reports[0].len());
                    let itself = format!("Secret Report {} is", i + 1);
                    assert!(!hints.iter().any(|h| h.contains(&itself)), "{hints:?}");
                }
            }
        }
    }

    #[test]
    fn long_hints_stay_inside_their_own_text() {
        let original = crate::assets::read("Content/Locres/kh3_mobile.locres").unwrap();
        let mut file = original.to_vec();
        write_locres(&mut file, &vec![vec!["x".repeat(5000)]; REPORTS], false);
        let (len, offset) = REPORT_TEXTS[0];
        let end = offset + len * 2;
        assert_eq!(file[end - 2..end], [0, 0]);
        // the length of the next text
        assert_eq!(file[end..end + 4], original[end..end + 4]);
    }
}
