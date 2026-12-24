use crate::home::store;
use serde_json::{json, Map, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

pub const ICE: &str = "config/ice";

const STATE: &str = "share.json";
const WAYPOINTS: &str = "waypoints";
const OWN: [&str; 6] = ["version", "resourcePacks", "incompatibleResourcePacks", "lastServer", "startedCleanly", "preferredGraphicsBackend"];
const FLAT: &str = "2018-07-18";
const SAVED: &str = "key_key.attack";
const PEOPLE: [&str; 2] = ["key_key.socialInteractions", "key_key.otherPlayers"];
const PRESET: &str = "graphicsPreset";
const PRESET_SETS: [&str; 18] = [
    "ao", "biomeBlendRadius", "cloudRange", "cutoutLeaves", "entityDistanceScaling", "entityShadows", "improvedFog", "improvedTransparency", "maxAnisotropyBit",
    "menuBackgroundBlurriness", "mipmapLevels", "particles", "prioritizeChunkUpdates", "renderClouds", "renderDistance", "simulationDistance", "textureFiltering", "weatherRadius",
];

type Known = Map<String, Value>;

fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|l| l.split_once(':'))
}

fn played(text: &str) -> bool {
    lines(text).any(|(key, _)| key == SAVED)
}

fn translate<'a>(from: &HashMap<&'a str, &'a str>) -> HashMap<&'a str, &'a str> {

    let mut out = HashMap::new();
    let text = |key: &str| from.get(key).map(|v| v.trim_matches('"'));

    if let Some(preset) = text(PRESET) {

        let mode = match preset {
            "fast" => "0",
            "fancy" => "1",
            "fabulous" => "2",
            _ if text("improvedTransparency") == Some("true") => "2",
            _ if text("cutoutLeaves") == Some("false") => "0",
            _ => "1",
        };

        out.insert("graphicsMode", mode);
    } else if let Some(mode) = text("graphicsMode") {

        let pretty = if mode == "0" { "false" } else { "true" };

        out.insert(PRESET, "\"custom\"");
        out.insert("cutoutLeaves", pretty);
        out.insert("vignette", pretty);
        out.insert("weatherRadius", if mode == "0" { "5" } else { "10" });
        out.insert("improvedTransparency", if mode == "2" { "true" } else { "false" });
    }

    if let Some(toast) = text("musicToast") {
        out.insert("showNowPlayingToast", if toast == "pause_and_toast" { "true" } else { "false" });
    } else if let Some(toast) = text("showNowPlayingToast") {
        out.insert("musicToast", if toast == "true" { "\"pause_and_toast\"" } else { "\"never\"" });
    }

    for (old, new) in [(PEOPLE[0], PEOPLE[1]), (PEOPLE[1], PEOPLE[0])] {
        if let Some(key) = from.get(old).filter(|_| !from.contains_key(new)) {
            out.insert(new, key);
        }
    }

    out
}

fn merge(source: &str, target: &str, given: &Known) -> (String, Known) {

    let from: HashMap<_, _> = lines(source).collect();
    let mut offer = translate(&from);

    offer.extend(from);
    offer.retain(|key, _| !OWN.contains(key));

    if !played(target) {

        let version = lines(source).filter(|(key, _)| *key == "version");
        let text = version.chain(offer.iter().map(|(key, value)| (*key, *value))).map(|(key, value)| format!("{key}:{value}\n")).collect();

        return (text, offer.into_iter().map(|(key, value)| (key.into(), value.into())).collect());
    }

    let fresh = |key: &str| offer.get(key).filter(|value| given.get(key).and_then(Value::as_str) != Some(**value)).copied();
    let custom = fresh(PRESET).is_none() && PRESET_SETS.iter().any(|key| fresh(key).is_some());

    let text = lines(target).map(|(key, value)| {

        let value = if key == PRESET && custom { "\"custom\"" } else { fresh(key).unwrap_or(value) };

        format!("{key}:{value}\n")
    });

    (text.collect(), lines(target).filter_map(|(key, _)| Some((key.into(), (*offer.get(key)?).into()))).collect())
}

fn sync(given: Option<&Value>, source: &Value, own: &Value) -> Value {

    let Some(given) = given else { return source.clone() };

    if given == source {
        return own.clone();
    }

    let (Value::Object(theirs), Value::Object(ours)) = (source, own) else { return source.clone() };
    let mut out = ours.clone();

    for (key, value) in theirs {

        let old = given.get(key);

        if let Some(mine) = ours.get(key) {
            out.insert(key.clone(), sync(old, value, mine));
        } else if old != Some(value) {
            out.insert(key.clone(), value.clone());
        }
    }

    for key in given.as_object().into_iter().flat_map(Map::keys).filter(|k| !theirs.contains_key(*k)) {
        out.remove(key);
    }

    out.into()
}

struct Ice {
    order: Vec<String>,
    state: Value,
}

fn load(folder: &Path) -> Result<Ice, String> {

    let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap_or_default();
    let text = read("profiles.json");
    let saved: Value = if text.trim().is_empty() { json!({}) } else { serde_json::from_str(&text).map_err(|e| format!("{} is damaged: {e}", folder.join("profiles.json").display()))? };
    let choices: Known = read("ice.properties").lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
    let loved: Known = read("favorites.txt").lines().filter(|l| !l.trim().is_empty()).map(|l| (l.into(), true.into())).collect();

    let mut order: Vec<String> = Vec::new();
    let mut profiles = Map::new();

    for profile in saved["profiles"].as_array().into_iter().flatten() {

        let mut key = profile["name"].as_str().unwrap_or_default().to_owned();

        while profiles.contains_key(&key) {
            key.push('\0');
        }

        order.push(key.clone());
        profiles.insert(key, profile.clone());
    }

    let active = saved["active"].as_u64().and_then(|at| order.get(at as usize)).cloned();

    Ok(Ice { order, state: json!({ "version": saved["version"], "active": active, "choices": choices, "loved": loved, "profiles": profiles }) })
}

fn save(folder: &Path, order: &[String], state: &Value) -> Result<(), String> {

    let list = |key: &str| state[key].as_object().into_iter().flatten();
    let kept: Vec<_> = order.iter().filter(|key| state["profiles"].get(key.as_str()).is_some()).collect();

    fs::create_dir_all(folder).map_err(|e| e.to_string())?;

    if !kept.is_empty() {

        let active = kept.iter().position(|key| state["active"] == key.as_str()).unwrap_or(0);
        let profiles: Vec<_> = kept.iter().map(|key| &state["profiles"][key.as_str()]).collect();
        let file = json!({ "version": state["version"], "active": active, "profiles": profiles });

        store(&folder.join("profiles.json"), &serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?)?;
    }

    store(&folder.join("ice.properties"), &list("choices").map(|(k, v)| format!("{k}={}\n", v.as_str().unwrap_or_default())).collect::<String>())?;
    store(&folder.join("favorites.txt"), &list("loved").map(|(k, _)| k.as_str()).collect::<Vec<_>>().join("\n"))
}

fn blend(given: Option<&Value>, theirs: &Ice, ours: &Ice) -> Ice {

    let mut state = ours.state.clone();
    let mut order = ours.order.clone();
    let mut seen: HashSet<_> = order.iter().cloned().collect();

    for part in ["version", "active", "choices", "loved"] {
        state[part] = sync(given.map(|g| &g[part]), &theirs.state[part], &ours.state[part]);
    }

    let old = |key: &str| given.and_then(|g| g["profiles"].get(key));

    for key in &theirs.order {

        let profile = &theirs.state["profiles"][key.as_str()];

        match ours.state["profiles"].get(key) {
            Some(mine) => state["profiles"][key.as_str()] = sync(old(key), profile, mine),
            None if old(key) == Some(profile) => {}
            None => {

                state["profiles"][key.as_str()] = profile.clone();

                if seen.insert(key.clone()) {
                    order.push(key.clone());
                }
            }
        }
    }

    order.retain(|key| theirs.state["profiles"].get(key).is_some() || old(key).is_none() || old(key) != ours.state["profiles"].get(key));

    Ice { order, state }
}

fn seed(shared: &Path, own: &Path) -> Result<(), String> {

    if own.exists() {
        return Ok(());
    }

    let copy = || -> std::io::Result<()> {

        fs::create_dir_all(own)?;

        for entry in fs::read_dir(shared).into_iter().flatten().flatten().filter(|e| e.path().is_file()) {
            fs::copy(entry.path(), own.join(entry.file_name()))?;
        }

        Ok(())
    };

    copy().map_err(|e| format!("Could not copy the Ice settings: {e}"))
}

pub fn waypoints(homes: &[PathBuf], own: &Path) -> Result<(), String> {

    let changed = |file: &Path| file.metadata().and_then(|m| m.modified()).ok();
    let folder = own.join(WAYPOINTS);

    for entry in homes.iter().flat_map(|home| fs::read_dir(home.join(WAYPOINTS)).into_iter().flatten().flatten()) {

        let mine = folder.join(entry.file_name());

        if entry.path().extension().is_some_and(|e| e == "json") && changed(&entry.path()) > changed(&mine) {
            fs::create_dir_all(&folder).and_then(|_| fs::copy(entry.path(), &mine)).map_err(|e| format!("Could not copy the waypoints: {e}"))?;
        }
    }

    Ok(())
}

pub fn modern(root: &Path, game: &str) -> bool {

    let text = fs::read_to_string(root.join(format!("versions/{game}/{game}.json"))).unwrap_or_default();
    let version: Value = serde_json::from_str(&text).unwrap_or_default();

    version["releaseTime"].as_str().is_some_and(|t| t >= FLAT)
}

pub fn share(shared: &Path, source: &Path, folder: &Path, ice: Option<bool>) -> Result<(), String> {

    if ice.is_some() {
        seed(shared, &source.join(ICE))?;
    }

    if source == folder {
        return Ok(());
    }

    if ice.is_some() {
        seed(shared, &folder.join(ICE))?;
    }

    let id = source.file_name().unwrap_or_default().to_string_lossy();
    let file = folder.join("options.txt");
    let backup = folder.join("options.before-share.txt");
    let known = fs::read_to_string(folder.join(STATE)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|s| s["source"] == *id);
    let mut state = known.unwrap_or_else(|| json!({ "source": id }));

    let theirs = fs::read_to_string(source.join("options.txt")).unwrap_or_default();

    if played(&theirs) {

        let ours = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("Could not read {}: {e}", file.display())),
        };

        if played(&ours) && !backup.exists() {
            fs::copy(&file, &backup).map_err(|e| format!("Could not save {}: {e}", backup.display()))?;
        }

        let (text, given) = merge(&theirs, &ours, state["options"].as_object().unwrap_or(&Map::new()));

        store(&file, &text)?;
        state["options"] = given.into();
    }

    if ice == Some(true) {

        let theirs = load(&source.join(ICE))?;
        let Ice { order, state: next } = blend(state.get("ice"), &theirs, &load(&folder.join(ICE))?);

        save(&folder.join(ICE), &order, &next)?;
        state["ice"] = theirs.state;
    }

    store(&folder.join(STATE), &state.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "version:3955\ngraphicsMode:0\nshowNowPlayingToast:true\nrenderDistance:9\ntouchscreen:true\nresourcePacks:[\"a\"]\nkey_key.attack:key.mouse.left\nkey_key.socialInteractions:key.keyboard.h\n";
    const NEW: &str = "version:5141\ngraphicsPreset:\"custom\"\ncutoutLeaves:true\nimprovedTransparency:true\nvignette:true\nweatherRadius:7\nmusicToast:\"never\"\nrenderDistance:20\nresourcePacks:[\"b\"]\npreferredGraphicsBackend:\"vulkan\"\nimprovedFog:false\nkey_key.attack:key.mouse.right\nkey_key.otherPlayers:key.keyboard.j\n";

    fn first(source: &str, target: &str) -> String {
        merge(source, target, &Map::new()).0
    }

    fn temp(name: &str) -> PathBuf {

        let dir = std::env::temp_dir().join(format!("iceberg-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        fs::create_dir_all(&dir).unwrap();

        dir
    }

    fn put(file: PathBuf, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    #[test]
    fn translates_both_ways() {

        assert_eq!(first(OLD, NEW), "version:5141\ngraphicsPreset:\"custom\"\ncutoutLeaves:false\nimprovedTransparency:false\nvignette:false\nweatherRadius:5\nmusicToast:\"pause_and_toast\"\nrenderDistance:9\nresourcePacks:[\"b\"]\npreferredGraphicsBackend:\"vulkan\"\nimprovedFog:false\nkey_key.attack:key.mouse.left\nkey_key.otherPlayers:key.keyboard.h\n");
        assert_eq!(first(NEW, OLD), "version:3955\ngraphicsMode:2\nshowNowPlayingToast:false\nrenderDistance:20\ntouchscreen:true\nresourcePacks:[\"a\"]\nkey_key.attack:key.mouse.right\nkey_key.socialInteractions:key.keyboard.j\n");
        assert_eq!(first(&NEW.replace('\n', "\r\n"), NEW), NEW);
    }

    #[test]
    fn fills_a_version_that_never_ran() {

        for target in ["", "version:4671\nrenderDistance:12\n"] {

            let text = first(NEW, target);
            let all: HashMap<_, _> = lines(&text).collect();

            assert_eq!((all["version"], all["renderDistance"], all["graphicsMode"]), ("5141", "20", "2"));
            assert!(!all.contains_key("resourcePacks") && !all.contains_key("preferredGraphicsBackend"));
        }
    }

    #[test]
    fn passes_on_only_what_changed_at_the_source() {

        let (text, given) = merge(NEW, NEW, &Map::new());
        let mine = text.replace("renderDistance:20", "renderDistance:4").replace("key.mouse.right", "key.keyboard.z");

        assert_eq!(merge(NEW, &mine, &given).0, mine);

        let (text, given) = merge(&NEW.replace("renderDistance:20", "renderDistance:32"), &mine, &given);

        assert!(text.contains("renderDistance:32\n") && text.contains("key_key.attack:key.keyboard.z\n"));

        let zoom = format!("{NEW}key_Zoom:key.keyboard.c\n").replace("renderDistance:20", "renderDistance:32");
        let (same, given) = merge(&zoom, &text, &given);

        assert_eq!(same, text);
        assert!(merge(&zoom, &format!("{text}key_Zoom:key.keyboard.unknown\n"), &given).0.ends_with("key_Zoom:key.keyboard.c\n"));
    }

    #[test]
    fn leaves_a_preset_that_would_undo_the_change() {

        let given = merge(NEW, NEW, &Map::new()).1;
        let mine = NEW.replace("\"custom\"", "\"fancy\"");

        assert_eq!(merge(NEW, &mine, &given).0, mine);
        assert!(merge(&NEW.replace("renderDistance:20", "renderDistance:6"), &mine, &given).0.contains("graphicsPreset:\"custom\"\n"));
    }

    #[test]
    fn keeps_ice_changes_until_the_source_moves() {

        let dir = temp("share-ice");
        let (shared, a, b) = (dir.join("shared"), dir.join("a"), dir.join("b"));
        let file = |all: Value| json!({ "version": 1, "active": 0, "profiles": all }).to_string();
        let main = |zoom: u32, size: u32| json!({ "name": "Main", "mods": { "zoom": { "by": zoom }, "fps": { "size": size, "spot": [0.0, 1.0] } } });
        let read = || serde_json::from_str::<Value>(&fs::read_to_string(b.join(ICE).join("profiles.json")).unwrap()).unwrap();
        let go = || share(&shared, &a, &b, Some(true)).unwrap();

        put(shared.join("profiles.json"), &file(json!([main(1, 100)])));
        put(shared.join("ice.properties"), "menu=on\nsway=on\n");
        go();
        assert_eq!(read()["profiles"], json!([main(1, 100)]));

        put(b.join(ICE).join("profiles.json"), &json!({ "version": 1, "active": 1, "profiles": [main(5, 100), { "name": "Mine", "mods": {} }] }).to_string());
        put(b.join(ICE).join("ice.properties"), "menu=off\nsway=on\n");
        go();
        assert_eq!((read()["profiles"][0].clone(), read()["active"].clone()), (main(5, 100), json!(1)));

        put(a.join(ICE).join("profiles.json"), &file(json!([main(1, 200), { "name": "PvP", "mods": {} }])));
        put(a.join(ICE).join("ice.properties"), "menu=on\nsway=off\n");
        go();

        let names: Vec<_> = read()["profiles"].as_array().unwrap().iter().map(|p| p["name"].clone()).collect();

        assert_eq!(names, ["Main", "Mine", "PvP"]);
        assert_eq!((read()["profiles"][0].clone(), read()["active"].clone()), (main(5, 200), json!(1)));
        assert_eq!(fs::read_to_string(b.join(ICE).join("ice.properties")).unwrap(), "menu=off\nsway=off\n");

        put(a.join(ICE).join("profiles.json"), &file(json!([main(9, 200)])));
        share(&shared, &a, &b, Some(false)).unwrap();
        assert_eq!(read()["profiles"][0], main(5, 200));
        go();
        assert_eq!((read()["profiles"][0].clone(), read()["profiles"].as_array().unwrap().len()), (main(9, 200), 2));
        assert_eq!(serde_json::from_str::<Value>(&fs::read_to_string(shared.join("profiles.json")).unwrap()).unwrap()["profiles"], json!([main(1, 100)]));

        put(b.join(ICE).join("profiles.json"), "broken");
        assert!(share(&shared, &a, &b, Some(true)).is_err());
        assert_eq!(fs::read_to_string(b.join(ICE).join("profiles.json")).unwrap(), "broken");

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_a_backup_and_starts_over_with_a_new_source() {

        let dir = temp("share-files");
        let (shared, a, b, c) = (dir.join("shared"), dir.join("a"), dir.join("b"), dir.join("c"));
        let read = |name: &str| fs::read_to_string(b.join(name)).unwrap();

        put(b.join("options.txt"), OLD);
        put(a.join("options.txt"), "renderDistance:2\n");
        share(&shared, &a, &b, Some(true)).unwrap();
        assert_eq!(read("options.txt"), OLD);

        put(a.join("options.txt"), NEW);
        put(c.join("options.txt"), &NEW.replace("renderDistance:20", "renderDistance:3"));
        share(&shared, &a, &b, Some(true)).unwrap();
        assert!(read("options.txt").contains("renderDistance:20\n"));

        put(b.join("options.txt"), &read("options.txt").replace("renderDistance:20", "renderDistance:7"));
        share(&shared, &a, &b, Some(true)).unwrap();
        assert!(read("options.txt").contains("renderDistance:7\n"));

        share(&shared, &c, &b, Some(true)).unwrap();
        assert!(read("options.txt").contains("renderDistance:3\n"));
        assert_eq!(read("options.before-share.txt"), OLD);

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn brings_the_newest_waypoints() {

        let dir = temp("share-waypoints");
        let homes = ["a", "b"].map(|n| dir.join(n));
        let spot = |home: &str| dir.join(home).join("waypoints/server.json");

        put(spot("b"), "old");
        fs::File::options().write(true).open(spot("b")).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
        put(spot("a"), "new");

        waypoints(&homes, &homes[1]).unwrap();
        waypoints(&homes, &homes[0]).unwrap();
        assert_eq!((fs::read_to_string(spot("a")).unwrap(), fs::read_to_string(spot("b")).unwrap()), ("new".into(), "new".into()));

        fs::remove_dir_all(dir).unwrap();
    }
}