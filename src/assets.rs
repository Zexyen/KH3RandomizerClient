//! The game files and lookup data, embedded so the client is one file that runs from any folder.

use anyhow::{Context, Result};
use include_dir::{Dir, include_dir};

static ASSETS: Dir = include_dir!("$CARGO_MANIFEST_DIR/assets");

pub fn read(path: &str) -> Result<&'static [u8]> {
    Ok(ASSETS.get_file(path).with_context(|| format!("missing game file {path}"))?.contents())
}

pub fn json<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let path = format!("data/{name}.json");
    serde_json::from_slice(read(&path).unwrap()).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Paths without extension of every table in a folder.
pub fn tables_in(dir: &str) -> Vec<String> {
    let files = ASSETS.get_dir(dir).into_iter().flat_map(|d| d.files());
    let mut out: Vec<_> = files.filter_map(|f| f.path().to_str()?.replace('\\', "/").strip_suffix(".uasset").map(String::from)).collect();
    out.sort();
    out
}
