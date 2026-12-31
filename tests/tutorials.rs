use kh3_randomizer::{config::Preset, randomizer::randomize, seed::build};

#[test]
fn skip_tutorials_turns_on_every_row() {
    let table = |on: bool| {
        let mut p = Preset::default();
        p.qol.selections["Events"]["Skip Tutorials"] = on;
        let r = randomize("tutorials", &p.pool, false).unwrap();
        let files = build("tutorials", &r, &p, false).unwrap();
        files.into_iter().find(|(path, _)| path.ends_with("/QualityOfLifeTable.uexp")).unwrap().1
    };
    let (off, on) = (table(false), table(true));
    // each row only differs by its Active byte
    let changed: Vec<_> = off.iter().zip(&on).filter(|(a, b)| a != b).collect();
    assert_eq!(off.len(), on.len());
    assert_eq!(changed, vec![(&0, &1); 24]);
}
