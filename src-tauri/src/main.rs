#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod archive;
mod download;
mod home;
mod idle;
mod instances;
mod launch;
mod loaders;
mod optimise;
mod presence;
mod settings;
mod share;
mod stats;
mod textures;
mod tray;
mod tune;
mod update;

use home::home;
use serde::de::IgnoredAny;
use serde_json::{json, Value};
use std::{fs, path::Path, time::Duration};

const SOURCES: [(&str, &str); 6] = [
    ("manifest", "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"),
    ("notes", "https://launchercontent.mojang.com/v2/javaPatchNotes.json"),
    ("fabric", "https://meta.fabricmc.net/v2/versions/game"),
    ("quilt", "https://meta.quiltmc.org/v3/versions/game"),
    ("forge", "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json"),
    ("neoforge", "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge"),
];

fn read(dir: &Path, name: &str) -> Option<String> {

    fs::read_to_string(dir.join(format!("{name}.json"))).ok()
}

fn load(agent: &ureq::Agent, dir: &Path, name: &str, url: &str) -> Option<String> {

    let text = agent.get(url).call().ok()?.into_string().ok()?;

    serde_json::from_str::<IgnoredAny>(&text).ok()?;

    let _ = fs::write(dir.join(format!("{name}.json")), &text);

    Some(text)
}

fn pack(texts: &[Option<String>]) -> Value {

    let mut out = json!({});

    for ((name, _), text) in SOURCES.iter().zip(texts) {
        out[name] = text.as_deref().and_then(|t| serde_json::from_str(t).ok()).map_or(Value::Null, |v| slim(name, v));
    }

    out
}

fn slim(name: &str, value: Value) -> Value {

    let list = |key: &str, keep: &dyn Fn(&Value) -> Value| value[key].as_array().map(|all| all.iter().map(keep).collect::<Vec<_>>());

    match name {
        "manifest" => json!({
            "latest": value["latest"],
            "versions": list("versions", &|v| json!({ "id": v["id"], "type": v["type"], "releaseTime": v["releaseTime"] })),
        }),
        "notes" => json!({
            "entries": list("entries", &|e| json!({ "version": e["version"], "shortText": e["shortText"], "image": { "url": e["image"]["url"] } })),
        }),
        _ => value,
    }
}

#[tauri::command]
async fn catalog(app: tauri::AppHandle, fresh: bool) -> Result<Option<Value>, String> {

    let dir = home(&app)?.join("cache");

    tauri::async_runtime::spawn_blocking(move || {

        let known = SOURCES.map(|(name, _)| read(&dir, name));

        if !fresh {

            let out = pack(&known);

            if out["manifest"]["versions"].is_array() {
                return Ok(Some(out));
            }
        }

        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(12))
            .user_agent("iceberg-client/0.1")
            .build();

        let latest: Vec<_> = std::thread::scope(|s| {

            let jobs = SOURCES.map(|(name, url)| s.spawn({
                let (agent, dir) = (&agent, &dir);
                move || load(agent, dir, name, url)
            }));

            jobs.into_iter().zip(&known).map(|(job, old)| job.join().ok().flatten().or_else(|| old.clone())).collect()
        });

        if fresh && latest == known {
            return Ok(None);
        }

        let out = pack(&latest);

        if !out["manifest"]["versions"].is_array() {
            return Err("Could not reach Mojang's version list. Check your connection and try again.".into());
        }

        Ok(Some(out))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn installed(app: tauri::AppHandle) -> Result<Vec<Value>, String> {
    let ours = home(&app)?;
    let official = home::official(&app)?;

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

    let loader = if json["id"].as_str().is_some_and(|id| id.ends_with("-iceberg")) {
        "Iceberg"
    } else if has("org.quiltmc:quilt-loader") {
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

    let builder = tauri::Builder::default();

    #[cfg(not(debug_assertions))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| tray::front(app)));

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(account::Turn::default())
        .manage(update::Waiting::default())
        .setup(|app| {

            presence::start(home(app.handle()).is_ok_and(|home| settings::read(&home).discord));

            Ok(())
        })
        .on_window_event(idle::watch)
        .invoke_handler(tauri::generate_handler![
            catalog,
            installed,
            idle::rest,
            launch::launch,
            presence::presence,
            settings::settings,
            stats::stats, stats::textures,
            settings::save_settings,
            settings::clear_cache,
            settings::choose_java,
            settings::open_folder,
            instances::instances,
            instances::create_instance,
            instances::default_instance,
            instances::rename_instance,
            instances::duplicate_instance,
            instances::delete_instance,
            instances::open_instance,
            instances::add_content,
            instances::remove_content,
            instances::toggle_mod,
            instances::loose_mods,
            instances::adopt_mods,
            instances::delete_mod,
            account::account,
            account::sign_in,
            account::refresh_account,
            account::cancel_sign_in,
            account::sign_out,
            update::find_update,
            update::install_update,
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

        assert_eq!(seen(json!({ "id": "1.21.11-iceberg", "inheritsFrom": "1.21.11", "libraries": [{ "name": "net.fabricmc:fabric-loader:0.20.1" }] })), is("1.21.11", "Iceberg"));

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
    fn keeps_only_what_the_screens_use() {

        let texts = SOURCES.map(|(name, _)| match name {
            "manifest" => Some(json!({ "latest": { "release": "26.3" }, "versions": [{ "id": "26.3", "type": "release", "releaseTime": "2026-09-15", "url": "long" }] }).to_string()),
            "notes" => Some(json!({ "entries": [{ "version": "26.3", "shortText": "New", "image": { "url": "/a.png", "title": "A" }, "body": "long" }] }).to_string()),
            "quilt" => Some("broken".into()),
            "fabric" => Some(json!([{ "version": "26.3" }]).to_string()),
            _ => None,
        });

        let out = pack(&texts);

        assert_eq!(out["manifest"], json!({ "latest": { "release": "26.3" }, "versions": [{ "id": "26.3", "type": "release", "releaseTime": "2026-09-15" }] }));
        assert_eq!(out["notes"], json!({ "entries": [{ "version": "26.3", "shortText": "New", "image": { "url": "/a.png" } }] }));
        assert_eq!(out["fabric"], json!([{ "version": "26.3" }]));
        assert!(out["quilt"].is_null() && out["forge"].is_null());
        assert!(pack(&SOURCES.map(|_| None))["manifest"].is_null());
    }

    #[test]
    fn skips_broken_profiles() {
        assert_eq!(identify("not json"), None);
        assert_eq!(seen(json!({})), None);
    }
}