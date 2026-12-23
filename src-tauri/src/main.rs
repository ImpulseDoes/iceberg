#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod home;
mod instances;
mod settings;

use home::home;
use serde_json::{json, Value};
use std::{fs, path::Path, time::Duration};
use tauri::Manager;

const SOURCES: [(&str, &str); 6] = [
    ("manifest", "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"),
    ("notes", "https://launchercontent.mojang.com/v2/javaPatchNotes.json"),
    ("fabric", "https://meta.fabricmc.net/v2/versions/game"),
    ("quilt", "https://meta.quiltmc.org/v3/versions/game"),
    ("forge", "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json"),
    ("neoforge", "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge"),
];

fn load(agent: &ureq::Agent, dir: &Path, name: &str, url: &str) -> Value {

    let file = dir.join(format!("{name}.json"));
    let fresh = agent.get(url).call().ok().and_then(|r| r.into_string().ok());

    if let Some(text) = fresh {

        if let Ok(value) = serde_json::from_str(&text) {
            
            let _ = fs::write(&file, &text);

            return value;
        }
    }

    fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

#[tauri::command]
async fn catalog(app: tauri::AppHandle) -> Result<Value, String> {

    let dir = home(&app)?.join("cache");

    tauri::async_runtime::spawn_blocking(move || {
    
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(12))
            .user_agent("iceberg-client/0.1")
            .build();
        let mut out = json!({});

        std::thread::scope(|s| {
            let jobs: Vec<_> = SOURCES
                .iter()
                .map(|(name, url)| (*name, s.spawn(|| load(&agent, &dir, name, url))))
                .collect();

            for (name, job) in jobs {
                out[name] = job.join().unwrap_or(Value::Null);
            }
        });

        if out["manifest"].is_null() {
            return Err("Could not reach Mojang's version list. Check your connection and try again.".into());
        }

        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn installed(app: tauri::AppHandle) -> Result<Vec<Value>, String> {
    let ours = home(&app)?;
    let official = if cfg!(target_os = "windows") {
        app.path().data_dir().map(|d| d.join(".minecraft"))
    } else if cfg!(target_os = "macos") {
        app.path().data_dir().map(|d| d.join("minecraft"))
    } else {
        app.path().home_dir().map(|d| d.join(".minecraft"))
    }
    .map_err(|e| e.to_string())?;

    tauri::async_runtime::spawn_blocking(move || {
        let mut found: Vec<Value> = Vec::new();
        let shared = settings::read(&ours).minecraft.then_some(official);

        for entry in [Some(ours), shared].into_iter().flatten().flat_map(|root| fs::read_dir(root.join("versions"))).flatten().flatten() {
            
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(text) = fs::read_to_string(entry.path().join(format!("{name}.json"))) else { continue };

            if let Some(install) = identify(&text) {
                if !found.contains(&install) {
                    found.push(install);
                }
            }
        }

        found
    })
    .await
    .map_err(|e| e.to_string())
}

/// For some reason quilt ships fabrics libraries and neoForge some of forges??? So those are checked frist
fn identify(profile: &str) -> Option<Value> {

    let json: Value = serde_json::from_str(profile).ok()?;
    let game = json["inheritsFrom"].as_str().or(json["id"].as_str())?;
    let libraries: Vec<&str> = json["libraries"].as_array().into_iter().flatten().filter_map(|l| l["name"].as_str()).collect();
    let has = |start: &str| libraries.iter().any(|l| l.starts_with(start));

    let loader = if has("org.quiltmc:quilt-loader") {
        "Quilt"
    } else if has("net.fabricmc:fabric-loader") {
        "Fabric"
    } else if has("net.neoforged") {
        "NeoForge"
    } else if has("net.minecraftforge") {
        "Forge"
    } else {
        "Vanilla"
    };

    Some(json!({ "game": game, "loader": loader }))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(account::Turn::default())
        .invoke_handler(tauri::generate_handler![
            catalog,
            installed,
            settings::settings,
            settings::save_settings,
            settings::open_folder,
            instances::instances,
            instances::create_instance,
            instances::add_content,
            instances::remove_content,
            account::account,
            account::sign_in,
            account::refresh_account,
            account::cancel_sign_in,
            account::sign_out,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Iceberg Client");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(profile: Value) -> Option<(String, String)> {
        let v = identify(&profile.to_string())?;
        Some((v["game"].as_str()?.into(), v["loader"].as_str()?.into()))
    }

    fn is(game: &str, loader: &str) -> Option<(String, String)> {
        Some((game.into(), loader.into()))
    }

    #[test]
    fn tells_loaders_apart() {
        assert_eq!(seen(json!({ "id": "26.3", "libraries": [{ "name": "com.mojang:brigadier:1.3" }] })), is("26.3", "Vanilla"));
        let fabric = json!({ "name": "net.fabricmc:intermediary:1.21.4" });
        assert_eq!(
            seen(json!({ "id": "fabric-loader-0.16.9-1.21.4", "inheritsFrom": "1.21.4", "libraries": [fabric, { "name": "net.fabricmc:fabric-loader:0.16.9" }] })),
            is("1.21.4", "Fabric")
        );

        assert_eq!(
            seen(json!({ "id": "quilt-loader-0.27.1-1.21.4", "inheritsFrom": "1.21.4", "libraries": [fabric, { "name": "org.quiltmc:quilt-loader:0.27.1" }] })),
            is("1.21.4", "Quilt")
        );

        assert_eq!(
            seen(json!({ "id": "neoforge-21.4.50", "inheritsFrom": "1.21.4", "libraries": [{ "name": "net.minecraftforge:srgutils:0.4.15" }, { "name": "net.neoforged.fancymodloader:loader:6.0.8" }] })),
            is("1.21.4", "NeoForge")
        );

        assert_eq!(
            seen(json!({ "id": "1.8.9-forge1.8.9-11.15.1.2318-1.8.9", "inheritsFrom": "1.8.9", "libraries": [{ "name": "net.minecraftforge:forge:1.8.9-11.15.1.2318-1.8.9" }] })),
            is("1.8.9", "Forge")
        );
    }

    #[test]
    fn skips_broken_profiles() {
        assert_eq!(identify("not json"), None);
        assert_eq!(seen(json!({})), None);
    }
}