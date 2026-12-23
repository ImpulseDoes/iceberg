use crate::home::{home, store};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::Path};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub memory: u64,
    pub window: String,
    pub after: String,
    pub minecraft: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            memory: 4096.min(ram() / 2),
            window: "854 × 480".into(),
            after: "Keep Iceberg open".into(),
            minecraft: true,
        }
    }
}

#[cfg(windows)]
fn ram() -> u64 {

    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };

    unsafe { GlobalMemoryStatusEx(&mut status) };

    match status.ullTotalPhys.div_ceil(1 << 30) {
        0 => 8192,
        gigabytes => gigabytes * 1024,
    }
}

#[cfg(not(windows))]
fn ram() -> u64 {
    8192
}

pub fn read(home: &Path) -> Settings {

    let text = fs::read_to_string(home.join("settings.json")).unwrap_or_default();

    serde_json::from_str(&text).unwrap_or_default()
}

#[tauri::command]
pub fn settings(app: tauri::AppHandle) -> Result<Value, String> {

    let home = home(&app)?;

    Ok(json!({ "values": read(&home), "ram": ram(), "folder": home }))
}

#[tauri::command]
pub fn save_settings(app: tauri::AppHandle, values: Settings) -> Result<(), String> {

    let text = serde_json::to_string_pretty(&values).map_err(|e| e.to_string())?;

    store(&home(&app)?.join("settings.json"), &text)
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