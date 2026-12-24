use crate::{
    home::{home, store},
    presence,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub memory: u64,
    pub window: String,
    pub after: String,
    pub java: String,
    pub args: String,
    pub loader: String,
    pub betas: bool,
    pub minecraft: bool,
    pub scale: String,
    pub blur: String,
    pub motion: bool,
    pub parallax: bool,
    pub classic: bool,
    pub discord: bool,
    pub share: String,
    pub ice: bool,
    pub updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            memory: 4096.min(ram() / 2),
            window: "854 × 480".into(),
            after: "Hide to tray".into(),
            java: String::new(),
            args: String::new(),
            loader: "Fabric".into(),
            betas: true,
            minecraft: true,
            scale: "100%".into(),
            blur: "Normal".into(),
            motion: true,
            parallax: true,
            classic: false,
            discord: true,
            share: String::new(),
            ice: true,
            updates: true,
        }
    }
}

#[cfg(windows)]
pub fn ram() -> u64 {

    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };

    unsafe { GlobalMemoryStatusEx(&mut status) };

    match status.ullTotalPhys.div_ceil(1 << 30) {
        0 => 8192,
        gigabytes => gigabytes * 1024,
    }
}

#[cfg(not(windows))]
pub fn ram() -> u64 {
    8192
}

pub fn read(home: &Path) -> Settings {

    let text = fs::read_to_string(home.join("settings.json")).unwrap_or_default();

    serde_json::from_str(&text).unwrap_or_default()
}

fn cached(home: &Path) -> Vec<PathBuf> {
    fs::read_dir(home.join("cache")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()
}

#[tauri::command]
pub fn settings(app: tauri::AppHandle) -> Result<Value, String> {

    let home = home(&app)?;
    let cache: u64 = cached(&home).iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();

    Ok(json!({ "values": read(&home), "defaults": Settings::default(), "ram": ram(), "folder": home, "cache": cache, "version": env!("CARGO_PKG_VERSION") }))
}

#[tauri::command]
pub fn save_settings(app: tauri::AppHandle, values: Settings) -> Result<(), String> {

    let text = serde_json::to_string_pretty(&values).map_err(|e| e.to_string())?;

    presence::enable(values.discord);

    store(&home(&app)?.join("settings.json"), &text)
}

#[tauri::command]
pub fn clear_cache(app: tauri::AppHandle) -> Result<(), String> {

    for file in cached(&home(&app)?) {
        fs::remove_file(&file).map_err(|e| format!("Could not clear the cache: {e}"))?;
    }

    Ok(())
}

#[tauri::command]
pub async fn choose_java(app: tauri::AppHandle, window: tauri::WebviewWindow) -> Option<String> {

    let dialog = app.dialog().file().set_parent(&window).set_title("Choose Java").add_filter("Java", &["exe"]);

    dialog.blocking_pick_file()?.into_path().ok()?.to_str().map(String::from)
}

#[tauri::command]
pub fn open_folder(app: tauri::AppHandle) -> Result<(), String> {
    tauri_plugin_opener::open_path(home(&app)?, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_gaps_with_defaults() {

        let partial: Settings = serde_json::from_str(r#"{ "memory": 6144, "old": 1 }"#).unwrap();

        assert_eq!(partial, Settings { memory: 6144, ..Default::default() });
        assert!(ram() >= 1024);
    }
}