//! Looks for a newer client on GitHub, and replaces this one with it.

use crate::install::get;
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

const RELEASE: &str = "https://api.github.com/repos/Zexyen/KH3RandomizerClient/releases/latest";
const ASSET: &str = if cfg!(windows) { "_windows.zip" } else { "_linux.tar.gz" };
const APPIMAGE: &str = "_linux.AppImage";
const PROGRAM: &str = if cfg!(windows) { "kh3-randomizer.exe" } else { "kh3-randomizer" };

#[derive(Clone, Debug)]
pub struct Update {
    pub version: String,
    /// The release page, which says what's new.
    pub page: String,
    url: String,
    digest: String,
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    version.trim_start_matches('v').split('.').map(|n| n.parse().ok()).collect()
}

/// The AppImage this runs from, if it does.
fn appimage() -> Option<PathBuf> {
    // these also get passed on to programs started from another AppImage, and that one shouldn't be replaced
    let inside = std::env::current_exe().ok()?.starts_with(std::env::var_os("APPDIR")?);
    std::env::var_os("APPIMAGE").filter(|_| inside).map(PathBuf::from)
}

/// The file an update replaces. The program in an AppImage is read-only, so there it's the AppImage.
fn this_file() -> std::io::Result<PathBuf> {
    appimage().map_or_else(std::env::current_exe, Ok)
}

/// The latest release, if it's newer than this client and has a download for this system.
pub fn check() -> Result<Option<Update>> {
    // releases are only built for these, so anything else was built by hand and has to be updated by hand
    if !cfg!(all(target_arch = "x86_64", any(windows, target_os = "linux"))) {
        return Ok(None);
    }
    let asset = if appimage().is_some() { APPIMAGE } else { ASSET };
    Ok(newer(&get(RELEASE)?.body_mut().read_json()?, env!("CARGO_PKG_VERSION"), asset))
}

fn newer(release: &serde_json::Value, current: &str, asset: &str) -> Option<Update> {
    let version = release["tag_name"].as_str()?;
    if numbers(version)? <= numbers(current)? {
        return None;
    }
    let asset = release["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(asset)))?;
    Some(Update {
        version: version.trim_start_matches('v').into(),
        page: release["html_url"].as_str()?.into(),
        url: asset["browser_download_url"].as_str()?.into(),
        digest: asset["digest"].as_str()?.into(),
    })
}

/// Downloads the update and puts it where this program is. Returns that path, to start it again from.
pub fn install(update: &Update) -> Result<PathBuf> {
    // Linux follows the file when it's renamed, so this has to be read before that
    let exe = this_file().context("couldn't find where the client is")?;
    let data = get(&update.url)?.body_mut().with_config().limit(500_000_000).read_to_vec().context("the download stopped early")?;
    let hash: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if update.digest != format!("sha256:{hash}") {
        bail!("the download is damaged, try again");
    }
    replace(&exe, &unpack(&data, &update.url)?)?;
    Ok(exe)
}

fn unpack(data: &[u8], name: &str) -> Result<Vec<u8>> {
    if name.ends_with(APPIMAGE) {
        return Ok(data.to_vec());
    }
    let mut program = Vec::new();
    if name.ends_with(".zip") {
        zip::ZipArchive::new(Cursor::new(data))?.by_name(PROGRAM)?.read_to_end(&mut program)?;
    } else {
        for file in tar::Archive::new(flate2::read::GzDecoder::new(data)).entries()? {
            let mut file = file?;
            if file.path()?.ends_with(PROGRAM) {
                file.read_to_end(&mut program)?;
                break;
            }
        }
    }
    if program.is_empty() {
        bail!("the download doesn't have {PROGRAM} in it");
    }
    Ok(program)
}

/// Windows can't overwrite or delete a program that's running, but it can rename it.
fn replace(exe: &Path, program: &[u8]) -> Result<()> {
    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    let written = fs::write(&new, program).and_then(|_| fs::set_permissions(&new, fs::metadata(exe)?.permissions()));
    let done = written.and_then(|_| fs::rename(exe, &old)).and_then(|_| {
        fs::rename(&new, exe).inspect_err(|_| {
            let _ = fs::rename(&old, exe);
        })
    });
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done.with_context(|| format!("couldn't replace {}, check the folder's permissions", exe.display()))
}

/// Deletes the version from before the last update, which couldn't be done while it was running.
pub fn clean_up() {
    if let Ok(exe) = this_file() {
        let _ = fs::remove_file(exe.with_extension("old"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;

    #[test]
    fn only_offers_newer_releases_with_a_download() {
        let release = |tag: &str, asset: &str| {
            json!({"tag_name": tag, "html_url": "page", "assets": [
                {"name": "other.txt", "browser_download_url": "no", "digest": "no"},
                {"name": format!("KH3RandomizerClient{asset}"), "browser_download_url": "url", "digest": "sha256:0"},
            ]})
        };
        for (tag, current, offered) in [
            ("2.0.1", "2.0.0", true),
            ("v2.10.0", "2.9.0", true),
            ("2.0.0", "2.0.0", false),
            ("1.3.4.1", "2.0.0", false),
            ("nightly", "2.0.0", false),
        ] {
            assert_eq!(newer(&release(tag, ASSET), current, ASSET).is_some(), offered, "{tag} from {current}");
        }
        assert_eq!(newer(&release("2.0.1", ASSET), "2.0.0", ASSET).unwrap().url, "url");
        assert!(newer(&release("2.0.1", "_mac.zip"), "2.0.0", ASSET).is_none());
        assert!(newer(&json!({"message": "rate limited"}), "2.0.0", ASSET).is_none());
    }

    #[test]
    fn unpacks_every_kind_of_download() {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(PROGRAM, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"new").unwrap();
        assert_eq!(unpack(&zip.finish().unwrap().into_inner(), "a_windows.zip").unwrap(), b"new");

        let tar = |name: &str| {
            let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), Default::default()));
            let mut header = tar::Header::new_gnu();
            header.set_size(3);
            tar.append_data(&mut header, name, &b"new"[..]).unwrap();
            tar.into_inner().unwrap().finish().unwrap()
        };
        assert_eq!(unpack(&tar(PROGRAM), "a_linux.tar.gz").unwrap(), b"new");
        assert_eq!(unpack(b"new", "a_linux.AppImage").unwrap(), b"new");
        assert!(unpack(&tar("LICENSE"), "a_linux.tar.gz").is_err());
    }

    #[test]
    fn replaces_the_program_or_leaves_it_alone() {
        let folder = std::env::temp_dir().join(format!("kh3-test-{}-update", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let exe = folder.join(PROGRAM);
        fs::write(&exe, "one").unwrap();
        replace(&exe, b"two").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"two");
        assert_eq!(fs::read(exe.with_extension("old")).unwrap(), b"one");

        // a folder in the way makes the rename fail
        fs::remove_file(exe.with_extension("old")).unwrap();
        fs::create_dir_all(exe.with_extension("old").join("x")).unwrap();
        assert!(replace(&exe, b"three").is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"two");
        assert!(!exe.with_extension("new").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
