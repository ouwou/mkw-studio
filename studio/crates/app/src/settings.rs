//! What the studio remembers between runs.
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Folder of the extracted game: the one that holds `files` and `sys`.
    pub game: PathBuf,
    /// Track library, previews and projects.
    pub library: PathBuf,
    /// More places to look for tracks and packs.
    pub sources: Vec<PathBuf>,
    pub dolphin: PathBuf,
    pub play: crate::play::Options,
    /// Where finished packs go.
    pub output: PathBuf,
    pub dist: Option<PathBuf>,
    pub recent: Vec<PathBuf>,
    /// Finished mods whose cups were opened, newest first.
    pub mods: Vec<PathBuf>,
    pub light: bool,
    pub ui_scale: f32,
    pub volume: f32,
    pub look_speed: f32,
    pub invert_look: bool,
    /// In a live race the controller's triggers are gas and brake.
    pub triggers: bool,
    pub fly_speed: f32,
    pub autosave: bool,
    pub threads: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            game: PathBuf::new(),
            library: PathBuf::new(),
            sources: vec![],
            dolphin: PathBuf::new(),
            play: Default::default(),
            output: PathBuf::new(),
            dist: None,
            recent: vec![],
            mods: vec![],
            light: false,
            ui_scale: 1.,
            volume: 0.6,
            look_speed: 1.,
            invert_look: false,
            triggers: false,
            fly_speed: 6000.,
            autosave: true,
            threads: 6,
        }
    }
}
fn place() -> PathBuf {
    if let Ok(p) = std::env::var("MKW_STUDIO_SETTINGS") {
        return p.into();
    }
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("MKW Studio").join("settings.json")
}
pub fn crash_file() -> PathBuf { place().with_file_name("last problem.txt") }
impl Settings {
    pub fn load() -> Self {
        let mut s: Self = std::fs::read(place()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // first run: a game folder next to the studio needs no questions
        let near = std::env::current_exe().ok();
        for d in near.iter().flat_map(|p| p.ancestors()).skip(1).take(6) {
            if s.game.as_os_str().is_empty() && d.join("game/files/Race/Course").is_dir() {
                s.game = d.join("game");
            }
            if s.library.as_os_str().is_empty() && d.join("library").is_dir() {
                s.library = d.join("library");
            }
        }
        if s.library.as_os_str().is_empty() {
            s.library = s.game.parent().filter(|p| !p.as_os_str().is_empty()).map_or_else(|| crate::setup::home().join("Library"), |p| p.join("library"));
        }
        if s.output.as_os_str().is_empty() {
            s.output = s.library.with_file_name(if s.library.file_name().is_some_and(|n| n == "Library") { "Built" } else { "build" });
        }
        s
    }
    pub fn save(&self) -> Result<(), String> {
        let b = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        crate::vfs::write_safely(&place(), &b)
    }
    pub fn files(&self) -> PathBuf {
        self.game.join("files")
    }
    /// Where untouched copies of the game's courses may be.
    pub fn original_folders(&self) -> Vec<PathBuf> { vec![self.files().join("Race/Course"), self.game.with_file_name("backup")] }
    pub fn game_ok(&self) -> bool {
        // which version it is decides about the places in its code
        static SEEN: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None); if let Ok(mut s) = SEEN.lock() && s.as_ref() != Some(&self.game) { crate::play::look_region(&self.game); *s = Some(self.game.clone()); }
        self.files().join("Race/Course").is_dir()
    }
}
