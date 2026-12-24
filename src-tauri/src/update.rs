use crate::launch;
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

type Ready = Option<(Update, Vec<u8>)>;

#[derive(Default)]
pub struct Waiting(Mutex<Ready>);

impl Waiting {
    fn version(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(update, _)| update.version.clone())
    }
}

#[tauri::command]
pub async fn find_update(app: AppHandle, waiting: State<'_, Waiting>) -> Result<Option<String>, String> {

    if cfg!(debug_assertions) {
        return Ok(None);
    }

    let lost = |e: Error| format!("Could not check for updates: {e}");

    let update = match app.updater().map_err(lost)?.check().await {
        Ok(Some(update)) => update,
        Ok(None) | Err(Error::ReleaseNotFound) => return Ok(waiting.version()),
        Err(e) => return waiting.version().map(Some).ok_or_else(|| lost(e)),
    };

    if waiting.version().as_ref() != Some(&update.version) {

        let bytes = update.download(|_, _| {}, || {}).await.map_err(|e| format!("Could not download Iceberg {}: {e}", update.version))?;

        *waiting.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((update, bytes));
    }

    Ok(waiting.version())
}

#[tauri::command]
pub async fn install_update(app: AppHandle, waiting: State<'_, Waiting>) -> Result<(), String> {

    if launch::busy() {
        return Err("Close the game before you update Iceberg.".into());
    }

    let (update, bytes) = waiting.0.lock().unwrap_or_else(|e| e.into_inner()).take().ok_or("There is no update to install.")?;

    if let Err(e) = update.install(&bytes) {

        *waiting.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((update, bytes));

        return Err(format!("Could not install the update: {e}"));
    }

    app.restart()
}