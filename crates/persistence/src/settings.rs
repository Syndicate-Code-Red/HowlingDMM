use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::PathBuf,
};
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub variants: Vec<SavedBrush>,
    pub rules: BTreeMap<PathBuf, [bool; 4]>,
    pub sets: BTreeMap<String, Vec<String>>,
    pub language: Option<String>,
    pub recent: Vec<PathBuf>,
    pub pinned_rooms: Vec<String>,
    pub recent_rooms: Vec<String>,
    pub hidden_rooms: Vec<String>,
    pub pins: Vec<String>,
    pub favorites: Vec<String>,
    pub brushes: Vec<String>,
    pub grid: bool,
    pub uncapped: bool,
    pub widths: [f32; 2],
    pub swapped: bool,
    pub hidden: [bool; 2],
    pub maps: BTreeMap<PathBuf, MapView>,
    pub zone_icons: Option<bool>,
    pub area_outlines: Option<bool>,
    pub link_camera: bool,
    pub nudge: u8,
    pub pan_wheel: bool,
    pub legacy_controls: bool,
    pub shortcuts: BTreeMap<String, String>,
    pub groups: Vec<String>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MapView {
    pub layout: Option<Dock>,
    pub center: [f32; 2],
    pub zoom: f32,
    pub z: u32,
    pub bookmarks: Vec<[u32; 3]>,
    pub environment: Option<PathBuf>,
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub struct Dock {
    pub widths: [f32; 2],
    pub swapped: bool,
    pub hidden: [bool; 2],
}
#[derive(Clone, Serialize, Deserialize)]
pub struct SavedBrush {
    pub path: String,
    pub vars: Vec<(String, String)>,
}
pub fn home() -> io::Result<PathBuf> {
    let base = std::env::var_os("HOWLING_DATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .or_else(|| std::env::var_os("HOME"))
        .ok_or(io::ErrorKind::NotFound)?;
    Ok(PathBuf::from(base).join("HowlingDMM"))
}
impl Settings {
    pub fn read() -> io::Result<Self> {
        let p = home()?.join("settings-v1.json");
        if !p.exists() {
            return Ok(Self::default());
        }
        let bytes = fs::read(&p)?;
        serde_json::from_slice(&bytes).map_err(io::Error::other)
    }
    pub fn write(&self) -> io::Result<()> {
        let dir = home()?;
        fs::create_dir_all(&dir)?;
        let mut file = tempfile::NamedTempFile::new_in(&dir)?;
        file.write_all(&serde_json::to_vec_pretty(&self)?)?;
        file.as_file().sync_all()?;
        file.persist(dir.join("settings-v1.json"))
            .map_err(|e| e.error)?;
        Ok(())
    }
    pub fn visit(&mut self, path: PathBuf) {
        self.recent.retain(|p| p != &path);
        self.recent.insert(0, path);
        self.recent.truncate(12);
    }
}
