#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::{Context, Result};
use eframe::egui::{self, Button, Color32, ComboBox, Grid, Modal, RichText, ScrollArea, Slider, TextEdit, Ui};
use kh3_randomizer::{
    config::*,
    install, names, pak,
    randomizer::{self, Cat, DEFAULT_BOSSES, DEFAULT_ENEMIES, DEFAULT_PARTY, DEFAULTS, Randomized, Slot, each, pool_of},
    rng::Random,
    seed::{self, SpoilerLog},
    update::{self, Update},
};
use std::{
    cell::OnceCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, OnceLock,
        mpsc::{Receiver, channel},
    },
};

const ACCENT: Color32 = Color32::from_rgb(90, 170, 255);
const WARN: Color32 = Color32::from_rgb(255, 170, 60);
const BAD: Color32 = Color32::from_rgb(255, 100, 100);
const GOOD: Color32 = Color32::from_rgb(100, 210, 120);

/// The old client allowed this many too, otherwise there isn't enough room to move items around.
const MAX_NOT_RANDOM: usize = 9;
/// More than this doesn't fit in the Secret Reports.
const MAX_HINTS: usize = 60;

fn main() -> eframe::Result {
    update::clean_up();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("the icon is a png");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Kingdom Hearts 3 Randomizer")
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([860.0, 560.0])
            .with_icon(icon),
        ..Default::default()
    };
    let restart = Rc::new(OnceCell::new());
    let app_restart = restart.clone();
    eframe::run_native("KH3Randomizer", options, Box::new(|cc| Ok(Box::new(App::new(cc, app_restart)))))?;
    // only once the window is gone, as closing it is what saves the settings the new one loads
    if let Some(exe) = restart.get() {
        std::process::Command::new(exe).spawn().map_err(|e| eframe::Error::AppCreation(e.into()))?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Pools,
    QoL,
    Hints,
    Clear,
    Items,
    Install,
    About,
}

const PAGES: [(Page, &str); 7] = [
    (Page::Pools, "Seed and pools"),
    (Page::QoL, "Quality of life"),
    (Page::Hints, "Hints"),
    (Page::Clear, "Clear conditions"),
    (Page::Items, "Items and spoilers"),
    (Page::Install, "Install"),
    (Page::About, "About"),
];

/// Something on the items page that's being changed.
enum Change {
    Slot(Slot),
    Enemy(String),
    Boss(String),
    Party(String),
}

enum Target {
    Game { paks: PathBuf, back_up: bool, install_mod: bool },
    Folder(PathBuf),
}

struct App {
    logo: egui::TextureHandle,
    page: Page,
    preset: Preset,
    seed: String,
    /// Set when a spoiler log from 1.3.5 or the website is loaded.
    legacy: bool,
    result: Option<Result<Randomized, String>>,
    /// Settings that `result` belongs to.
    made_for: (String, Pool),
    edits: Vec<(Slot, Slot)>,
    actors_changed: bool,

    show_spoilers: bool,
    section: String,
    search: String,
    change: Option<Change>,
    change_search: String,
    hint_search: String,
    clear_search: String,
    preset_name: String,

    games: Vec<PathBuf>,
    paks: Option<PathBuf>,
    confirm_install: Option<(PathBuf, Vec<PathBuf>)>,
    confirm_remove: bool,
    saves_are_safe: bool,
    job: Option<(&'static str, Receiver<Result<String>>)>,
    message: Option<Result<String, String>>,

    /// Set by the check at the start when there's a newer version.
    update: Arc<OnceLock<Update>>,
    /// Where the new version is, once it's installed.
    updated: Arc<OnceLock<PathBuf>>,
    /// Tells `main` to start this after the window closes.
    restart: Rc<OnceCell<PathBuf>>,
}

fn data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| ".".into()).join("KH3Randomizer")
}

/// Windows adds this to full paths, and nobody types it.
fn show(path: &Path) -> String {
    path.display().to_string().trim_start_matches(r"\\?\").to_string()
}

fn random_name() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let mut rng = Random::new((now.as_nanos() ^ std::process::id() as u128) as i32);
    let chars = b"abcdefghijkmnpqrstuvwxyz23456789";
    (0..12).map(|_| chars[rng.index(chars.len())] as char).collect()
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(text).size(17.0).strong().color(ACCENT));
    ui.add_space(4.0);
}

/// Row of buttons where one is picked.
fn choice(ui: &mut Ui, mode: &mut Mode, options: &[(Mode, &str)], full: bool) {
    ui.horizontal(|ui| {
        for (m, name) in options {
            // going back to Randomize is always fine, it's the others there's a limit on
            let on = *m == Mode::Randomize || *mode != Mode::Randomize || !full;
            if ui.add_enabled(on, Button::selectable(*mode == *m, *name)).clicked() {
                *mode = *m;
            }
        }
    });
}

impl App {
    fn new(cc: &eframe::CreationContext, restart: Rc<OnceCell<PathBuf>>) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|style| {
            // the default grey is hard to read
            style.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(205);
            style.visuals.weak_text_color = Some(Color32::from_gray(160));
        });
        let load = |key: &str| cc.storage.and_then(|s| s.get_string(key));
        let mut preset = Preset::default();
        if let Some(text) = load("preset")
            && preset.import(&text).is_err()
        {
            preset = Preset::default();
        }
        let games = install::find_games();
        let saved = load("paks").map(PathBuf::from).filter(|p| install::find_paks(p).is_some());
        let paks = saved.or_else(|| games.first().cloned());
        let logo = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).expect("the logo is a png");
        let logo = egui::ColorImage::from_rgba_unmultiplied([logo.width as usize, logo.height as usize], &logo.rgba);
        let update = Arc::new(OnceLock::new());
        let (found, ctx) = (update.clone(), cc.egui_ctx.clone());
        std::thread::spawn(move || {
            // everything else works offline, so a failed check isn't worth an error
            if let Ok(Some(new)) = update::check() {
                let _ = found.set(new);
                ctx.request_repaint();
            }
        });
        Self {
            logo: cc.egui_ctx.load_texture("logo", logo, Default::default()),
            page: Page::Pools,
            made_for: (String::new(), preset.pool.clone()),
            preset,
            seed: random_name(),
            legacy: false,
            result: None,
            edits: vec![],
            actors_changed: false,
            show_spoilers: false,
            section: "Olympus".into(),
            search: String::new(),
            change: None,
            change_search: String::new(),
            hint_search: String::new(),
            clear_search: String::new(),
            preset_name: String::new(),
            games,
            paks,
            confirm_install: None,
            confirm_remove: false,
            saves_are_safe: false,
            job: None,
            message: None,
            update,
            updated: Default::default(),
            restart,
        }
    }

    /// Items only depend on the seed and the pools, so they're made again when one of those changes.
    fn refresh(&mut self) {
        if self.made_for.0 == self.seed && self.made_for.1 == self.preset.pool {
            return;
        }
        self.made_for = (self.seed.clone(), self.preset.pool.clone());
        self.legacy = false;
        self.reset_changes();
    }

    fn reset_changes(&mut self) {
        self.result = None;
        self.edits.clear();
        self.actors_changed = false;
    }

    fn randomized(&mut self) -> Result<&mut Randomized, String> {
        let make = || randomizer::randomize(&self.seed, &self.preset.pool, self.legacy).map_err(|e| format!("{e:#}"));
        self.result.get_or_insert_with(make).as_mut().map_err(|e| e.clone())
    }

    fn load_log(&mut self, path: &Path) -> Result<String> {
        let log: SpoilerLog = serde_json::from_slice(&std::fs::read(path)?).context("this isn't a spoiler log")?;
        let mut preset = self.preset.clone();
        preset.pool = log.pool();
        preset.fill_defaults();
        let seed = install::clean_seed_name(&log.seed_name);
        let legacy = log.is_legacy();
        let mut result = randomizer::randomize(&seed, &preset.pool, legacy)?;
        let edits = log.edits(&result.options)?;
        for (a, b) in &edits {
            randomizer::swap_slots(&mut result.options, a, b, legacy);
        }
        for (name, enemy) in &log.enemies {
            if let Some(e) = result.enemies.get_mut(name) {
                e.enemy_path = enemy.clone();
            }
        }
        for (map, saved) in [(&mut result.bosses, &log.bosses), (&mut result.party, &log.party_members)] {
            for (id, value) in saved {
                if let Some(v) = map.get_mut(id) {
                    *v = value.clone();
                }
            }
        }
        self.made_for = (seed.clone(), preset.pool.clone());
        self.preset = preset;
        self.legacy = legacy;
        self.edits = edits;
        self.actors_changed = false;
        self.result = Some(Ok(result));
        self.show_spoilers = true;
        self.page = Page::Items;
        Ok(format!("Loaded the spoiler log for {seed}."))
    }

    fn start(&mut self, ctx: &egui::Context, label: &'static str, job: impl FnOnce() -> Result<String> + Send + 'static) {
        let (send, receive) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(job());
            ctx.request_repaint();
        });
        self.message = None;
        self.job = Some((label, receive));
    }

    fn generate(&mut self, ctx: &egui::Context, target: Target) {
        let r = match self.randomized() {
            Ok(r) => r.clone(),
            Err(e) => {
                self.message = Some(Err(e));
                return;
            }
        };
        let (seed, preset, edits, legacy) = (self.seed.clone(), self.preset.clone(), self.edits.clone(), self.legacy);
        self.start(ctx, "Making the seed...", move || {
            let pak = pak::write(&seed::build(&seed, &r, &preset, legacy)?);
            let log = serde_json::to_string_pretty(&SpoilerLog::new(&seed, &r, &preset, &edits, legacy))?;
            match target {
                Target::Folder(folder) => {
                    let path = install::save_seed(&folder, &seed, &pak, &log)?;
                    Ok(format!("Saved to {}. Copy it into the game's ~mods folder to play.", show(&path)))
                }
                Target::Game { paks, back_up, install_mod } => {
                    let mut done = String::new();
                    if back_up {
                        let to = install::back_up_saves(&install::find_saves(&paks), &data_dir().join("save-backups"))?;
                        done = format!(" Your saves are backed up in {}.", show(&to));
                    }
                    if install_mod {
                        install::install_mod(&paks).context("couldn't install the main mod")?;
                    }
                    install::install_seed(&paks, &seed, &pak, &log)?;
                    Ok(format!("{seed} is installed, start the game and have fun!{done}"))
                }
            }
        });
    }

    fn pick_paks(&mut self) {
        let Some(folder) = rfd::FileDialog::new().set_title("Choose the KINGDOM HEARTS III folder").pick_folder() else { return };
        match install::find_paks(&folder) {
            Some(p) => {
                if !self.games.contains(&p) {
                    self.games.push(p.clone());
                }
                self.paks = Some(p);
                self.message = None;
            }
            None => self.message = Some(Err(format!("{} doesn't have the game in it. Choose the KINGDOM HEARTS III folder.", show(&folder)))),
        }
    }

    fn update_offer(&mut self, ui: &mut Ui) {
        let Some(new) = self.update.get().cloned() else { return };
        let idle = self.job.is_none();
        ui.add_space(16.0);
        ui.separator();
        if let Some(exe) = self.updated.get() {
            ui.label(format!("Version {} is installed.", new.version));
            ui.weak("Install or save your seed before you restart, otherwise you lose its name and changes.");
            if ui.add_enabled(idle, Button::new("Restart")).clicked() {
                let _ = self.restart.set(exe.clone());
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        ui.colored_label(GOOD, format!("Version {} is out!", new.version));
        ui.hyperlink_to("What's new", &new.page);
        ui.weak("Seeds can be different between versions, so update together with your friends.");
        if ui.add_enabled(idle, Button::new("Update")).clicked() {
            let updated = self.updated.clone();
            self.start(ui.ctx(), "Downloading the update...", move || {
                let _ = updated.set(update::install(&new).context("couldn't update")?);
                Ok(format!("Version {} is installed, restart the client to use it.", new.version))
            });
        }
    }

    // Pages

    fn pools_page(&mut self, ui: &mut Ui) {
        heading(ui, "Seed name");
        ui.horizontal(|ui| {
            let mut name = self.seed.clone();
            if ui.add(TextEdit::singleline(&mut name).desired_width(320.0)).changed() {
                self.seed = install::clean_seed_name(&name);
            }
            if ui.button("Random").clicked() {
                self.seed = random_name();
            }
        });
        ui.weak("The same name with the same settings always gives the same seed.");
        self.presets(ui);

        let selections = &mut self.preset.pool.selections;
        let not_random =
            selections.iter().filter(|(k, m)| (WORLD_POOLS.contains(&k.as_str()) || MISC_POOLS.contains(&k.as_str())) && *k != "Always On" && **m != Mode::Randomize).count();
        let left = MAX_NOT_RANDOM.saturating_sub(not_random);
        const ITEMS: [(Mode, &str); 3] = [(Mode::Vanilla, "Vanilla"), (Mode::Randomize, "Randomize"), (Mode::Replace, "Replace")];

        heading(ui, "Worlds");
        ui.label(format!(
            "Vanilla keeps the normal items. Replace moves important items out to the randomized pools. {left} more pools can be Vanilla or Replace."
        ));
        let limiters = &mut self.preset.pool.limiters;
        Grid::new("worlds").num_columns(4).spacing([24.0, 6.0]).show(ui, |ui| {
            for (i, name) in WORLD_POOLS.iter().enumerate() {
                ui.label(*name);
                choice(ui, &mut selections[*name], &ITEMS, left == 0);
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });

        heading(ui, "Other items");
        Grid::new("misc").num_columns(4).spacing([24.0, 6.0]).show(ui, |ui| {
            for (name, about) in [
                ("Sora", "Starting abilities, starting Keyblade and level up rewards."),
                ("Equipment Abilities", "Abilities on armor, accessories and Keyblades."),
                ("Data Battle Rewards", "Rewards for beating Data Battles."),
                ("Moogle Workshop", "Synthesis items, photo mission rewards and abilities from upgrading Keyblades."),
                ("Fullcourse Abilities", "Abilities you get for a while from fullcourse meals."),
                ("Lucky Emblems", "Rewards for finding Lucky Emblems."),
                ("Flantastic Flans", "Rewards for flan missions."),
                ("Minigames", "Rewards for getting an A-Rank in a minigame."),
                ("Battlegates", "Rewards for completing a Battlegate."),
            ] {
                ui.label(name).on_hover_text(about);
                choice(ui, &mut selections[name], &ITEMS, left == 0);
                let limit = match name {
                    "Sora" => Some(("Level Up Limit", "Levels above this only give unimportant items.")),
                    "Moogle Workshop" => Some(("Moogle Synthesis Limit", "The most important items the shop can have.")),
                    "Lucky Emblems" => Some(("Lucky Emblem Limit", "Milestones from this one on only give unimportant items.")),
                    _ => None,
                };
                if let (Some((limit, about)), Mode::Randomize) = (limit, selections[name]) {
                    let (_, _, min, max, step) = *LIMITERS.iter().find(|l| l.0 == limit).unwrap();
                    ui.label(limit).on_hover_text(about);
                    ui.add(Slider::new(&mut limiters[limit], min..=max).step_by(step as f64)).on_hover_text(about);
                }
                ui.end_row();
            }
        });

        heading(ui, "Starting choices");
        if self.legacy {
            ui.weak("Seeds from an old spoiler log still ask for these in the game.");
        }
        ui.add_enabled_ui(!self.legacy, |ui| {
            Grid::new("start").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                for (name, options, about) in STARTING_CHOICES {
                    ui.label(name).on_hover_text(about);
                    ui.horizontal(|ui| {
                        for option in options {
                            ui.selectable_value(&mut self.preset.start[name], option.to_string(), option);
                        }
                    });
                    ui.end_row();
                }
            });
        });

        heading(ui, "Stats");
        Grid::new("stats").num_columns(4).spacing([24.0, 6.0]).show(ui, |ui| {
            for (name, about) in [
                ("Base Sora Stats", "Sora's starting health, magic and focus."),
                ("Level Up Stats", "Attack, magic, defense and AP from leveling up."),
                ("Keyblade Enhance Stats", "Attack and magic from upgrading Keyblades."),
                ("Equipment Stats", "Stats and resistances on equipment."),
                ("Food Effect Stats", "Stats from food."),
            ] {
                ui.label(name).on_hover_text(about);
                choice(ui, &mut selections[name], &[(Mode::Vanilla, "Vanilla"), (Mode::Balanced, "Balanced"), (Mode::Boosted, "Boosted")], false);
                ui.end_row();
            }
            ui.label("EXP Multiplier").on_hover_text("Multiplies the EXP every enemy gives.");
            ui.add(Slider::new(&mut self.preset.pool.exp_multiplier, 0.5..=5.0).step_by(0.5).suffix("x"));
            ui.end_row();
        });

        heading(ui, "Enemies and party");
        ui.colored_label(WARN, "These can make the game unstable, so you might not be able to finish the seed.");
        Grid::new("enemies").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
            for (name, about) in [
                ("Enemies", "Swaps enemies and mini-bosses per type, for instance every Shadow becomes a Neoshadow."),
                ("Bosses", "Swaps bosses in all worlds."),
                ("Party Members", "Swaps party members in all worlds."),
            ] {
                ui.label(name).on_hover_text(about);
                choice(ui, &mut selections[name], &[(Mode::Vanilla, "Vanilla"), (Mode::Randomize, "Randomize")], false);
                ui.end_row();
            }
        });

        heading(ui, "Exceptions");
        Grid::new("exceptions").num_columns(3).spacing([24.0, 6.0]).show(ui, |ui| {
            for (i, (name, _, about)) in EXCEPTIONS.iter().enumerate() {
                ui.checkbox(&mut self.preset.pool.exceptions[*name], *name).on_hover_text(*about);
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
    }

    fn presets(&mut self, ui: &mut Ui) {
        heading(ui, "Presets");
        let folder = data_dir().join("presets");
        let mut load = None;
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut self.preset_name).hint_text("Preset name").desired_width(180.0));
            let name = install::clean_seed_name(&self.preset_name.replace(' ', "-"));
            if ui.add_enabled(!name.is_empty(), Button::new("Save")).clicked() {
                let path = folder.join(format!("{name}.json"));
                let saved = std::fs::create_dir_all(&folder).map_err(Into::into).and_then(|_| self.save_preset(&path));
                self.message = Some(saved.map(|_| format!("Saved {name}.")).map_err(|e| format!("{e:#}")));
            }
            ComboBox::from_id_salt("presets").selected_text("Load...").show_ui(ui, |ui| {
                let mut files: Vec<_> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
                files.sort();
                for file in files {
                    let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    if ui.selectable_label(false, name).clicked() {
                        load = Some(file);
                    }
                }
            });
            if ui.button("Import file...").on_hover_text("Also takes settings from the website or the old client.").clicked() {
                load = rfd::FileDialog::new().add_filter("Settings", &["json"]).pick_file();
            }
            if ui.button("Export file...").clicked()
                && let Some(path) = rfd::FileDialog::new().set_file_name("kh3-settings.json").save_file()
            {
                self.message = Some(self.save_preset(&path).map(|_| format!("Saved to {}.", show(&path))).map_err(|e| format!("{e:#}")));
            }
            if ui.button("Defaults").clicked() {
                self.preset = Preset::default();
            }
        });
        ui.weak(format!("A preset has everything on the first four pages. They're kept in {}.", show(&folder)));
        if let Some(path) = load {
            let loaded = std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| Ok(self.preset.import(&t)?));
            self.message = Some(match loaded {
                Ok(()) => Ok(format!("Loaded {}.", show(&path))),
                Err(e) => Err(format!("Couldn't load {}: {e:#}", show(&path))),
            });
        }
    }

    fn save_preset(&self, path: &Path) -> Result<()> {
        Ok(std::fs::write(path, serde_json::to_string_pretty(&self.preset)?)?)
    }

    fn qol_page(&mut self, ui: &mut Ui) {
        for group in ["Bosses", "Events", "Items"] {
            heading(ui, group);
            for (_, name, _, _, about) in QOL.iter().filter(|q| q.0 == group) {
                ui.checkbox(&mut self.preset.qol.selections[group][*name], *name);
                ui.indent(name, |ui| ui.weak(*about));
            }
        }
    }

    fn hints_page(&mut self, ui: &mut Ui) {
        let hint = &mut self.preset.hint;
        heading(ui, "Secret Report hints");
        ui.horizontal(|ui| {
            for kind in HINT_TYPES {
                ui.selectable_value(&mut hint.kind, kind.to_string(), kind);
            }
        });
        ui.weak(match hint.kind.as_str() {
            "None" => "Secret Reports are blank.",
            "Verbose" => "Tells you exactly where an item is.",
            "Vague: By Category" => "Tells you how many important items a world has.",
            _ => "Tells you a world has an important item, one hint for each.",
        });
        if hint.kind == "None" {
            return;
        }
        heading(ui, &format!("Important items ({} of {MAX_HINTS})", hint.checks.len()));
        ui.horizontal(|ui| {
            for (group, checks) in HINT_GROUPS {
                let all = checks.iter().all(|c| hint.checks.iter().any(|h| h == c));
                if ui.selectable_label(all, group).clicked() {
                    hint.checks.retain(|h| !checks.contains(&h.as_str()));
                    if !all {
                        hint.checks.extend(checks.iter().map(|c| c.to_string()));
                        hint.checks.truncate(MAX_HINTS);
                    }
                }
            }
        });
        ui.add_space(6.0);
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            for (i, check) in hint.checks.iter().enumerate() {
                if ui.button(format!("{check}  ×")).on_hover_text("Remove").clicked() {
                    remove = Some(i);
                }
            }
        });
        if let Some(i) = remove {
            hint.checks.remove(i);
        }
        let have = hint.checks.clone();
        if let Some(id) = item_search(ui, &mut self.hint_search, |id| !have.iter().any(|h| h == names::value(id)))
            && have.len() < MAX_HINTS
        {
            hint.checks.push(names::value(&id).to_string());
        }
    }

    fn clear_page(&mut self, ui: &mut Ui) {
        let clear = &mut self.preset.clear;
        heading(ui, "What you need to open the last portal");
        ui.horizontal(|ui| {
            for (kind, label, list) in [("3 Proofs", "The 3 Proofs", &CLEAR_PROOFS[..]), ("7 Heart Pieces", "Kairi's 7 Heart Pieces", &CLEAR_HEARTS[..])] {
                if ui.selectable_label(clear.kind == kind, label).clicked() {
                    *clear = ClearCondition { kind: kind.into(), conditions: conditions(list) };
                }
            }
            if ui.selectable_label(clear.kind == "Custom", "Custom").clicked() {
                clear.kind = "Custom".into();
            }
        });
        ui.add_space(6.0);
        let before = clear.conditions.clone();
        let mut remove = None;
        Grid::new("clear").num_columns(3).spacing([16.0, 6.0]).show(ui, |ui| {
            for (id, count) in &mut clear.conditions {
                ui.label(names::value(id));
                ui.add(egui::DragValue::new(count).range(1..=99));
                if ui.button("Remove").clicked() {
                    remove = Some(id.clone());
                }
                ui.end_row();
            }
        });
        if let Some(id) = remove {
            clear.conditions.shift_remove(&id);
        }
        if let Some(id) = item_search(ui, &mut self.clear_search, |id| !clear.conditions.contains_key(id)) {
            clear.conditions.insert(id, 1);
        }
        if clear.conditions != before {
            clear.kind = "Custom".into();
        }
        if clear.conditions.is_empty() {
            ui.colored_label(WARN, "Nothing is needed, so the last portal is open from the start.");
        }
    }

    fn items_page(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button("Load spoiler log...").clicked()
                && let Some(path) = rfd::FileDialog::new().add_filter("Spoiler log", &["json"]).pick_file()
            {
                self.message = Some(self.load_log(&path).map_err(|e| format!("{e:#}")));
            }
            ui.checkbox(&mut self.show_spoilers, "Show spoilers");
            let changed = !self.edits.is_empty() || self.actors_changed;
            if ui.add_enabled(changed, Button::new("Undo all changes")).clicked() {
                self.reset_changes();
            }
        });
        ui.weak("Change anything here to make your own seed. Changing the seed name or the pools starts over.");
        if self.legacy {
            ui.colored_label(WARN, "This log is from 1.3.5 or the website, so the seed is made the way they did, including their bugs.");
        }
        let legacy = self.legacy;
        if let Err(e) = self.randomized() {
            ui.colored_label(BAD, format!("These settings don't work: {e}"));
            return;
        }
        let r = self.result.as_ref().unwrap().as_ref().unwrap();

        ui.horizontal(|ui| {
            ComboBox::from_id_salt("section").selected_text(&self.section).width(200.0).height(500.0).show_ui(ui, |ui| {
                for name in WORLD_POOLS.iter().chain(&MISC_POOLS).chain(&STAT_POOLS).chain(&ENEMY_POOLS) {
                    ui.selectable_value(&mut self.section, name.to_string(), *name);
                }
            });
            ui.add(TextEdit::singleline(&mut self.search).hint_text("Search everything").desired_width(260.0));
        });
        ui.separator();

        let search = self.search.trim().to_lowercase();
        let wanted = |section: &str, texts: &[&str]| {
            if search.is_empty() { section == self.section } else { texts.iter().any(|t| t.to_lowercase().contains(&search)) }
        };
        let mut rows: Vec<(String, String, Change)> = Vec::new();
        for (&cat, sub, name, value) in each(&r.options) {
            if !editable(cat, sub, name, legacy) {
                continue;
            }
            let place = place_name(cat, sub, name);
            let item = item_name(value);
            // searching by item would give it away
            let texts = [place.as_str(), if self.show_spoilers { item } else { "" }];
            if wanted(pool_of(cat, sub), &texts) {
                let slot = Slot { cat, sub: sub.into(), name: name.into(), value: value.clone() };
                rows.push((place, item.into(), Change::Slot(slot)));
            }
        }
        for (name, e) in &r.enemies {
            let enemy = names::enemy(&e.enemy_path);
            if wanted("Enemies", &[name, if self.show_spoilers { enemy } else { "" }]) {
                rows.push((name.clone(), enemy.into(), Change::Enemy(name.clone())));
            }
        }
        for (section, map, change) in
            [("Bosses", &r.bosses, Change::Boss as fn(String) -> Change), ("Party Members", &r.party, Change::Party as fn(String) -> Change)]
        {
            for (id, value) in map {
                let [from, to] = [id, value].map(|v| if section == "Bosses" { names::boss(v) } else { names::party(v) });
                if wanted(section, &[from, if self.show_spoilers { to } else { "" }]) {
                    rows.push((from.into(), to.into(), change(id.clone())));
                }
            }
        }
        if rows.is_empty() {
            ui.label(if search.is_empty() { "Nothing is randomized here." } else { "Nothing found." });
        }
        let mut change = None;
        let height = ui.spacing().interact_size.y;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, height, rows.len(), |ui, range| {
            for (place, item, what) in rows.drain(range) {
                ui.horizontal(|ui| {
                    let width = ui.available_width();
                    let cell = |ui: &mut Ui, width: f32, text: &str| {
                        ui.allocate_ui_with_layout([width, height].into(), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(width);
                            ui.add(egui::Label::new(text).truncate())
                        })
                        .inner
                    };
                    let about = match &what {
                        Change::Slot(s) => names::describe(s.cat, &s.sub),
                        _ => String::new(),
                    };
                    cell(ui, width * 0.42, &place).on_hover_text(if about.is_empty() { &place } else { &about });
                    cell(ui, width * 0.40, if self.show_spoilers { &item } else { "Hidden" });
                    if ui.button("Change").clicked() {
                        change = Some(what);
                    }
                });
            }
        });
        if change.is_some() {
            self.change = change;
            self.change_search.clear();
        }
    }

    fn change_window(&mut self, ctx: &egui::Context) {
        let Some(change) = &self.change else { return };
        let Some(Ok(r)) = &mut self.result else {
            self.change = None;
            return;
        };
        let search = self.change_search.trim().to_lowercase();
        let legacy = self.legacy;
        let mut edit = None;
        let mut actor = None;
        let window = Modal::new(egui::Id::unique("change")).show(ctx, |ui| {
            ui.set_width(560.0);
            let title = match change {
                Change::Slot(s) => format!("{}: {}", pool_of(s.cat, &s.sub), place_name(s.cat, &s.sub, &s.name)),
                Change::Enemy(name) => name.clone(),
                Change::Boss(id) => names::boss(id).into(),
                Change::Party(id) => names::party(id).into(),
            };
            heading(ui, &title);
            if let Change::Slot(s) = change
                && s.cat.is_stat()
            {
                if self.change_search.is_empty() {
                    self.change_search = s.value.clone();
                }
                let number = ui.text_edit_singleline(&mut self.change_search);
                let value = self.change_search.trim().to_string();
                let ok = value.parse::<i32>().is_ok();
                if !ok {
                    ui.colored_label(BAD, "This has to be a whole number.");
                }
                let enter = number.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    if ui.add_enabled(ok, Button::new("Change")).clicked() || (enter && ok) {
                        edit = Some((s.clone(), Slot { value, ..s.clone() }));
                    }
                    if ui.button("Cancel").clicked() {
                        ui.close();
                    }
                });
                return;
            }
            let mut choices: Vec<(String, String, Option<Slot>)> = Vec::new();
            match change {
                Change::Slot(s) => {
                    ui.label("Choose what to swap it with. Only items that work in both places are shown.");
                    let default = &DEFAULTS[&s.cat][&s.sub][&s.name];
                    for (&cat, sub, name, value) in each(&r.options) {
                        let same = cat == s.cat && sub == s.sub && name == s.name;
                        if cat.is_stat() || same || !editable(cat, sub, name, legacy) {
                            continue;
                        }
                        if !randomizer::fits(s.cat, &s.name, value) || !randomizer::fits(cat, name, &s.value) {
                            continue;
                        }
                        let mut label = format!("{} (from {}: {})", item_name(value), pool_of(cat, sub), place_name(cat, sub, name));
                        if value == default {
                            label += ", default";
                        }
                        choices.push((label, value.clone(), Some(Slot { cat, sub: sub.into(), name: name.into(), value: value.clone() })));
                    }
                }
                Change::Enemy(_) => choices.extend(DEFAULT_ENEMIES.values().map(|e| (names::enemy(&e.enemy_path).into(), e.enemy_path.clone(), None))),
                Change::Boss(_) => choices.extend(DEFAULT_BOSSES.values().map(|b| (names::boss(b).into(), b.clone(), None))),
                Change::Party(_) => choices.extend(DEFAULT_PARTY.values().map(|p| (names::party(p).into(), p.clone(), None))),
            }
            choices.sort_by(|a, b| a.0.cmp(&b.0));
            choices.dedup_by(|a, b| a.0 == b.0 && a.2.is_none());
            choices.retain(|c| c.0.to_lowercase().contains(&search));
            let field = ui.add(TextEdit::singleline(&mut self.change_search).hint_text("Search").desired_width(f32::INFINITY));
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            let height = ui.spacing().interact_size.y;
            ScrollArea::vertical().max_height(360.0).auto_shrink(false).show_rows(ui, height, choices.len(), |ui, range| {
                for (label, value, slot) in &choices[range] {
                    if ui.add(Button::selectable(false, label.as_str()).truncate()).clicked() {
                        match (change, slot) {
                            (Change::Slot(a), Some(b)) => edit = Some((a.clone(), b.clone())),
                            _ => actor = Some(value.clone()),
                        }
                    }
                }
            });
            if ui.button("Cancel").clicked() {
                ui.close();
            }
        });
        let done = edit.is_some() || actor.is_some();
        if let Some((a, b)) = edit {
            randomizer::swap_slots(&mut r.options, &a, &b, legacy);
            self.edits.push((a, b));
        }
        if let Some(value) = actor {
            match change {
                Change::Enemy(name) => r.enemies[name].enemy_path = value,
                Change::Boss(id) => r.bosses[id] = value,
                Change::Party(id) => r.party[id] = value,
                Change::Slot(_) => {}
            }
            self.actors_changed = true;
        }
        if done || window.should_close() {
            self.change = None;
        }
    }

    fn install_page(&mut self, ui: &mut Ui) {
        let idle = self.job.is_none();
        heading(ui, "Seed");
        ui.horizontal(|ui| {
            ui.label("Name:");
            ui.strong(if self.seed.is_empty() { "no name yet, choose one on the first page" } else { &self.seed });
        });
        let count = self.edits.len();
        if count > 0 || self.actors_changed {
            ui.label("Includes the changes you made on the items page.");
        }

        heading(ui, "Game");
        ui.horizontal(|ui| {
            let text = self.paks.as_ref().map_or("Not found, choose the folder".into(), |p| show(p));
            if ui.button("Choose folder...").clicked() {
                self.pick_paks();
            }
            ComboBox::from_id_salt("game").selected_text(text).width(ui.available_width() - 10.0).truncate().show_ui(ui, |ui| {
                for game in &self.games {
                    ui.selectable_value(&mut self.paks, Some(game.clone()), show(game));
                }
            });
        });
        let paks = self.paks.clone();
        let (has_mod, installed) = paks.as_ref().map_or((false, None), |p| (install::has_mod(p), install::installed_seed(p)));
        if paks.is_some() {
            ui.horizontal(|ui| {
                ui.label("Garden of Assemblage mod:");
                if has_mod { ui.colored_label(GOOD, "installed") } else { ui.colored_label(WARN, "not installed, it'll be downloaded with your seed") }
            });
            ui.horizontal(|ui| {
                ui.label("Installed seed:");
                ui.label(installed.as_deref().unwrap_or("none"));
            });
        }

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let ready = idle && !self.seed.is_empty();
            let install = Button::new(RichText::new("Install seed").size(18.0).strong()).min_size([180.0, 40.0].into());
            if ui.add_enabled(ready && paks.is_some(), install).clicked()
                && let Some(paks) = paks.clone()
            {
                if has_mod || installed.is_some() {
                    self.generate(ui.ctx(), Target::Game { paks, back_up: false, install_mod: !has_mod });
                } else {
                    let saves = install::find_saves(&paks);
                    self.saves_are_safe = false;
                    self.confirm_install = Some((paks, saves));
                }
            }
            let save = Button::new("Save seed to a folder...").min_size([180.0, 40.0].into());
            if ui.add_enabled(ready, save).on_hover_text("For playing on another computer, or installing it yourself.").clicked()
                && let Some(folder) = rfd::FileDialog::new().pick_folder()
            {
                self.generate(ui.ctx(), Target::Folder(folder));
            }
        });
        ui.add_space(14.0);
        if let Some(paks) = paks {
            ui.horizontal(|ui| {
                if ui.add_enabled(idle && has_mod, Button::new("Download the mod again")).clicked() {
                    self.start(ui.ctx(), "Downloading the mod...", move || install::install_mod(&paks).map(|_| "The mod is up to date.".into()));
                }
                if ui.add_enabled(idle && (has_mod || installed.is_some()), Button::new("Remove the randomizer")).clicked() {
                    self.confirm_remove = true;
                }
            });
        }
        ui.add_space(10.0);
        ui.weak("Close the game before installing. Only one seed is active at a time, older ones are renamed so the game skips them.");
    }

    fn confirm_windows(&mut self, ctx: &egui::Context) {
        if let Some((paks, saves)) = self.confirm_install.clone() {
            let mut go = false;
            let window = Modal::new(egui::Id::unique("confirm-install")).show(ctx, |ui| {
                ui.set_width(560.0);
                heading(ui, "Your saves stop working with this mod");
                ui.label("The randomizer changes data the game checks its saves against, so the game treats the saves you have as corrupted and can overwrite them.");
                ui.add_space(6.0);
                if saves.is_empty() {
                    ui.colored_label(WARN, "I couldn't find your saves, so they can't be backed up for you. Back them up yourself first.");
                    ui.checkbox(&mut self.saves_are_safe, "My saves are backed up, or I don't need them");
                } else {
                    ui.label("These get backed up first:");
                    for save in &saves {
                        ui.monospace(show(save));
                    }
                    ui.weak(format!("They go to {}.", show(&data_dir().join("save-backups"))));
                    ui.weak("Steam can also sync the changed saves to the cloud, so turn off Steam Cloud for the game if you want to keep those.");
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    go = ui.add_enabled(self.saves_are_safe || !saves.is_empty(), Button::new(if saves.is_empty() { "Install" } else { "Back up and install" })).clicked();
                    if ui.button("Cancel").clicked() {
                        ui.close();
                    }
                });
            });
            if go || window.should_close() {
                self.confirm_install = None;
            }
            if go {
                self.generate(ctx, Target::Game { back_up: !saves.is_empty(), install_mod: true, paks });
            }
        }
        if self.confirm_remove {
            let mut go = false;
            let window = Modal::new(egui::Id::unique("confirm-remove")).show(ctx, |ui| {
                ui.set_width(460.0);
                heading(ui, "Remove the randomizer?");
                ui.label("This deletes the mod and all of its seeds and spoiler logs from the ~mods folder. Other mods and your saves stay.");
                ui.label("To get your old saves back, copy them from the backup:");
                ui.monospace(show(&data_dir().join("save-backups")));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    go = ui.button("Remove").clicked();
                    if ui.button("Cancel").clicked() {
                        ui.close();
                    }
                });
            });
            if go && let Some(paks) = &self.paks {
                self.message = Some(install::uninstall(paks).map(|n| format!("Removed {n} files.")).map_err(|e| format!("{e:#}")));
            }
            if go || window.should_close() {
                self.confirm_remove = false;
            }
        }
    }

    fn about_page(&mut self, ui: &mut Ui) {
        heading(ui, &format!("Kingdom Hearts 3 Randomizer {}", env!("CARGO_PKG_VERSION")));
        ui.label("Made by WaterKH and CriticPerfect, with help from a lot of people in the community.");
        ui.add_space(6.0);
        for (name, url) in [
            ("This client on GitHub", "https://github.com/Zexyen/KH3RandomizerClient"),
            ("Garden of Assemblage mod on GitHub", "https://github.com/Water-and-Critic/KH3-Rando-GoA"),
            ("Community Discord", "https://discord.gg/qf42CZfVBr"),
        ] {
            ui.hyperlink_to(name, url);
        }
    }
}

/// Lists items by name, and returns the id of the one that's clicked.
fn item_search(ui: &mut Ui, search: &mut String, show: impl Fn(&str) -> bool) -> Option<String> {
    ui.add_space(8.0);
    ui.add(TextEdit::singleline(search).hint_text("Search for an item to add").desired_width(320.0));
    let text = search.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    let mut found: Vec<&String> = each(&DEFAULTS)
        .filter(|(c, _, _, v)| !c.is_stat() && show(v) && names::value(v).to_lowercase().contains(&text) && !names::value(v).contains("ETres"))
        .map(|(_, _, _, v)| v)
        .collect();
    found.sort_by_key(|v| names::value(v));
    found.dedup();
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for id in found.iter().take(40) {
            if ui.button(format!("{}  +", names::value(id))).clicked() {
                picked = Some(id.to_string());
            }
        }
    });
    if found.is_empty() {
        ui.weak("Nothing found.");
    }
    picked
}

fn item_name(id: &str) -> &str {
    match names::value(id) {
        "" => "None",
        name => name,
    }
}

/// Something like "Small Chest 3" or "Level 12", with the slot when there's more than one.
fn place_name(cat: Cat, sub: &str, name: &str) -> String {
    let place = match cat {
        Cat::LevelUp | Cat::LevelUpStat => format!("Level {sub}"),
        Cat::LuckyMark => format!("{sub} Lucky Emblems"),
        _ => names::key(sub),
    };
    let slot = match name {
        "TypeA" | "Treasure" | "RandomizedItem" | "Reward" | "Ability" => return place,
        "TypeB" => "Vitality".into(),
        "TypeC" => "Balance".into(),
        "HaveAbility" => "learned ability".into(),
        "CritHaveAbility" => "learned ability (Critical)".into(),
        n => n.replace("Sora_", "").replace("CritEquip", "Critical ").replace("Equip", "").replace("AttrResist", "Resist "),
    };
    format!("{place}, {slot}")
}

/// The mod's helper rows aren't real places. The other two level up routes follow the first one, except in old seeds.
fn editable(cat: Cat, sub: &str, name: &str, legacy: bool) -> bool {
    cat != Cat::EXP && !sub.contains("GIVESORA") && (legacy || (name != "TypeB" && name != "TypeC"))
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.refresh();
        if let Some((_, job)) = &self.job {
            match job.try_recv() {
                Ok(done) => {
                    self.message = Some(done.map_err(|e| format!("{e:#}")));
                    self.job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.message = Some(Err("Something went wrong and it stopped halfway, try again.".into()));
                    self.job = None;
                }
                Err(_) => {}
            }
        }

        egui::Panel::left("pages").resizable(false).exact_size(190.0).show(ui, |ui| {
            ui.add_space(12.0);
            ui.add(egui::Image::new(&self.logo).max_width(170.0).alt_text("Kingdom Hearts 3 Randomizer"));
            ui.add_space(12.0);
            for (page, name) in PAGES {
                if ui.add_sized([174.0, 32.0], Button::selectable(self.page == page, RichText::new(name).size(15.0))).clicked() {
                    self.page = page;
                }
            }
            self.update_offer(ui);
        });
        if self.job.is_some() || self.message.is_some() {
            egui::Panel::bottom("status").show(ui, |ui| {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if let Some((label, _)) = &self.job {
                        ui.spinner();
                        ui.label(*label);
                    }
                    let mut close = false;
                    if let Some(message) = &self.message {
                        close = ui.small_button("×").on_hover_text("Close").clicked();
                        match message {
                            Ok(text) => ui.colored_label(GOOD, text),
                            Err(text) => ui.colored_label(BAD, text),
                        };
                    }
                    if close {
                        self.message = None;
                    }
                });
                ui.add_space(6.0);
            });
        }
        egui::CentralPanel::default().show(ui, |ui| match self.page {
            // this page scrolls its own list
            Page::Items => self.items_page(ui),
            page => {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match page {
                    Page::Pools => self.pools_page(ui),
                    Page::QoL => self.qol_page(ui),
                    Page::Hints => self.hints_page(ui),
                    Page::Clear => self.clear_page(ui),
                    Page::Install => self.install_page(ui),
                    _ => self.about_page(ui),
                });
            }
        });
        self.change_window(&ctx);
        self.confirm_windows(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Ok(preset) = serde_json::to_string(&self.preset) {
            storage.set_string("preset", preset);
        }
        if let Some(paks) = &self.paks {
            storage.set_string("paks", paks.display().to_string());
        }
    }
}
