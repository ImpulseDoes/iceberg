use crate::launch::arguments;
use serde_json::Value;
use std::{collections::HashMap, fs, path::Path};

const ROOMY: u64 = 8192;
const HEAP: u64 = 3072;
const SIZES: [&str; 4] = ["-Xms", "-Xmx", "-XX:ErgoHeapSizeLimit", "-XX:MaxRAMPercentage"];
const PAUSELESS: [&str; 2] = ["-XX:+UseZGC", "-XX:+ZGenerational"];
pub const QUICK: [&str; 3] = ["-XX:+UseCompactObjectHeaders", "-XX:+UseG1GC", "-XX:MaxGCPauseMillis=20"];

pub fn flags(version: &Value, own: &[String], memory: u64, ram: u64) -> Vec<String> {

    let chosen = own.iter().any(|a| a.starts_with("-XX:+Use") && a.ends_with("GC"));
    let modern = version["javaVersion"]["majorVersion"].as_u64() >= Some(21);

    if chosen || !modern || ram <= ROOMY || memory < HEAP {
        return Vec::new();
    }

    let mojang = arguments(&version["arguments"]["default-user-jvm"], &[], &HashMap::new());
    let picked = if mojang.is_empty() { PAUSELESS.map(String::from).into() } else { mojang };

    ["-XX:+IgnoreUnrecognizedVMOptions".into()].into_iter().chain(picked.into_iter().filter(|a| !SIZES.iter().any(|s| a.starts_with(s)))).collect()
}

pub fn options(folder: &Path, ram: u64, modern: bool) -> Result<(), String> {

    let file = folder.join("options.txt");
    let distance = if ram > ROOMY { 12 } else { 8 };

    if file.exists() {
        return Ok(());
    }

    let own = if modern { "version:4671\ngraphicsPreset:\"custom\"\nsimulationDistance:8" } else { "useVbo:true" };
    let text = format!("{own}\nrenderDistance:{distance}\nmaxFps:260\nenableVsync:false\n");

    fs::write(&file, text).map_err(|e| format!("Could not save {}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picks_flags_that_fit() {

        let old = json!({ "javaVersion": { "majorVersion": 17 } });
        let now = json!({ "javaVersion": { "majorVersion": 21 } });
        let rule = |range: Value| json!([{ "action": "allow", "os": { "name": "windows", "versionRange": range } }]);
        let next = json!({ "javaVersion": { "majorVersion": 25 }, "arguments": { "default-user-jvm": [
            { "value": ["-Xms2G", "-Xmx4G", "-XX:MaxRAMPercentage=25", "-XX:+UseCompactObjectHeaders"] },
            { "rules": rule(json!({ "min": "10.0.17134" })), "value": ["-XX:+UseZGC"] },
            { "rules": rule(json!({ "max": "10.0.17134" })), "value": ["-XX:+UseG1GC"] },
        ] } });

        assert_eq!(flags(&now, &[], 4096, 16384)[1..], PAUSELESS);
        assert!(flags(&old, &[], 4096, 16384).is_empty() && flags(&now, &[], 2048, 16384).is_empty() && flags(&now, &[], 4096, 8192).is_empty());
        assert!(flags(&now, &["-XX:+UseG1GC".into()], 4096, 16384).is_empty());
        assert_eq!(flags(&now, &["-XX:+UseStringDeduplication".into()], 4096, 16384).len(), 3);

        #[cfg(windows)]
        assert_eq!(flags(&next, &[], 4096, 16384)[1..], ["-XX:+UseCompactObjectHeaders", "-XX:+UseZGC"]);

        let quick = json!({ "javaVersion": { "majorVersion": 25 }, "arguments": { "default-user-jvm": QUICK } });

        assert_eq!(flags(&quick, &[], 4096, 16384)[1..], QUICK);
    }

    #[test]
    fn never_touches_the_players_options() {

        let dir = std::env::temp_dir().join(format!("iceberg-test-{}-options", std::process::id()));
        let file = dir.join("options.txt");
        let _ = fs::remove_dir_all(&dir);

        fs::create_dir_all(&dir).unwrap();
        options(&dir, 8192, true).unwrap();
        assert!(fs::read_to_string(&file).unwrap().contains("renderDistance:8\n"));

        fs::write(&file, "mine").unwrap();
        options(&dir, 16384, true).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "mine");

        fs::remove_file(&file).unwrap();
        options(&dir, 16384, false).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "useVbo:true\nrenderDistance:12\nmaxFps:260\nenableVsync:false\n");

        fs::remove_dir_all(dir).unwrap();
    }
}