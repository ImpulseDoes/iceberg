use crate::{
    home::{home, store},
    instances::{self, Instance},
    textures::{self, Pack},
};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    sync::Mutex,
    time::UNIX_EPOCH,
};

const FILE: &str = "stats.json";
const DAY: u64 = 24 * 60 * 60;

static GATE: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Session {
    instance: String,
    name: String,
    game: String,
    loader: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<u64>,
    seconds: u64,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Count {
    total: u64,
    most: Option<String>,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Worlds {
    count: usize,
    distance: Count,
    mined: Count,
    killed: Count,
    crafted: Count,
    jumps: u64,
    deaths: u64,
}

#[derive(Serialize)]
pub struct Stats {
    sessions: Vec<Session>,
    worlds: Worlds,
    art: BTreeMap<&'static str, Vec<String>>,
}

fn clock(line: &[u8]) -> Option<u64> {

    let stamp = line.split(|b| *b == b']').next()?;
    let at = stamp.iter().rposition(|b| *b == b' ').unwrap_or(0) + 1;
    let time = std::str::from_utf8(stamp.get(at..at + 8)?).ok()?;
    let parts: Vec<u64> = time.split(':').map(|n| n.parse().ok()).collect::<Option<_>>()?;

    match parts[..] {
        [h, m, s] if line[0] == b'[' && h < 24 && m < 60 && s < 60 => Some(h * 3600 + m * 60 + s),
        _ => None,
    }
}

fn span(log: impl Read, known: &dyn Fn(u64) -> bool) -> Option<(u64, u64)> {

    let mut log = BufReader::new(log);
    let mut line = Vec::new();
    let mut found: Option<(u64, u64, u64)> = None;

    while log.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {

        if let Some(now) = clock(&line) {

            found = match found {
                None if known(now) => return None,
                None => Some((now, now, 0)),
                Some((first, last, days)) if last > now + DAY / 2 => Some((first, now, days + 1)),
                Some((first, last, days)) => Some((first, now.max(last), days)),
            };
        }

        line.clear();
    }

    found.map(|(first, last, days)| (first, days * DAY + last - first))
}

fn day(name: &str) -> Option<&str> {

    let (date, number) = name.strip_suffix(".log.gz")?.split_at_checked(10)?;
    let shaped = date.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });

    (shaped && number.starts_with('-')).then_some(date)
}

fn session(instance: &Instance) -> Session {
    Session { instance: instance.id.clone(), name: instance.name.clone(), game: instance.game.clone(), loader: instance.loader.clone(), start: None, end: None, seconds: 0 }
}

fn finished(folder: &Path, instance: &Instance, known: &HashSet<(String, String)>) -> Vec<Session> {

    let mut out = Vec::new();

    for entry in fs::read_dir(folder.join("logs")).into_iter().flatten().flatten() {

        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(date) = day(&name) else { continue };
        let Ok(log) = fs::File::open(entry.path()) else { continue };

        let at = |t: u64| format!("{date}T{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60);

        if let Some((first, seconds)) = span(GzDecoder::new(log), &|t| known.contains(&(instance.id.clone(), at(t)))) {
            out.push(Session { start: Some(at(first)), seconds, ..session(instance) });
        }
    }

    out
}

fn latest(folder: &Path, instance: &Instance) -> Option<Session> {

    let log = fs::File::open(folder.join("logs").join("latest.log")).ok()?;
    let end = log.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
    let (_, seconds) = span(log, &|_| false)?;

    Some(Session { end: Some(end), seconds, ..session(instance) })
}

fn load(file: &Path) -> Result<Vec<Session>, String> {

    let Ok(text) = fs::read_to_string(file) else { return Ok(Vec::new()) };

    serde_json::from_str(&text).or_else(|_| {
        fs::rename(file, file.with_extension("damaged.json")).map(|_| Vec::new()).map_err(|e| format!("{} is damaged: {e}", file.display()))
    })
}

pub fn sync(root: &Path) -> Result<Vec<Session>, String> {

    let _gate = GATE.lock().unwrap_or_else(|e| e.into_inner());

    let file = root.join(FILE);
    let instances = root.join("instances");
    let mut sessions = load(&file)?;
    let before = sessions.len();
    let known: HashSet<_> = sessions.iter().filter_map(|s| Some((s.instance.clone(), s.start.clone()?))).collect();

    for instance in instances::list(&instances) {
        sessions.extend(finished(&instances.join(&instance.id), &instance, &known));
    }

    if sessions.len() > before {

        sessions.sort_by(|a, b| a.start.cmp(&b.start));
        store(&file, &serde_json::to_string(&sessions).map_err(|e| e.to_string())?)?;
    }

    Ok(sessions)
}

fn saved(folder: &Path) -> Vec<Value> {

    let files = |dir: PathBuf| fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());

    files(folder.join("saves"))
        .filter_map(|world| {

            files(world.join("stats"))
                .chain(files(world.join("players").join("stats")))
                .filter_map(|f| serde_json::from_str::<Value>(&fs::read_to_string(f).ok()?).ok())
                .max_by_key(|v| v["stats"]["minecraft:custom"]["minecraft:play_time"].as_u64())
        })
        .collect()
}

fn count(all: BTreeMap<String, u64>) -> Count {

    let total = all.values().sum();
    let most = all.into_iter().max_by_key(|(_, n)| *n).filter(|(_, n)| *n > 0).map(|(name, _)| name);

    Count { total, most }
}

fn worlds(saves: &[Value]) -> Worlds {

    let gather = |kind: &str, wanted: &dyn Fn(&str) -> bool| {

        let mut out = BTreeMap::new();

        for (name, n) in saves.iter().filter_map(|s| s["stats"][kind].as_object()).flatten() {
            if wanted(name) {
                *out.entry(name.clone()).or_default() += n.as_u64().unwrap_or(0);
            }
        }

        out
    };

    let custom = |name: &str| gather("minecraft:custom", &|n| n == name).into_values().sum();
    let killed = count(gather("minecraft:killed", &|_| true));

    Worlds {
        count: saves.len(),
        distance: count(gather("minecraft:custom", &|n| n.ends_with("_one_cm") && n != "minecraft:fall_one_cm")),
        mined: count(gather("minecraft:mined", &|_| true)),
        killed: Count { total: custom("minecraft:mob_kills"), ..killed },
        crafted: count(gather("minecraft:crafted", &|_| true)),
        jumps: custom("minecraft:jump"),
        deaths: custom("minecraft:deaths"),
    }
}

fn ride(way: &str) -> &'static str {

    match way.trim_start_matches("minecraft:").trim_end_matches("_one_cm") {
        "fly" => "feather",
        "aviate" => "elytra",
        "boat" => "oak_boat",
        "minecart" => "minecart",
        "horse" => "saddle",
        "climb" => "ladder",
        "swim" | "walk_on_water" | "walk_under_water" => "turtle_helmet",
        _ => "diamond_boots",
    }
}

fn art(root: &Path, worlds: &Worlds) -> BTreeMap<&'static str, Vec<String>> {

    let Some(mut pack) = Pack::newest(root) else { return BTreeMap::new() };

    let most = |c: &Count| c.most.clone().unwrap_or_default();

    [
        ("distance", pack.item(ride(&most(&worlds.distance)))),
        ("mined", pack.block(&most(&worlds.mined)).or_else(|| pack.item("iron_pickaxe"))),
        ("killed", pack.egg(&most(&worlds.killed)).or_else(|| pack.item("iron_sword"))),
        ("crafted", pack.item(&most(&worlds.crafted)).or_else(|| pack.block("crafting_table"))),
        ("jumps", pack.item("rabbit_foot")),
        ("deaths", pack.item(if worlds.deaths > 0 { "bone" } else { "totem_of_undying" })),
    ]
    .into_iter()
    .filter_map(|(name, faces)| Some((name, faces?)))
    .collect()
}

fn collect(root: &Path) -> Result<Stats, String> {

    let instances = root.join("instances");
    let mut sessions = sync(root)?;
    let mut saves = Vec::new();

    for instance in instances::list(&instances) {

        let folder = instances.join(&instance.id);

        sessions.extend(latest(&folder, &instance));
        saves.extend(saved(&folder));
    }

    let mut seen = HashSet::new();

    saves.retain(|s| seen.insert(s.to_string()));

    let worlds = worlds(&saves);

    Ok(Stats { sessions, art: art(root, &worlds), worlds })
}

#[tauri::command]
pub async fn stats(app: tauri::AppHandle) -> Result<Stats, String> {

    let root = home(&app)?;

    tauri::async_runtime::spawn_blocking(move || collect(&root)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn textures(app: tauri::AppHandle, names: Vec<String>) -> Result<BTreeMap<String, String>, String> {

    let root = home(&app)?;

    tauri::async_runtime::spawn_blocking(move || textures::gather(&root, names)).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_clock_of_every_loader() {

        let at = 20 * 3600 + 28 * 60 + 49;

        assert_eq!(clock(b"[20:28:49] [main/INFO]: Loading"), Some(at));
        assert_eq!(clock("[24pa\u{17a}2026 20:28:49.180] [main/INFO] [a/]: 10:00:00".as_bytes()), Some(at));
        assert!([&b"\tat java.base"[..], b"[main 20:28", b"", b"[25:00:00]"].iter().all(|l| clock(l).is_none()));
    }
    use flate2::{write::GzEncoder, Compression};
    use serde_json::json;
    use std::io::Write;

    fn pack(file: PathBuf, text: &str) {

        let mut out = GzEncoder::new(fs::File::create(file).unwrap(), Compression::fast());

        out.write_all(text.as_bytes()).unwrap();
        out.finish().unwrap();
    }

    #[test]
    fn measures_a_log() {

        let time = |text: &str| span(text.as_bytes(), &|_| false);

        assert_eq!(time("noise\n[10:00:00] [main/INFO]: a\n\tat x\n[10:01:30] [main/INFO]: b\n"), Some((36000, 90)));
        assert_eq!(time("[23:59:30] a\n[00:00:30] b\n"), Some((86370, 60)));
        assert_eq!(time("[10:00:05] a\n[10:00:04] b\n"), Some((36005, 0)));
        assert_eq!((time("nothing"), time("[99:00:00] a"), span("[10:00:00] a".as_bytes(), &|t| t == 36000)), (None, None, None));
        assert_eq!((day("2026-12-24-3.log.gz"), day("latest.log"), day("debug-1.log.gz"), day("2026-12-24.log.gz")), (Some("2026-12-24"), None, None, None));
    }

    #[test]
    fn remembers_what_the_logs_forget() {

        let root = std::env::temp_dir().join(format!("iceberg-test-{}-stats", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folder = root.join("instances/main");
        let logs = folder.join("logs");

        fs::create_dir_all(&logs).unwrap();
        fs::write(folder.join("instance.json"), json!({ "name": "Main", "game": "26.4.1", "loader": "Iceberg" }).to_string()).unwrap();
        pack(logs.join("2026-12-24-1.log.gz"), "[10:00:00] a\n[10:10:00] b\n");
        fs::write(logs.join("latest.log"), "[12:00:00] a\n[12:00:20] b\n").unwrap();

        let all = collect(&root).unwrap().sessions;

        assert_eq!((all.len(), all[0].start.as_deref(), all[0].seconds, all[1].seconds), (2, Some("2026-12-24T10:00:00"), 600, 20));
        assert!(all[1].end.is_some());

        fs::rename(logs.join("2026-12-24-1.log.gz"), logs.join("2026-12-24-2.log.gz")).unwrap();
        assert_eq!(sync(&root).unwrap().len(), 1);

        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(sync(&root).unwrap()[0].name, "Main");

        fs::write(root.join(FILE), "broken").unwrap();
        assert!(sync(&root).unwrap().is_empty() && root.join("stats.damaged.json").exists());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn adds_up_the_worlds() {

        let world = |n: u64| json!({ "stats": {
            "minecraft:custom": { "minecraft:walk_one_cm": 100, "minecraft:fly_one_cm": n, "minecraft:fall_one_cm": 9000, "minecraft:mob_kills": 3, "minecraft:jump": 2, "minecraft:deaths": 1 },
            "minecraft:mined": { "minecraft:stone": n, "minecraft:dirt": 5 },
            "minecraft:killed": { "minecraft:spider": 2, "minecraft:cow": 1 },
        } });
        let all = worlds(&[world(10), world(500)]);

        assert_eq!((all.count, all.jumps, all.deaths, all.crafted), (2, 4, 2, Count::default()));
        assert_eq!(all.distance, Count { total: 710, most: Some("minecraft:fly_one_cm".into()) });
        assert_eq!(all.mined, Count { total: 520, most: Some("minecraft:stone".into()) });
        assert_eq!(all.killed, Count { total: 6, most: Some("minecraft:spider".into()) });
    }
}