use kh3_randomizer::{config::Preset, randomizer::randomize, seed::build};

fn station(p: &Preset, legacy: bool) -> Option<Vec<u8>> {
    let r = randomize("start", &p.pool, legacy).unwrap();
    let files = build("start", &r, p, legacy).unwrap();
    files.into_iter().find(|(path, _)| path.ends_with("/StationOfAwakening.uexp")).map(|f| f.1)
}

#[test]
fn starting_choices_end_up_in_the_station() {
    let mut p = Preset::default();
    // warrior, wisdom, no codes
    let original = station(&p, false).unwrap();
    assert_eq!([0x55C, 0x576, 0x58B, 0x5A0].map(|i| original[i]), [0, 0, 0x28, 0x28]);

    for (name, value) in [("Path", "Guardian"), ("Level up route", "Vitality"), ("Codes", "PRO")] {
        p.start[name] = value.into();
    }
    let changed = station(&p, false).unwrap();
    let diff: Vec<_> = (0..changed.len()).filter(|&i| changed[i] != original[i]).map(|i| (i, changed[i])).collect();
    assert_eq!(diff, [(0x55C, 2), (0x576, 1), (0x5A0, 0x27)]);

    assert_eq!(station(&p, true), None);
}

#[test]
fn older_presets_get_the_default_choices() {
    let mut json = serde_json::to_value(Preset::default()).unwrap();
    json.as_object_mut().unwrap().remove("Start");
    let mut p = Preset::default();
    p.start["Codes"] = "EZ".into();
    p.import(&json.to_string()).unwrap();
    assert_eq!(p, Preset::default());
}
