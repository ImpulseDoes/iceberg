use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::Manager;

const NAMES: [&str; 2] = [".iceberg", ".iceberg-client"];
const MARK: &str = "iceberg.json";
const ID: &str = "dev.iceberg.client";

static GATE: Mutex<()> = Mutex::new(());

pub fn home(app: &tauri::AppHandle) -> Result<PathBuf, String> {

    let base = app.path().data_dir().map_err(|e| e.to_string())?;
    let _gate = GATE.lock().unwrap_or_else(|e| e.into_inner());

    claim(&base)
}

pub fn official(app: &tauri::AppHandle) -> Result<PathBuf, String> {

    if cfg!(target_os = "windows") {
        app.path().data_dir().map(|d| d.join(".minecraft"))
    } else if cfg!(target_os = "macos") {
        app.path().data_dir().map(|d| d.join("minecraft"))
    } else {
        app.path().home_dir().map(|d| d.join(".minecraft"))
    }
    .map_err(|e| e.to_string())
}

fn claim(base: &Path) -> Result<PathBuf, String> {

    let dirs = NAMES.map(|name| base.join(name));

    let Some(dir) = dirs.iter().find(|d| ours(d)).or_else(|| dirs.iter().find(|d| free(d))) else {
        return Err("The .iceberg and .iceberg-client folders in AppData both belong to another program.".into());
    };

    let make = || -> std::io::Result<()> {

        fs::create_dir_all(dir)?;

        if !ours(dir) {
            fs::write(dir.join(MARK), json!({ "client": ID }).to_string())?;
        }

        fs::create_dir_all(dir.join("cache"))?;
        fs::create_dir_all(dir.join("versions"))
    };

    make().map_err(|e| format!("Could not create {}: {e}", dir.display()))?;

    Ok(dir.clone())
}

fn ours(dir: &Path) -> bool {

    let text = fs::read_to_string(dir.join(MARK)).unwrap_or_default();

    serde_json::from_str::<Value>(&text).is_ok_and(|v| v["client"] == ID)
}

fn free(dir: &Path) -> bool {

    match fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

pub fn store(file: &Path, text: &str) -> Result<(), String> {

    let draft = file.with_extension("tmp");

    fs::write(&draft, text).and_then(|_| fs::rename(&draft, file)).map_err(|e| format!("Could not save {}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(name: &str) -> PathBuf {

        let dir = std::env::temp_dir().join(format!("iceberg-test-{}-{name}", std::process::id()));

        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        dir
    }

    #[test]
    fn makes_and_keeps_its_folder() {

        let base = base("own");

        assert_eq!(claim(&base).unwrap(), base.join(".iceberg"));
        fs::write(base.join(".iceberg/settings.json"), "{}").unwrap();
        assert_eq!(claim(&base).unwrap(), base.join(".iceberg"));

        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn steps_aside_for_another_program() {

        let base = base("taken");

        fs::create_dir_all(base.join(".iceberg")).unwrap();
        fs::write(base.join(".iceberg/catalog.db"), "theirs").unwrap();
        assert_eq!(claim(&base).unwrap(), base.join(".iceberg-client"));
        assert_eq!(fs::read_dir(base.join(".iceberg")).unwrap().count(), 1);

        fs::remove_dir_all(base.join(".iceberg")).unwrap();
        assert_eq!(claim(&base).unwrap(), base.join(".iceberg-client"));

        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn never_touches_a_file_or_two_taken_folders() {

        let base = base("both");

        fs::write(base.join(".iceberg"), "a file").unwrap();
        fs::create_dir_all(base.join(".iceberg-client/theirs")).unwrap();
        assert!(claim(&base).is_err());
        assert_eq!(fs::read_to_string(base.join(".iceberg")).unwrap(), "a file");

        fs::remove_dir_all(base).unwrap();
    }
}