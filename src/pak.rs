//! Writes an uncompressed UE4 pak, version 3. It's the version the Garden of Assemblage mod uses.

use crate::seed::Files;
use sha1::{Digest, Sha1};

const MAGIC: u32 = 0x5A6F_12E1;
const VERSION: i32 = 3;

fn text(out: &mut Vec<u8>, s: &str) {
    if s.is_ascii() {
        out.extend((s.len() as i32 + 1).to_le_bytes());
        out.extend(s.as_bytes());
        out.push(0);
    } else {
        let units: Vec<u16> = s.encode_utf16().chain([0]).collect();
        out.extend((-(units.len() as i32)).to_le_bytes());
        out.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    }
}

fn entry(out: &mut Vec<u8>, offset: u64, data: &[u8]) {
    let size = data.len() as u64;
    out.extend(offset.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(0i32.to_le_bytes()); // not compressed
    out.extend(Sha1::digest(data).as_slice());
    out.push(0); // not encrypted
    out.extend(0u32.to_le_bytes());
}

pub fn write(files: &Files) -> Vec<u8> {
    let mut out = Vec::with_capacity(files.values().map(|f| f.len() + 256).sum());
    let mut index = Vec::new();
    text(&mut index, "../../../");
    index.extend((files.len() as i32).to_le_bytes());
    for (path, data) in files {
        text(&mut index, path);
        entry(&mut index, out.len() as u64, data);
        entry(&mut out, 0, data);
        out.extend(data);
    }
    let offset = out.len() as u64;
    out.extend(&index);
    out.extend(MAGIC.to_le_bytes());
    out.extend(VERSION.to_le_bytes());
    out.extend(offset.to_le_bytes());
    out.extend((index.len() as u64).to_le_bytes());
    out.extend(Sha1::digest(&index).as_slice());
    out
}

/// Checks the footer and the index hash, which catches a download that was cut off.
pub fn is_valid(pak: &[u8]) -> bool {
    let check = || {
        let foot = pak.get(pak.len().checked_sub(44)?..)?;
        let long = |at: usize| u64::from_le_bytes(foot[at..at + 8].try_into().unwrap()) as usize;
        let index = pak.get(long(8)..long(8).checked_add(long(16))?)?;
        Some(foot[..4] == MAGIC.to_le_bytes() && Sha1::digest(index).as_slice() == &foot[24..])
    };
    check().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    #[test]
    fn valid_until_it_is_cut_off() {
        let files = [("a/b.uasset".to_string(), vec![1, 2, 3])].into();
        let pak = super::write(&files);
        assert!(super::is_valid(&pak));
        assert!(!super::is_valid(&pak[..pak.len() - 1]));
        assert!(!super::is_valid(&[]));
    }
}
