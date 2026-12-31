//! Compares legacy mode with what the original C# version (1.3.5) made for the same settings.
//!
//! The original damaged 19 bytes of TresEquipItemData.uexp (cut off names, two resistances swapped),
//! those were put back to the game's own values before hashing.

use kh3_randomizer::{config::Preset, randomizer::randomize, seed::build};
use serde::Deserialize;
use sha1::{Digest, Sha1};

#[derive(Deserialize)]
struct Case {
    #[serde(rename = "Seed")]
    seed: String,
    #[serde(flatten)]
    preset: Preset,
    /// SHA-1 of every path and file the original made, in order.
    sha1: String,
}

#[test]
fn matches_the_original() {
    // set KH3_GOLDEN to check a bigger set
    let path = std::env::var("KH3_GOLDEN").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden.json").into());
    let cases: Vec<Case> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(!cases.is_empty());
    for c in cases {
        let r = randomize(&c.seed, &c.preset.pool, true).unwrap();
        let mut hash = Sha1::new();
        for (path, data) in build(&c.seed, &r, &c.preset, true).unwrap() {
            hash.update(path);
            hash.update(data);
        }
        let hash: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hash, c.sha1, "{}", c.seed);
    }
}
