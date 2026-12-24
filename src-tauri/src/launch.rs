use crate::{
    account::{self, Session},
    archive::Archive,
    download::{self, inside, File},
    home::{home, official, store},
    instances,
    loaders::{self, Base, Say},
    optimise::optimise,
    presence,
    settings::{self, Settings},
    share, stats, tray, tune,
};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering::SeqCst},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{ipc::Channel, Manager};

pub const LOADER: &str = "0.20.1";
const ORNITHE: [&str; 1] = ["1.8.9"];
const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const RUNTIMES: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const ASSETS: &str = "https://resources.download.minecraft.net";
const SYSTEM: &str = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" };
const FOREIGN: [&str; 2] = if cfg!(target_arch = "aarch64") { [":natives-windows", ":natives-windows-x86"] } else { [":natives-windows-arm64", ":natives-windows-x86"] };
const TOOLS: [&str; 2] = ["lib/ct.sym", "lib/jvm.lib"];
const ENV: &str = if cfg!(debug_assertions) { "dev" } else { "release" };
const KEY: &str = "4ca2f26d8207457289b420ad8d180cb0";
const BUNDLED: &str = include_str!("../../src/bundled.json");
const PATIENCE: Duration = Duration::from_secs(90);
const SAFE: &str = "2021-12-10";
const EARLY: [&str; 2] = ["1.14", "1.15"];
const FIXED: [&str; 1] = ["1.7.2"];
const FIXER: &str = "https://maven.minecraftforge.net/net/minecraftforge/lex/legacyjavafixer/1.0/legacyjavafixer-1.0.jar";
const FIXER_SUM: &str = "a11b502bef19f49bfc199722b94da5f3d7b470a8";

static BUSY: AtomicBool = AtomicBool::new(false);

struct Busy;

pub fn busy() -> bool {
    BUSY.load(SeqCst)
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, SeqCst);
    }
}

#[derive(Serialize, Clone)]
pub struct Step {
    stage: &'static str,
    percent: Option<u64>,
}

pub struct Game {
    pub id: String,
    pub vanilla: Value,
    pub profile: Value,
    pub assets: String,
    java: PathBuf,
    classpath: Vec<PathBuf>,
    natives: Vec<PathBuf>,
    sounds: Vec<(String, PathBuf)>,
    log: Option<String>,
    mods: Vec<PathBuf>,
    pub files: Vec<File>,
}

pub struct Roots {
    pub ours: PathBuf,
    pub theirs: PathBuf,
}

fn session(app: &tauri::AppHandle) -> Result<Session, String> {
    account::session(app)?.ok_or_else(|| "Sign in with Microsoft to play. Your profile is in the top right corner.".into())
}

fn allowed(rules: &Value, features: &[&str]) -> bool {

    let Some(rules) = rules.as_array() else { return true };

    rules.iter().fold(false, |allowed, rule| {

        let os = &rule["os"];
        let name = os["name"].as_str().is_none_or(|n| n == SYSTEM);
        let recent = os["versionRange"]["max"].is_null();
        let arch = os["arch"].as_str().is_none_or(|a| a == "x86" && cfg!(target_arch = "x86"));
        let wanted = rule["features"].as_object().is_none_or(|f| f.iter().all(|(k, v)| v.as_bool() == Some(features.contains(&k.as_str()))));

        if name && recent && arch && wanted { rule["action"] == "allow" } else { allowed }
    })
}

pub fn maven(name: &str) -> Option<(String, String)> {

    let (name, kind) = name.split_once('@').unwrap_or((name, "jar"));
    let parts: Vec<_> = name.split(':').collect();
    let [group, artifact, version, rest @ ..] = parts.as_slice() else { return None };
    let tail: String = rest.iter().map(|c| format!("-{c}")).collect();

    Some((format!("{group}:{artifact}{tail}"), format!("{}/{artifact}/{version}/{artifact}-{version}{tail}.{kind}", group.replace('.', "/"))))
}

pub fn libraries(root: &Path, profile: &Value, vanilla: &Value) -> Result<Vec<File>, String> {

    let mut seen = HashSet::new();
    let mut files = Vec::new();

    for library in [profile, vanilla].into_iter().flat_map(|v| v["libraries"].as_array()).flatten() {

        let name = library["name"].as_str().unwrap_or_default();
        let (key, path) = maven(name).ok_or_else(|| format!("{name} isn't a library Iceberg understands."))?;

        let artifact = &library["downloads"]["artifact"];
        let bare = library["natives"].is_object() && !artifact.is_object();

        if !allowed(&library["rules"], &[]) || FOREIGN.iter().any(|f| name.ends_with(f)) || bare || !seen.insert(key) {
            continue;
        }

        files.push(if artifact.is_object() {
            File::new(artifact, inside(root, artifact["path"].as_str().unwrap_or(&path))?)?
        } else {

            let mut info = library.clone();

            info["url"] = json!(format!("{}/{path}", library["url"].as_str().unwrap_or("https://libraries.minecraft.net").trim_end_matches('/')));

            File::new(&info, inside(root, &path)?)?
        });
    }

    Ok(files)
}

fn natives(root: &Path, vanilla: &Value) -> Result<Vec<File>, String> {

    let bits = if cfg!(target_pointer_width = "64") { "64" } else { "32" };
    let mut files = Vec::new();

    for library in vanilla["libraries"].as_array().into_iter().flatten().filter(|l| allowed(&l["rules"], &[])) {

        let Some(kind) = library["natives"][SYSTEM].as_str() else { continue };
        let file = &library["downloads"]["classifiers"][kind.replace("${arch}", bits)];

        if let Some(path) = file["path"].as_str() {
            files.push(File::new(file, inside(root, path)?)?);
        }
    }

    Ok(files)
}

pub fn arguments(list: &Value, features: &[&str], values: &HashMap<&str, String>) -> Vec<String> {

    let fill = |text: &str| values.iter().fold(text.to_owned(), |text, (key, value)| text.replace(&format!("${{{key}}}"), value));

    list.as_array()
        .into_iter()
        .flatten()
        .filter(|a| allowed(&a["rules"], features))
        .flat_map(|a| match a.get("value").unwrap_or(a) {
            Value::Array(all) => all.iter().filter_map(Value::as_str).map(fill).collect(),
            one => one.as_str().map(fill).into_iter().collect::<Vec<_>>(),
        })
        .collect()
}

fn words(text: &str) -> Vec<String> {

    let mut out = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut open) = (false, false);

    for c in text.chars() {
        match c {
            '"' => (quoted, open) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {

                if open {
                    out.push(std::mem::take(&mut word));
                }

                open = false;
            }
            c => {
                word.push(c);
                open = true;
            }
        }
    }

    if open {
        out.push(word);
    }

    out
}

fn vanilla(Roots { ours: root, theirs }: &Roots, game: &str) -> Result<Value, String> {

    let path = inside(root, &format!("versions/{game}/{game}.json"))?;

    if let Some(known) = fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        return Ok(known);
    }

    let find = |list: &Value| list["versions"].as_array().into_iter().flatten().find(|v| v["id"] == game).cloned();
    let list = File { url: MANIFEST.into(), path: root.join("cache/manifest.json"), sha1: None, size: None, squeeze: false };
    let entry = find(&download::json(&list)?).ok_or_else(|| format!("Mojang has no version called {game}."))?;

    download::json(&File::new(&entry, path)?.or_from(theirs.join(format!("versions/{game}/{game}.json"))))
}

fn iceberg(root: &Path, id: &str, game: &str) -> Result<Value, String> {

    let path = inside(root, &format!("versions/{id}/{id}.json"))?;
    let loader = format!("net.fabricmc:fabric-loader:{LOADER}");
    let current = |v: &Value| v["libraries"].as_array().is_some_and(|all| all.iter().any(|l| l["name"] == loader));

    if let Some(known) = fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(current) {
        return Ok(known);
    }

    let get = |from: &str, url: &str| -> Result<Value, String> {

        let reply = download::agent().get(url).call().map_err(|e| format!("Could not reach {from}: {e}"))?;

        reply.into_json().map_err(|e| format!("{from} sent something unreadable: {e}"))
    };

    if !ORNITHE.contains(&game) {

        let mut profile = get("Fabric", &format!("https://meta.fabricmc.net/v2/versions/loader/{game}/{LOADER}/profile/json"))?;

        profile["id"] = json!(id);

        return Ok(profile);
    }

    let profile = get("Ornithe", &format!("https://meta.ornithemc.net/v3/versions/fabric-loader/{game}/{LOADER}/profile/json"))?;
    let newer = get("Ornithe", &format!("https://meta.ornithemc.net/v3/versions/gen2/libraries/{game}"))?;

    refit(profile, &newer, id, game)
}

fn refit(mut profile: Value, newer: &Value, id: &str, game: &str) -> Result<Value, String> {

    let mut all = newer.as_array().filter(|n| !n.is_empty()).ok_or("Ornithe sent an empty list of libraries.")?.clone();

    all.extend(profile["libraries"].as_array().into_iter().flatten().cloned());

    profile["id"] = json!(id);
    profile["inheritsFrom"] = json!(game);
    profile["libraries"] = json!(all);
    profile["logging"] = json!({});
    profile["javaVersion"] = json!({ "component": "java-runtime-epsilon", "majorVersion": 25 });
    profile["arguments"]["default-user-jvm"] = json!(tune::QUICK);

    Ok(profile)
}

pub fn wants<'a>(profile: &'a Value, vanilla: &'a Value) -> &'a Value {
    if profile["javaVersion"].is_object() { profile } else { vanilla }
}

fn runtime(Roots { ours: root, theirs }: &Roots, component: &str) -> Result<(PathBuf, Vec<File>), String> {

    if !cfg!(windows) {
        return Err("Choose a Java program in Settings first.".into());
    }

    let system = if cfg!(target_arch = "aarch64") { "windows-arm64" } else { "windows-x64" };
    let ours = inside(root, &format!("runtime/{component}"))?;
    let theirs = theirs.join(format!("runtime/{component}/{system}/{component}"));
    let list = ours.with_extension("json");

    let manifest = match fs::read_to_string(&list).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        Some(known) => known,
        None => {

            let reply = download::agent().get(RUNTIMES).call().map_err(|e| format!("Could not reach Mojang's Java list: {e}"))?;
            let all: Value = reply.into_json().map_err(|e| e.to_string())?;

            download::json(&File::new(&all[system][component][0]["manifest"], list)?)?
        }
    };

    let parts = |folder: &Path| -> Result<Vec<File>, String> {

        let all = manifest["files"].as_object().into_iter().flatten();

        all.filter(|(path, entry)| entry["type"] == "file" && !TOOLS.contains(&path.as_str()))
            .map(|(path, entry)| Ok(File { squeeze: true, ..File::new(&entry["downloads"]["raw"], inside(folder, path)?)? }))
            .collect()
    };

    let known = parts(&theirs)?;

    if !known.is_empty() && known.iter().all(File::ready) {
        return Ok((theirs.join("bin/java.exe"), Vec::new()));
    }

    Ok((ours.join("bin/java.exe"), parts(&ours)?))
}

/// Java 8 packs jars a little differently, so some of forges own checks only pass on a newer one
pub fn spare(roots: &Roots, count: &(dyn Fn(u64, u64) + Sync)) -> Result<PathBuf, String> {

    let (java, files) = runtime(roots, "java-runtime-gamma")?;

    download::all(&files, count)?;

    Ok(java)
}

fn objects(root: &Path, index: &Value) -> Result<Vec<File>, String> {

    let mut files = Vec::new();

    for (name, object) in index["objects"].as_object().into_iter().flatten() {

        let hash = object["hash"].as_str().filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("The list of game sounds is damaged.")?;
        let path = format!("{}/{hash}", &hash[..2]);

        files.push(File {
            url: format!("{ASSETS}/{path}"),
            path: root.join("assets/objects").join(&path),
            sha1: Some(hash.into()),
            size: object["size"].as_u64(),
            squeeze: name.starts_with("minecraft/lang/"),
        });
    }

    Ok(files)
}

fn bundled(root: &Path, game: &str) -> Result<Vec<File>, String> {

    let all: Value = serde_json::from_str(BUNDLED).map_err(|e| format!("The list of bundled mods is damaged: {e}"))?;
    let folder = root.join("bundled");

    all[game].as_array().into_iter().flatten().map(|m| File::new(m, inside(&folder, m["file"].as_str().unwrap_or_default())?)).collect()
}

pub fn plan(roots: &Roots, game: &str, loader: &str, java: &str) -> Result<Game, String> {

    let Roots { ours: root, theirs } = roots;
    let id = loaders::id(game, loader);
    let vanilla = vanilla(roots, game)?;
    let profile = match loader {
        "Vanilla" => Value::Null,
        "Iceberg" => iceberg(root, &id, game)?,
        _ => loaders::read(root, game, loader)?,
    };
    let assets = vanilla["assetIndex"]["id"].as_str().unwrap_or("legacy").to_owned();
    let index = download::json(&File::new(&vanilla["assetIndex"], inside(root, &format!("assets/indexes/{assets}.json"))?)?)?;
    let jar = format!("versions/{game}/{game}.jar");

    let mut files = libraries(&root.join("libraries"), &profile, &vanilla)?;

    files.push(File::new(&vanilla["downloads"]["client"], inside(root, &jar)?)?);

    let borrow = |f: File| match f.path.strip_prefix(root).map(|p| theirs.join(p)) {
        Ok(path) if !loaders::patched(loader) => f.or_from(path),
        _ => f,
    };

    let mut files: Vec<_> = files.into_iter().map(borrow).collect();
    let classpath = files.iter().map(|f| f.path.clone()).collect();
    let parts: Vec<_> = natives(&root.join("libraries"), &vanilla)?.into_iter().map(borrow).collect();
    let natives = parts.iter().map(|f| f.path.clone()).collect();

    files.extend(parts);
    files.extend(loaders::made(root, &profile)?);

    let client = &vanilla["logging"]["client"];
    let mut log = None;

    if let Some(name) = client["file"]["id"].as_str().filter(|_| old(&vanilla) && profile.get("logging").is_none()) {

        let file = File::new(&client["file"], inside(root, &format!("assets/log_configs/{name}"))?)?;

        log = client["argument"].as_str().map(|a| a.replace("${path}", &file.path.to_string_lossy()));
        files.push(file);
    }

    let bundled = if loader == "Iceberg" { bundled(root, game)? } else { Vec::new() };
    let mods = bundled.iter().map(|f| f.path.clone()).collect();

    files.extend(bundled);

    let objects = objects(root, &index)?;
    let loose = index["virtual"] == true || index["map_to_resources"] == true;
    let names = index["objects"].as_object().into_iter().flat_map(|all| all.keys().cloned());
    let sounds = if loose { names.zip(objects.iter().map(|f| f.path.clone())).collect() } else { Vec::new() };

    files.extend(objects);

    let java = if java.is_empty() {

        let (java, parts) = runtime(roots, wants(&profile, &vanilla)["javaVersion"]["component"].as_str().unwrap_or("jre-legacy"))?;

        files.extend(parts);

        java
    } else {
        java.into()
    };

    Ok(Game { id, vanilla, profile, assets, java, classpath, natives, sounds, log, mods, files })
}

fn old(vanilla: &Value) -> bool {
    vanilla["releaseTime"].as_str().is_some_and(|t| t < SAFE)
}

#[cfg(windows)]
fn lock(root: &Path) -> Result<fs::File, String> {

    use std::os::windows::fs::OpenOptionsExt;

    let file = fs::OpenOptions::new().write(true).create(true).truncate(true).share_mode(0).open(root.join("install.lock"));

    file.map_err(|_| "Another Iceberg window is installing right now. Try again when it's done.".into())
}

#[cfg(not(windows))]
fn lock(root: &Path) -> Result<fs::File, String> {
    fs::File::create(root.join("install.lock")).map_err(|e| e.to_string())
}

fn fetch(roots: &Roots, ready: &Game, say: Say) -> Result<(), String> {

    for file in &ready.files {
        if let Ok(path) = file.path.strip_prefix(&roots.ours) {
            file.link(&roots.theirs.join(path));
        }
    }

    download::all(&ready.files, &|done, total| say("Downloading", Some(done.min(total) * 100 / total.max(1))))
}

fn unpack(ready: &Game, folder: &Path) -> Result<(), String> {

    for path in &ready.natives {

        let mut jar = Archive::open(path, &|name| !name.starts_with("META-INF/")).ok_or_else(|| format!("{} is damaged.", path.display()))?;
        let parts: Vec<_> = jar.files().map(|(name, size)| (name.to_owned(), size)).collect();

        for (name, size) in parts {

            let file = inside(folder, &name)?;

            if !file.metadata().is_ok_and(|m| m.len() == size) {
                jar.unpack(&name, &file)?;
            }
        }
    }

    Ok(())
}

fn lay(sounds: &[(String, PathBuf)], folder: &Path) -> Result<(), String> {

    for (name, object) in sounds {

        let file = inside(folder, name)?;
        let size = |path: &Path| path.metadata().map(|m| m.len()).ok();

        if size(&file) != size(object) {
            file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|_| fs::copy(object, &file)).map_err(|e| format!("Could not save {}: {e}", file.display()))?;
        }
    }

    Ok(())
}

fn prepare(roots: &Roots, game: &str, loader: &str, java: &str, home: &Path, say: Say) -> Result<Game, String> {

    let root = &roots.ours;
    let _lock = lock(root)?;

    if !matches!(loader, "Vanilla" | "Iceberg") {

        let base = || {

            let ready = plan(roots, game, "Vanilla", java)?;

            fetch(roots, &ready, say)?;

            Ok(Base { client: ready.classpath.last().cloned().unwrap_or_default(), java: ready.java })
        };

        loaders::ready(roots, game, loader, &home.join("mods"), &base, say)?;
    }

    let mut ready = plan(roots, game, loader, java)?;

    if loader == "Forge" && FIXED.contains(&game) {
        ready.files.push(File { url: FIXER.into(), path: home.join("mods").join(game).join("legacyjavafixer-1.0.jar"), sha1: Some(FIXER_SUM.into()), size: Some(6245), squeeze: false });
    }

    fetch(roots, &ready, say)?;

    let folder = root.join("versions").join(&ready.id);

    fs::create_dir_all(folder.join("natives")).map_err(|e| e.to_string())?;
    unpack(&ready, &folder.join("natives"))?;
    lay(&ready.sounds, &folder.join("assets"))?;

    if !ready.sounds.is_empty() && !ready.vanilla["minecraftArguments"].as_str().is_some_and(|a| a.contains("--version")) {
        lay(&ready.sounds, &home.join("resources"))?;
    }

    if loader == "Iceberg" {
        store(&folder.join(format!("{}.json", ready.id)), &serde_json::to_string_pretty(&ready.profile).map_err(|e| e.to_string())?)?;
    }

    say("Optimising", None);
    optimise(roots, &ready, java);

    Ok(ready)
}

fn pass(time: u128) -> String {

    let sum: String = Sha256::digest(format!("{KEY}{time}")).iter().map(|b| format!("{b:02x}")).collect();

    format!("{time}-{sum}")
}

fn command(root: &Path, folder: &Path, game: &Game, session: &Session, settings: &Settings) -> Vec<String> {

    let (version, loader) = loaders::split(&game.id);
    let home = root.join("versions").join(&game.id);
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let paths = |all: &[PathBuf]| all.iter().map(|p| path(p)).collect::<Vec<_>>().join(if cfg!(windows) { ";" } else { ":" });
    let size = settings.window.split_once(" × ").filter(|(w, h)| [w, h].iter().all(|n| n.parse::<u32>().is_ok()));
    let (width, height) = size.unwrap_or_default();
    let features: &[&str] = if size.is_some() { &["has_custom_resolution"] } else { &[] };

    let mut values = HashMap::from([
        ("auth_player_name", session.name.clone()),
        ("auth_uuid", session.id.clone()),
        ("auth_access_token", session.token.clone()),
        ("auth_session", format!("token:{}:{}", session.token, session.id)),
        ("user_type", "msa".into()),
        ("user_properties", "{}".into()),
        ("auth_xuid", String::new()),
        ("clientid", String::new()),
        ("version_name", version.into()),
        ("version_type", game.vanilla["type"].as_str().unwrap_or("release").into()),
        ("game_directory", path(folder)),
        ("assets_root", path(&root.join("assets"))),
        ("assets_index_name", game.assets.clone()),
        ("game_assets", path(&home.join("assets"))),
        ("natives_directory", path(&home.join("natives"))),
        ("library_directory", path(&root.join("libraries"))),
        ("classpath_separator", if cfg!(windows) { ";" } else { ":" }.into()),
        ("launcher_name", "iceberg".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ("classpath", paths(&game.classpath)),
        ("resolution_width", width.into()),
        ("resolution_height", height.into()),
    ]);

    let mut out = vec![format!("-Xmx{}M", settings.memory)];

    let own = words(&settings.args);

    out.extend(tune::flags(wants(&game.profile, &game.vanilla), &own, settings.memory, settings::ram()));
    out.extend(own);

    if loader == "Iceberg" {

        out.push(format!("-Dice.pass={}", pass(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis())));
        out.push(format!("-Dice.build={ENV}/{}", env!("COMMIT")));
        out.push(format!("-Dice.home={}", path(&[folder.join(share::ICE), root.join("ice")].into_iter().find(|p| p.is_dir()).unwrap_or(root.join("ice")))));

        if settings.discord && !presence::ID.is_empty() {
            out.push(format!("-Dice.discord={}", presence::ID));
        }
    }

    if loader == "Forge" && EARLY.iter().any(|v| version.starts_with(v)) {
        out.push("-Dfml.earlyprogresswindow=false".into());
    }

    if old(&game.vanilla) {
        out.push("-Dlog4j2.formatMsgNoLookups=true".into());
        out.extend(game.log.clone());
    }

    if !game.mods.is_empty() {
        out.push(format!("-Dfabric.addMods={}", paths(&game.mods)));
    }

    let plain = json!(["-Djava.library.path=${natives_directory}", "-cp", "${classpath}"]);
    let jvm = if game.vanilla["arguments"]["jvm"].is_array() { &game.vanilla["arguments"]["jvm"] } else { &plain };

    out.extend([jvm, &game.profile["arguments"]["jvm"]].iter().flat_map(|list| arguments(list, features, &values)));
    out.extend([&game.profile, &game.vanilla].iter().find_map(|v| v["mainClass"].as_str()).map(String::from));
    values.insert("version_name", game.id.clone());

    let line = [&game.profile, &game.vanilla].iter().find_map(|v| v["minecraftArguments"].as_str()).map(|line| line.split_whitespace().collect::<Vec<_>>());
    let sized = line.as_ref().is_none_or(|line| line.contains(&"--version"));

    if let Some(line) = &line {

        out.extend(arguments(&json!(line), features, &values));

        if size.is_some() && sized {
            out.extend(["--width", width, "--height", height].map(String::from));
        }
    }

    out.extend([&game.vanilla, &game.profile].iter().flat_map(|v| arguments(&v["arguments"]["game"], features, &values)));

    if settings.window == "Fullscreen" && sized {
        out.push("--fullscreen".into());
    }

    out
}

fn start(java: &Path, folder: &Path, arguments: &[String]) -> Result<Child, String> {

    let log = fs::File::create(folder.join("launch.log")).map_err(|e| e.to_string())?;
    let errors = log.try_clone().map_err(|e| e.to_string())?;
    let mut command = Command::new(java);

    command.args(arguments).current_dir(folder).stdin(Stdio::null()).stdout(log).stderr(errors);

    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);

    command.spawn().map_err(|e| format!("Could not start Java at {}: {e}", java.display()))
}

#[cfg(windows)]
fn visible(process: u32) -> bool {

    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible},
    };

    unsafe extern "system" fn look(window: HWND, wanted: LPARAM) -> i32 {

        let wanted = unsafe { &mut *(wanted as *mut (u32, bool)) };
        let mut owner = 0;

        unsafe { GetWindowThreadProcessId(window, &mut owner) };

        if owner == wanted.0 && unsafe { IsWindowVisible(window) } != 0 {
            wanted.1 = true;
        }

        i32::from(!wanted.1)
    }

    let mut wanted = (process, false);

    unsafe { EnumWindows(Some(look), &raw mut wanted as LPARAM) };

    wanted.1
}

#[cfg(not(windows))]
fn visible(_: u32) -> bool {
    true
}

#[tauri::command]
pub async fn launch(app: tauri::AppHandle, game: String, loader: String, instance: Option<String>, tell: Channel<Step>) -> Result<(), String> {

    if BUSY.swap(true, SeqCst) {
        return Err("The game is already running.".into());
    }

    let busy = Busy;

    tauri::async_runtime::spawn_blocking(move || {

        let _busy = busy;

        let say = |stage, percent| {
            let _ = tell.send(Step { stage, percent });
        };

        say("Checking", None);

        let root = home(&app)?;
        let settings = settings::read(&root);
        let session = session(&app)?;
        let roots = Roots { theirs: official(&app)?, ours: root.clone() };
        let folder = instances::pick(&root.join("instances"), instance.as_deref(), &game, &loader)?;

        let _ = stats::sync(&root);

        let open = || -> Result<(Child, Vec<File>), String> {

            let ready = prepare(&roots, &game, &loader, &settings.java, &folder, &say)?;

            let shared = root.join("ice");
            let own = folder.join(share::ICE);
            let folders = instances::folders(&root.join("instances"));
            let source = folders.iter().find(|(f, ..)| f.file_name().is_some_and(|n| n == settings.share.as_str()));

            if let Some((source, _, kind)) = source.filter(|(_, from, _)| share::modern(&root, from) && share::modern(&root, &game)) {
                share::share(&shared, source, &folder, (kind == "Iceberg" && loader == "Iceberg").then_some(settings.ice))?;
            }

            if loader == "Iceberg" {

                let homes: Vec<_> = folders.iter().map(|(folder, ..)| folder.join(share::ICE)).chain([shared.clone()]).collect();

                share::waypoints(&homes, if own.is_dir() { &own } else { &shared })?;
            }

            if !ready.mods.is_empty() {
                tune::options(&folder, settings::ram(), share::modern(&root, &game))?;
            }

            say("Starting", None);

            let mut child = start(&ready.java, &folder, &command(&root, &folder, &ready, &session, &settings))?;
            let begun = Instant::now();

            while child.try_wait().map_err(|e| e.to_string())?.is_none() && !visible(child.id()) && begun.elapsed() < PATIENCE {
                std::thread::sleep(Duration::from_millis(150));
            }

            Ok((child, ready.files))
        };

        let (mut child, files) = open()?;

        if child.try_wait().map_err(|e| e.to_string())?.is_some_and(|end| !end.success()) && download::mend(&files) {
            child = open()?.0;
        }

        let window = app.get_webview_window("main");
        let minimize = settings.after == "Minimize Iceberg";
        let hide = settings.after == "Hide to tray";

        if child.try_wait().map_err(|e| e.to_string())?.is_none() {

            say("Playing", None);
            presence::playing(true);

            if settings.after == "Close Iceberg" {
                app.exit(0);
            }

            if hide {
                let _ = tray::hide(&app);
            }

            if let Some(window) = window.as_ref().filter(|_| minimize) {
                let _ = window.minimize();
            }
        }

        let end = child.wait();

        presence::playing(false);

        let end = end.map_err(|e| e.to_string())?;

        if let Some(window) = window.filter(|_| minimize) {
            let _ = window.unminimize();
        }

        if hide {
            tray::show(&app);
        }

        if end.success() {
            Ok(())
        } else {
            Err(format!("The game closed with an error. Details are in {}", folder.join("launch.log").display()))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_rules() {

        let on = |os: &str| json!([{ "action": "allow", "os": { "name": os } }]);
        let wide = json!([{ "action": "allow", "features": { "has_custom_resolution": true } }]);

        assert!(allowed(&Value::Null, &[]) && allowed(&on(SYSTEM), &[]) && !allowed(&on("other"), &[]));
        assert!(allowed(&wide, &["has_custom_resolution"]) && !allowed(&wide, &[]));
        assert!(!allowed(&json!([{ "action": "allow" }, { "action": "disallow", "os": { "name": SYSTEM } }]), &[]));
    }

    #[test]
    fn prefers_the_loader_libraries() {

        let profile = json!({ "libraries": [{ "name": "org.ow2.asm:asm:9.10", "url": "https://maven.fabricmc.net/", "size": 5 }] });
        let vanilla = json!({ "libraries": [
            { "name": "org.ow2.asm:asm:9.6", "downloads": { "artifact": { "path": "old.jar", "url": "https://x/old.jar" } } },
            { "name": "org.lwjgl:lwjgl:3.3.3", "downloads": { "artifact": { "path": "lwjgl.jar", "url": "https://x/lwjgl.jar" } } },
            { "name": "org.lwjgl:lwjgl:3.3.3:natives-windows-x86", "downloads": { "artifact": { "path": "x86.jar", "url": "https://x/x86.jar" } } },
            { "name": "org.lwjgl:lwjgl:3.3.3:natives", "downloads": { "artifact": { "path": "natives.jar", "url": "https://x/natives.jar" } } },
        ] });

        let files = libraries(Path::new("libs"), &profile, &vanilla).unwrap();

        assert_eq!(files.len(), 3);
        assert_eq!(files[0].url, "https://maven.fabricmc.net/org/ow2/asm/asm/9.10/asm-9.10.jar");
        assert_eq!((files[0].size, files[2].path.clone()), (Some(5), PathBuf::from("libs").join("natives.jar")));
        assert!(libraries(Path::new("libs"), &json!({ "libraries": [{ "name": "a:../../b:1" }] }), &Value::Null).is_err());
    }

    #[test]
    fn puts_ornithe_on_a_newer_java() {

        let profile = json!({ "id": "x", "inheritsFrom": "1.8.9-vanilla", "arguments": { "jvm": ["-Da=1"] }, "libraries": [{ "name": "net.fabricmc:fabric-loader:0.20.1", "url": "https://maven.fabricmc.net/" }] });
        let vanilla = json!({ "javaVersion": { "component": "jre-legacy", "majorVersion": 8 }, "libraries": [{ "name": "com.google.code.gson:gson:2.2.4" }, { "name": "java3d:vecmath:1.5.2" }] });
        let newer = json!([{ "name": "com.google.code.gson:gson:2.10", "url": "https://libraries.minecraft.net/" }]);

        let ready = refit(profile, &newer, "1.8.9-iceberg", "1.8.9").unwrap();
        let files: Vec<_> = libraries(Path::new("libs"), &ready, &vanilla).unwrap().into_iter().map(|f| f.url).collect();

        assert_eq!(files.iter().map(|u| u.rsplit('/').next().unwrap()).collect::<Vec<_>>(), ["gson-2.10.jar", "fabric-loader-0.20.1.jar", "vecmath-1.5.2.jar"]);
        assert_eq!((&ready["id"], &ready["inheritsFrom"]), (&json!("1.8.9-iceberg"), &json!("1.8.9")));
        assert_eq!(wants(&ready, &vanilla)["javaVersion"]["majorVersion"], 25);
        assert_eq!(wants(&Value::Null, &vanilla)["javaVersion"]["majorVersion"], 8);
        assert_eq!(arguments(&ready["arguments"]["jvm"], &[], &HashMap::new()), ["-Da=1"]);
        assert!(refit(json!({}), &json!([]), "a", "b").is_err());
    }

    #[test]
    fn bundles_mods_only_where_they_fit() {

        let all: Value = serde_json::from_str(BUNDLED).unwrap();
        let games: Vec<_> = all.as_object().unwrap().keys().collect();
        let files: Vec<_> = games.iter().flat_map(|g| bundled(Path::new("root"), g).unwrap()).collect();

        assert!(games.iter().all(|g| !bundled(Path::new("root"), g).unwrap().is_empty()) && bundled(Path::new("root"), "1.20").unwrap().is_empty());

        for file in files {
            assert!(file.url.starts_with("https://cdn.modrinth.com/") && file.sha1.is_some_and(|s| s.len() == 40) && file.size.is_some());
            assert!(file.path.starts_with("root/bundled") && file.path.extension().is_some_and(|e| e == "jar"));
        }
    }

    #[test]
    fn keeps_natives_off_the_classpath() {

        let vanilla = json!({ "libraries": [
            { "name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4", "natives": { SYSTEM: "natives-${arch}" }, "downloads": { "classifiers": { "natives-64": { "path": "lwjgl.jar", "url": "https://x/lwjgl.jar" } } } },
            { "name": "org.lwjgl:lwjgl:3.2.2", "downloads": { "artifact": { "path": "a.jar", "url": "https://x/a.jar" } } },
            { "name": "org.lwjgl:lwjgl:3.2.2", "natives": { "other": "natives-other" }, "downloads": { "artifact": { "path": "a.jar", "url": "https://x/a.jar" }, "classifiers": {} } },
        ] });

        assert_eq!(libraries(Path::new("libs"), &Value::Null, &vanilla).unwrap().iter().map(|f| f.path.clone()).collect::<Vec<_>>(), [Path::new("libs").join("a.jar")]);
        assert_eq!(natives(Path::new("libs"), &vanilla).unwrap().iter().map(|f| f.path.clone()).collect::<Vec<_>>(), [Path::new("libs").join("lwjgl.jar")]);
    }

    #[test]
    #[ignore = "downloads and starts the real game, ICEBERG_TRY=<folder>|<version>|<loader>"]
    fn starts_for_real() {

        let wanted = std::env::var("ICEBERG_TRY").unwrap();
        let [folder, game, loader] = wanted.split('|').collect::<Vec<_>>()[..] else { panic!("{wanted}") };
        let root = PathBuf::from(folder);
        let home = instances::pick(&root.join("instances"), None, game, loader).unwrap();

        fs::create_dir_all(root.join("cache")).unwrap();

        let roots = Roots { theirs: root.join("theirs"), ours: root.clone() };
        let begun = Instant::now();
        let ready = loop {
            match prepare(&roots, game, loader, "", &home, &|_, _| ()) {
                Err(e) if e.starts_with("Another") => std::thread::sleep(Duration::from_secs(1)),
                done => break done.unwrap(),
            }
        };
        let session = Session { id: "a01e3843e5213998958af459800e4d11".into(), name: "Player".into(), token: "0".into() };
        let settings = Settings { memory: 2048, ..Default::default() };

        println!("{game} {loader} {} ready in {}s", ready.profile["build"], begun.elapsed().as_secs());

        let mut child = start(&ready.java, &home, &command(&root, &home, &ready, &session, &settings)).unwrap();
        let begun = Instant::now();

        while child.try_wait().unwrap().is_none() && !visible(child.id()) && begun.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(150));
        }

        println!("window after {}s", begun.elapsed().as_secs());
        std::thread::sleep(Duration::from_secs(25));

        let end = child.try_wait().unwrap();
        let _ = child.kill();

        assert!(end.is_none(), "{game} {loader} closed with {end:?}");
    }

    #[test]
    fn fills_the_arguments() {

        let list = json!(["-cp", "${classpath}", { "rules": [{ "action": "allow", "features": { "is_demo_user": true } }], "value": "--demo" }, { "value": ["--width", "${w}"] }]);

        assert_eq!(arguments(&list, &[], &HashMap::from([("classpath", "a;b".into()), ("w", "854".into())])), ["-cp", "a;b", "--width", "854"]);
        assert_eq!(words(r#" -Da=1  "-Db=two words" "" "#), ["-Da=1", "-Db=two words", ""]);
    }
}