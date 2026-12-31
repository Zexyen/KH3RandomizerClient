//! Finds the game, backs up saves, and puts paks in the mods folder.

use crate::pak;
use anyhow::{Context, Result, bail};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const STEAM_APP: u32 = 2552450;
const GAME: &str = "KINGDOM HEARTS III";
const SEED_PREFIX: &str = "pakchunk99-randomizer-";
const MOD_PREFIX: &str = "pakchunk99-GardenOfAssemblageRandomizer";
const MOD_RELEASE: &str = "https://api.github.com/repos/Water-and-Critic/KH3-Rando-GoA/releases/latest";

/// The number makes it win from the patches Steam ships (`_0_P`) and from the main mod (`_99_P`),
/// as the seed has its own version of the mod's Station of Awakening.
pub fn seed_file_name(seed: &str) -> String {
    format!("{SEED_PREFIX}{seed}_100_P.pak")
}

/// Letters, numbers, dashes and underscores, as the name ends up in a file name.
pub fn clean_seed_name(seed: &str) -> String {
    seed.chars().filter(|c| c.is_alphanumeric() || "-_".contains(*c)).take(100).collect()
}

/// Accepts the game folder, or anything between it and the Paks folder.
pub fn find_paks(folder: &Path) -> Option<PathBuf> {
    ["", "Paks", "Content/Paks", "KINGDOM HEARTS III/Content/Paks"]
        .iter()
        .map(|sub| folder.join(sub))
        // other games have a Paks folder too, so look for the game's own file
        .find(|p| p.join("pakchunk0-WindowsNoEditor.pak").is_file())
}

/// Paks folders of every install that Steam, Epic, Heroic and Legendary know about.
pub fn find_games() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    for steam in steamlocate::locate_all().unwrap_or_default() {
        if let Ok(Some((app, library))) = steam.find_app(STEAM_APP) {
            folders.push(library.resolve_app_dir(&app));
        }
    }
    let epic = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_default();
    for item in fs::read_dir(epic.join("Epic/EpicGamesLauncher/Data/Manifests")).into_iter().flatten().flatten() {
        let json = read_json(&item.path());
        folders.extend(json["InstallLocation"].as_str().map(PathBuf::from));
    }
    for config in config_dirs() {
        for list in ["heroic/legendaryConfig/legendary/installed.json", "legendary/installed.json"] {
            for game in read_json(&config.join(list)).as_object().into_iter().flat_map(|m| m.values()) {
                folders.extend(game["install_path"].as_str().map(PathBuf::from));
            }
        }
    }
    let mut paks: Vec<_> = folders.iter().filter_map(|f| find_paks(f)).filter_map(|p| p.canonicalize().ok()).collect();
    paks.sort();
    paks.dedup();
    paks
}

fn config_dirs() -> Vec<PathBuf> {
    let flatpak = dirs::home_dir().map(|h| h.join(".var/app/com.heroicgameslauncher.hgl/config"));
    dirs::config_dir().into_iter().chain(flatpak).collect()
}

fn read_json(path: &Path) -> serde_json::Value {
    fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Save folders for this install. On Linux they're inside the Proton or Wine prefix.
pub fn find_saves(paks: &Path) -> Vec<PathBuf> {
    let mut documents: Vec<PathBuf> = dirs::document_dir().into_iter().collect();
    if cfg!(not(windows)) {
        let mut prefixes = Vec::new();
        if let Some(steamapps) = paks.ancestors().find(|p| p.ends_with("steamapps")) {
            prefixes.push(steamapps.join(format!("compatdata/{STEAM_APP}")));
        }
        for config in config_dirs() {
            for file in fs::read_dir(config.join("heroic/GamesConfig")).into_iter().flatten().flatten() {
                for game in read_json(&file.path()).as_object().into_iter().flat_map(|m| m.values()) {
                    prefixes.extend(game["winePrefix"].as_str().map(PathBuf::from));
                }
            }
        }
        for prefix in prefixes {
            for users in ["pfx/drive_c/users", "drive_c/users"] {
                let users = fs::read_dir(prefix.join(users)).into_iter().flatten().flatten();
                documents.extend(users.map(|u| u.path().join("Documents")));
            }
        }
    }
    let mut saves: Vec<_> = documents
        .iter()
        .flat_map(|d| [d.join("My Games").join(GAME), d.join(GAME)])
        .filter_map(|p| p.canonicalize().ok())
        .filter(|p| p.is_dir())
        .collect();
    saves.sort();
    saves.dedup();
    saves
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to).with_context(|| format!("couldn't copy {}", entry.path().display()))?;
        }
    }
    Ok(())
}

/// Copies the saves into a new folder under `into`, and returns it.
pub fn back_up_saves(saves: &[PathBuf], into: &Path) -> Result<PathBuf> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let folder = into.join(format!("saves-{now}"));
    for (i, save) in saves.iter().enumerate() {
        copy_dir(save, &folder.join(i.to_string()).join(GAME)).context("couldn't back up your saves, so nothing was installed")?;
        // so it's clear where each one goes back to
        fs::write(folder.join(i.to_string()).join("original location.txt"), save.display().to_string())?;
    }
    Ok(folder)
}

fn mods_with(paks: &Path, prefix: &str) -> Vec<PathBuf> {
    let files = fs::read_dir(paks.join("~mods")).into_iter().flatten().flatten();
    let mut found: Vec<_> = files.map(|f| f.path()).filter(|p| file_name(p).starts_with(prefix)).collect();
    found.sort();
    found
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn is_pak(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "pak")
}

/// Name of the seed the game will load.
pub fn installed_seed(paks: &Path) -> Option<String> {
    let file = mods_with(paks, SEED_PREFIX).into_iter().find(|p| is_pak(p))?;
    let name = file_name(&file);
    let name = name.strip_prefix(SEED_PREFIX)?.strip_suffix(".pak")?;
    // 2.0.0 used 50
    Some(name.strip_suffix("_100_P").or(name.strip_suffix("_50_P")).unwrap_or(name).to_string())
}

pub fn has_mod(paks: &Path) -> bool {
    mods_with(paks, MOD_PREFIX).iter().any(|p| is_pak(p))
}

/// Writes next to the file first, so a full disk or a crash never leaves half a pak for the game to load.
fn write_file(path: &Path, data: &[u8]) -> Result<()> {
    let part = path.with_extension("part");
    let done = fs::write(&part, data).and_then(|_| fs::rename(&part, path));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done.with_context(|| format!("couldn't write {}, check the folder's permissions and close the game", path.display()))
}

/// Writes the seed and its spoiler log to a folder.
pub fn save_seed(folder: &Path, seed: &str, pak: &[u8], log: &str) -> Result<PathBuf> {
    fs::create_dir_all(folder).with_context(|| format!("couldn't create {}", folder.display()))?;
    let path = folder.join(seed_file_name(seed));
    write_file(&path, pak)?;
    write_file(&folder.join(format!("SpoilerLog-{seed}.json")), log.as_bytes())?;
    Ok(path)
}

/// Makes this the only seed the game loads. The ones before it are kept, with a name the game ignores.
pub fn install_seed(paks: &Path, seed: &str, pak: &[u8], log: &str) -> Result<PathBuf> {
    let path = save_seed(&paks.join("~mods"), seed, pak, log)?;
    for old in mods_with(paks, SEED_PREFIX).into_iter().filter(|p| is_pak(p) && *p != path) {
        fs::rename(&old, old.with_extension("pak.disabled")).with_context(|| format!("couldn't turn off {}", old.display()))?;
    }
    Ok(path)
}

pub(crate) fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>> {
    ureq::get(url).header("User-Agent", "kh3-randomizer").call().context("couldn't reach GitHub")
}

/// Downloads the Garden of Assemblage mod, which every seed needs.
pub fn install_mod(paks: &Path) -> Result<()> {
    let release: serde_json::Value = get(MOD_RELEASE)?.body_mut().read_json()?;
    let assets = release["assets"].as_array().map(Vec::as_slice).unwrap_or_default();
    let names = |a: &&serde_json::Value| a["name"].as_str().is_some_and(|n| n.starts_with(MOD_PREFIX) && n.ends_with(".pak") && !n.contains(['/', '\\']));
    let asset = assets.iter().find(names).context("the latest release has no pak")?;
    let url = asset["browser_download_url"].as_str().context("the latest release has no download link")?;
    let data = get(url)?.body_mut().with_config().limit(500_000_000).read_to_vec().context("the download stopped early")?;
    if !pak::is_valid(&data) {
        bail!("the download is damaged, try again");
    }
    let mods = paks.join("~mods");
    fs::create_dir_all(&mods).with_context(|| format!("couldn't create {}", mods.display()))?;
    write_file(&mods.join(asset["name"].as_str().unwrap()), &data)
}

/// Deletes the randomizer's own files and leaves other mods alone.
pub fn uninstall(paks: &Path) -> Result<usize> {
    let mut files = mods_with(paks, SEED_PREFIX);
    files.extend(mods_with(paks, MOD_PREFIX));
    files.extend(mods_with(paks, "SpoilerLog-"));
    for f in &files {
        fs::remove_file(f).with_context(|| format!("couldn't delete {}", f.display()))?;
    }
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_game(name: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("kh3-test-{}-{name}", std::process::id()));
        let paks = root.join("steamapps/common/KINGDOM HEARTS III/KINGDOM HEARTS III/Content/Paks");
        fs::create_dir_all(&paks).unwrap();
        fs::write(paks.join("pakchunk0-WindowsNoEditor.pak"), "").unwrap();
        (root, paks)
    }

    #[test]
    fn installs_and_uninstalls_without_touching_other_files() {
        let (root, paks) = fake_game("install");
        let mods = paks.join("~mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join("other.pak"), "x").unwrap();
        fs::write(mods.join("pakchunk99-randomizer-old.pak"), "x").unwrap();

        install_seed(&paks, "one", b"1", "{}").unwrap();
        install_seed(&paks, "two", b"2", "{}").unwrap();
        assert_eq!(installed_seed(&paks).as_deref(), Some("two"));
        let active: Vec<_> = mods_with(&paks, SEED_PREFIX).into_iter().filter(|p| is_pak(p)).collect();
        assert_eq!(active, [mods.join("pakchunk99-randomizer-two_100_P.pak")]);
        assert!(mods.join("pakchunk99-randomizer-one_100_P.pak.disabled").is_file());

        uninstall(&paks).unwrap();
        assert_eq!(installed_seed(&paks), None);
        let left: Vec<_> = fs::read_dir(&mods).unwrap().map(|f| file_name(&f.unwrap().path())).collect();
        assert_eq!(left, ["other.pak"]);
        assert!(paks.join("pakchunk0-WindowsNoEditor.pak").is_file());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn finds_the_game_from_any_folder_and_its_proton_saves() {
        let (root, paks) = fake_game("find");
        for folder in paks.ancestors().take(4) {
            assert_eq!(find_paks(folder), Some(paks.clone()), "{}", folder.display());
        }
        assert_eq!(find_paks(&root), None);

        let save = root.join("steamapps/compatdata/2552450/pfx/drive_c/users/steamuser/Documents/My Games/KINGDOM HEARTS III");
        fs::create_dir_all(save.join("Steam/1")).unwrap();
        fs::write(save.join("Steam/1/slot"), "save").unwrap();
        if cfg!(not(windows)) {
            assert!(find_saves(&paks).contains(&save.canonicalize().unwrap()));
        }
        let backup = back_up_saves(&[save], &root.join("backups")).unwrap();
        assert_eq!(fs::read(backup.join("0").join(GAME).join("Steam/1/slot")).unwrap(), b"save");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn seed_names_are_safe_file_names() {
        assert_eq!(clean_seed_name("../My seed! é_1-2"), "Myseedé_1-2");
    }
}
