use crate::{
    home::{home, store},
    launch,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::Duration,
};

const CDN: &str = "https://cdn.modrinth.com/";
const ICE: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/ice.rs"));
const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
const FRESH: [&str; 5] = [".fabric", "logs", "crash-reports", "launch.log", "instance.json"];
const LONGEST: usize = 48;

static GATE: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Content {
    project: String,
    version: String,
    number: String,
    title: String,
    kind: String,
    file: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Instance {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub game: String,
    pub loader: String,
    #[serde(default)]
    own: bool,
    #[serde(default)]
    content: Vec<Content>,
}

#[derive(Deserialize)]
pub struct Download {
    #[serde(flatten)]
    content: Content,
    url: String,
    sha512: String,
}

fn gate() -> MutexGuard<'static, ()> {
    GATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.ends_with(['.', ' ']) && !name.contains(|c: char| c.is_control() || "/\\:*?\"<>|".contains(c))
}

fn folder(kind: &str) -> Result<&'static str, String> {

    match kind {
        "mod" => Ok("mods"),
        "resourcepack" => Ok("resourcepacks"),
        "shader" => Ok("shaderpacks"),
        _ => Err(format!("Iceberg can't install a {kind} yet.")),
    }
}

fn slug(name: &str) -> String {

    let words: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { ' ' }).collect();
    let slug = words.split_whitespace().collect::<Vec<_>>().join("-");
    let slug: String = slug.trim_matches(['.', '-']).chars().take(48).collect();
    let stem = slug.split('.').next().unwrap_or_default();
    let device = RESERVED.contains(&stem) || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")));

    match slug.trim_end_matches(['.', '-']) {
        "" => "instance".into(),
        s if device => format!("instance-{s}"),
        s => s.into(),
    }
}

fn read(root: &Path, id: &str) -> Result<Instance, String> {

    let gone = || "That instance no longer exists.".to_string();

    if !plain(id) {
        return Err(gone());
    }

    let text = fs::read_to_string(root.join(id).join("instance.json")).map_err(|_| gone())?;
    let instance: Instance = serde_json::from_str(&text).map_err(|e| format!("{id}/instance.json is damaged: {e}"))?;

    Ok(Instance { id: id.into(), ..instance })
}

fn write(root: &Path, instance: &Instance) -> Result<(), String> {

    let text = serde_json::to_string_pretty(instance).map_err(|e| e.to_string())?;

    store(&root.join(&instance.id).join("instance.json"), &text)
}

pub fn list(root: &Path) -> Vec<Instance> {

    let mut all: Vec<_> = fs::read_dir(root).into_iter().flatten().flatten().filter_map(|e| read(root, e.file_name().to_str()?).ok()).collect();

    all.sort_by_key(|i| i.name.to_lowercase());

    all
}

pub fn folders(root: &Path) -> Vec<(PathBuf, String)> {
    list(root).into_iter().map(|i| (root.join(i.id), i.game)).collect()
}

fn usual(game: &str, loader: &str) -> String {
    if loader == "Vanilla" { game.into() } else { format!("{game} {loader}") }
}

fn named(name: &str, game: &str, loader: &str) -> String {

    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(LONGEST).collect();

    match name.trim() {
        "" => usual(game, loader),
        name => name.into(),
    }
}

fn claim(root: &Path, name: &str) -> Result<String, String> {

    let slug = slug(name);

    fs::create_dir_all(root).map_err(|e| e.to_string())?;

    for n in 1.. {

        let id = if n == 1 { slug.clone() } else { format!("{slug}-{n}") };

        match fs::create_dir(root.join(&id)) {
            Ok(()) => return Ok(id),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Could not create the instance: {e}")),
        }
    }

    unreachable!()
}

fn create(root: &Path, name: &str, game: &str, loader: &str) -> Result<Instance, String> {

    let name = named(name, game, loader);
    let own = name != usual(game, loader) || standard(root, game, loader).is_some();
    let instance = Instance { id: claim(root, &name)?, name, game: game.into(), loader: loader.into(), own, content: Vec::new() };

    write(root, &instance)?;
    equip(&root.join(&instance.id), game, loader)?;

    Ok(instance)
}

fn standard(root: &Path, game: &str, loader: &str) -> Option<Instance> {

    let id = slug(&usual(game, loader));
    let fitting: Vec<_> = list(root).into_iter().filter(|i| !i.own && i.game == game && i.loader == loader).collect();

    fitting.iter().find(|i| i.id == id).or(fitting.first()).cloned()
}

fn default(root: &Path, game: &str, loader: &str) -> Result<Instance, String> {

    match standard(root, game, loader) {
        Some(known) => Ok(known),
        None => create(root, "", game, loader),
    }
}

fn rename(root: &Path, id: &str, name: &str) -> Result<Instance, String> {

    let old = read(root, id)?;
    let instance = Instance { name: named(name, &old.game, &old.loader), ..old };

    write(root, &instance)?;

    Ok(instance)
}

fn copy(from: &Path, to: &Path, skip: &[&str]) -> std::io::Result<()> {

    fs::create_dir_all(to)?;

    for entry in fs::read_dir(from)? {

        let entry = entry?;
        let name = entry.file_name();

        if skip.iter().any(|s| name == *s) {
            continue;
        }

        if entry.path().is_dir() {
            copy(&entry.path(), &to.join(name), &[])?;
        } else {
            fs::copy(entry.path(), to.join(name))?;
        }
    }

    Ok(())
}

fn duplicate(root: &Path, id: &str, name: &str) -> Result<Instance, String> {

    let old = read(root, id)?;
    let name = named(name, &old.game, &old.loader);
    let copied = Instance { id: claim(root, &name)?, name, own: true, ..old };
    let folder = root.join(&copied.id);

    if let Err(e) = copy(&root.join(id), &folder, &FRESH).map_err(|e| e.to_string()).and_then(|_| write(root, &copied)) {

        let _ = fs::remove_dir_all(&folder);

        return Err(format!("Could not duplicate the instance: {e}"));
    }

    Ok(copied)
}

fn discard(root: &Path, id: &str, bin: &dyn Fn(&Path) -> Result<(), String>) -> Result<(), String> {

    let instance = read(root, id)?;

    if !instance.own {
        return Err("Iceberg needs this instance for its version.".into());
    }

    let folder = root.join(id);
    let aside = root.join(format!("{id}.old"));

    fs::rename(&folder, &aside).and_then(|_| fs::rename(&aside, &folder)).map_err(|_| format!("Something is still using {}. Close it and try again.", instance.name))?;

    bin(&folder)?;

    if folder.join("instance.json").exists() {
        return Err(format!("Could not delete {}.", instance.name));
    }

    Ok(())
}

#[cfg(windows)]
fn recycle(folder: &Path) -> Result<(), String> {

    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW};

    let path: Vec<u16> = folder.as_os_str().encode_wide().map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c }).chain([0, 0]).collect();
    let mut job: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };

    job.wFunc = FO_DELETE;
    job.pFrom = path.as_ptr();
    job.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING) as u16;

    match unsafe { SHFileOperationW(&mut job) } {
        0 => Ok(()),
        code => Err(format!("Windows could not move it to the Recycle Bin (error {code}).")),
    }
}

#[cfg(not(windows))]
fn recycle(folder: &Path) -> Result<(), String> {
    fs::remove_dir_all(folder).map_err(|e| e.to_string())
}

fn ice(game: &str) -> Option<&'static [u8]> {

    let number = |id: &str| id.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    let wanted = number(game)?;

    ICE.iter().rfind(|(drop, _)| number(drop).is_some_and(|d| d.get(..2) == wanted.get(..2) && d <= wanted)).map(|(_, jar)| *jar)
}

fn equip(folder: &Path, game: &str, loader: &str) -> Result<(), String> {

    if loader != "Iceberg" {
        return Ok(());
    }

    let mods = folder.join("mods");
    let jar = mods.join("ice.jar");
    let ice = ice(game).ok_or_else(|| format!("Iceberg does not run on {game} yet."))?;

    if fs::read(&jar).is_ok_and(|old| old == ice) {
        return Ok(());
    }

    fs::create_dir_all(&mods).and_then(|_| fs::write(&jar, ice)).map_err(|e| format!("Could not add Ice: {e}"))
}

pub fn find(root: &Path, id: &str) -> Option<PathBuf> {
    read(root, id).ok().map(|i| root.join(i.id))
}

pub fn pick(root: &Path, id: Option<&str>, game: &str, loader: &str) -> Result<PathBuf, String> {

    let instance = match id {
        Some(id) => read(root, id)?,
        None => default(root, game, loader)?,
    };

    if instance.game != game || instance.loader != loader {
        return Err(format!("{} is made for {}.", instance.name, usual(&instance.game, &instance.loader)));
    }

    let folder = root.join(instance.id);

    equip(&folder, game, loader)?;

    Ok(folder)
}

fn fetch(agent: &ureq::Agent, item: &Download, draft: &Path) -> Result<(), String> {

    let title = &item.content.title;
    let failed = |e: String| format!("Could not download {title}: {e}");
    let mut body = agent.get(&item.url).call().map_err(|e| failed(e.to_string()))?.into_reader();
    let mut file = fs::File::create(draft).map_err(|e| failed(e.to_string()))?;
    let mut hash = Sha512::new();
    let mut chunk = vec![0; 1 << 16];

    loop {

        let n = body.read(&mut chunk).map_err(|e| failed(e.to_string()))?;

        if n == 0 {
            break;
        }

        hash.update(&chunk[..n]);
        file.write_all(&chunk[..n]).map_err(|e| failed(e.to_string()))?;
    }

    let sum: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();

    if sum != item.sha512.to_lowercase() {
        return Err(failed("the file arrived damaged. Try again.".into()));
    }

    Ok(())
}

fn add(root: &Path, id: &str, items: Vec<Download>, source: &str) -> Result<Instance, String> {

    let mut instance = read(root, id)?;
    let home = root.join(id);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .user_agent("iceberg-client/0.1")
        .build();

    let mut ready: Vec<(PathBuf, PathBuf)> = Vec::new();

    let mut gather = || -> Result<(), String> {

        for item in &items {

            if !item.url.starts_with(source) || !plain(&item.content.file) {
                return Err(format!("{} has a download Iceberg doesn't trust.", item.content.title));
            }

            let dir = home.join(folder(&item.content.kind)?);
            let draft = dir.join(format!("{}.part", item.content.file));

            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            ready.push((draft.clone(), dir.join(&item.content.file)));
            fetch(&agent, item, &draft)?;
        }

        Ok(())
    };

    if let Err(e) = gather() {

        for (draft, _) in &ready {
            let _ = fs::remove_file(draft);
        }

        return Err(e);
    }

    for (item, (draft, file)) in items.into_iter().zip(ready) {

        let new = item.content;

        if let Some(at) = instance.content.iter().position(|c| c.project == new.project) {

            let old = instance.content.remove(at);

            if old.file != new.file {
                erase(&home, &old)?;
            }
        }

        fs::rename(&draft, &file).map_err(|e| format!("Could not save {}: {e}", new.title))?;
        instance.content.push(new);
        write(root, &instance)?;
    }

    Ok(instance)
}

fn erase(home: &Path, content: &Content) -> Result<(), String> {

    if !plain(&content.file) {
        return Err(format!("{} has a file name Iceberg doesn't trust.", content.title));
    }

    match fs::remove_file(home.join(folder(&content.kind)?).join(&content.file)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Could not remove {}: {e}", content.title)),
        _ => Ok(()),
    }
}

fn remove(root: &Path, id: &str, project: &str) -> Result<Instance, String> {

    let mut instance = read(root, id)?;

    if let Some(at) = instance.content.iter().position(|c| c.project == project) {

        erase(&root.join(id), &instance.content[at])?;
        instance.content.remove(at);
        write(root, &instance)?;
    }

    Ok(instance)
}

#[tauri::command]
pub fn instances(app: tauri::AppHandle) -> Result<Vec<Instance>, String> {
    Ok(list(&home(&app)?.join("instances")))
}

async fn alone<T: Send + 'static>(app: tauri::AppHandle, job: impl FnOnce(&Path) -> Result<T, String> + Send + 'static) -> Result<T, String> {

    tauri::async_runtime::spawn_blocking(move || {

        let _gate = gate();

        job(&home(&app)?.join("instances"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn create_instance(app: tauri::AppHandle, name: String, game: String, loader: String) -> Result<Instance, String> {
    alone(app, move |root| create(root, &name, &game, &loader)).await
}

#[tauri::command]
pub async fn default_instance(app: tauri::AppHandle, game: String, loader: String) -> Result<Instance, String> {
    alone(app, move |root| default(root, &game, &loader)).await
}

#[tauri::command]
pub async fn rename_instance(app: tauri::AppHandle, id: String, name: String) -> Result<Instance, String> {
    alone(app, move |root| rename(root, &id, &name)).await
}

#[tauri::command]
pub async fn duplicate_instance(app: tauri::AppHandle, id: String, name: String) -> Result<Instance, String> {

    if launch::busy() {
        return Err("Close the game before you duplicate an instance.".into());
    }

    alone(app, move |root| duplicate(root, &id, &name)).await
}

#[tauri::command]
pub async fn delete_instance(app: tauri::AppHandle, id: String) -> Result<(), String> {

    if launch::busy() {
        return Err("Close the game before you delete an instance.".into());
    }

    alone(app, move |root| discard(root, &id, &recycle)).await
}

#[tauri::command]
pub fn open_instance(app: tauri::AppHandle, id: String) -> Result<(), String> {

    let root = home(&app)?.join("instances");
    let instance = read(&root, &id)?;

    tauri_plugin_opener::open_path(root.join(instance.id), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_content(app: tauri::AppHandle, id: String, items: Vec<Download>) -> Result<Instance, String> {
    alone(app, move |root| add(root, &id, items, CDN)).await
}

#[tauri::command]
pub async fn remove_content(app: tauri::AppHandle, id: String, project: String) -> Result<Instance, String> {
    alone(app, move |root| remove(root, &id, &project)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn root(name: &str) -> PathBuf {

        let dir = std::env::temp_dir().join(format!("iceberg-test-{}-{name}", std::process::id()));

        let _ = fs::remove_dir_all(&dir);

        dir
    }

    fn serve(times: usize) -> String {

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());

        std::thread::spawn(move || {
            for _ in 0..times {

                let (mut s, _) = listener.accept().unwrap();
                let n = s.read(&mut [0; 4096]).unwrap();

                assert!(n > 0);
                write!(s, "HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\njar").unwrap();
            }
        });

        url
    }

    fn item(source: &str, project: &str, file: &str, sha512: &str) -> Download {

        let content = Content { project: project.into(), version: "v".into(), number: "1".into(), title: project.into(), kind: "mod".into(), file: file.into() };

        Download { content, url: format!("{source}{file}"), sha512: sha512.into() }
    }

    fn jar() -> String {
        Sha512::digest(b"jar").iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn makes_safe_folder_names() {

        assert_eq!(slug("26.4.1 Fabric"), "26.4.1-fabric");
        assert_eq!(slug("../..\\Świat!"), "wiat");
        assert_eq!(slug("???"), "instance");
        assert_eq!(slug("CON"), "instance-con");
        assert!(plain("iris+mc1.21.jar") && !plain("../a.jar") && !plain("a:b") && !plain("a\\b") && !plain(""));
    }

    #[test]
    fn creates_adds_swaps_and_removes() {

        let root = root("instances");
        let first = create(&root, "My pack", "1.21", "Fabric").unwrap();

        assert_eq!(first.id, "my-pack");
        assert_eq!(create(&root, "My pack", "1.21", "Fabric").unwrap().id, "my-pack-2");

        let source = serve(3);
        let mods = root.join("my-pack/mods");

        add(&root, "my-pack", vec![item(&source, "a", "a1.jar", &jar()), item(&source, "b", "b.jar", &jar())], &source).unwrap();
        let swapped = add(&root, "my-pack", vec![item(&source, "a", "a2.jar", &jar())], &source).unwrap();

        assert_eq!(swapped.content.len(), 2);
        assert!(!mods.join("a1.jar").exists() && mods.join("a2.jar").exists());
        assert_eq!(list(&root)[0], swapped);

        assert_eq!(remove(&root, "my-pack", "a").unwrap().content.len(), 1);
        assert_eq!(fs::read_dir(&mods).unwrap().count(), 1);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn puts_ice_only_in_iceberg() {

        let root = root("ice");

        create(&root, "ours", "1.21.11", "Iceberg").unwrap();
        create(&root, "plain", "1.21.11", "Fabric").unwrap();

        let ours = || pick(&root, Some("ours"), "1.21.11", "Iceberg");

        let jar = ice("1.21.11").unwrap();

        assert_eq!(fs::read(root.join("ours/mods/ice.jar")).unwrap(), jar);
        assert!(jar.starts_with(b"PK") && !root.join("plain/mods").exists());

        fs::write(root.join("ours/mods/ice.jar"), "old").unwrap();

        assert_eq!(ours().unwrap(), root.join("ours"));
        assert_eq!(fs::read(root.join("ours/mods/ice.jar")).unwrap(), jar);
        assert_eq!(pick(&root, None, "1.21.11", "Iceberg").unwrap(), root.join("1.21.11-iceberg"));
        assert_eq!(pick(&root, None, "1.21.11", "Iceberg").unwrap(), root.join("1.21.11-iceberg"));
        assert_eq!(pick(&root, None, "1.21.11", "Vanilla").unwrap(), root.join("1.21.11"));
        assert!(pick(&root, Some("ours"), "1.21.11", "Fabric").is_err() && pick(&root, Some("../ours"), "1.21.11", "Iceberg").is_err());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn gives_every_version_its_own_ice() {

        let drop = |game: &str| ice(game).and_then(|jar| ICE.iter().find(|(_, all)| *all == jar)).map(|(drop, _)| *drop);

        for (game, wanted) in [("1.21", "1.21"), ("1.21.1", "1.21"), ("1.21.3", "1.21.2"), ("1.21.8", "1.21.6"), ("1.21.10", "1.21.9"), ("1.21.11", "1.21.11"), ("26.1.2", "26.1"), ("26.4.1", "26.4")] {
            assert_eq!(drop(game), Some(wanted), "{game}");
        }

        assert!(["1.20.6", "26.5", "27.1", "26w14a", "1.21-pre1", ""].iter().all(|game| ice(game).is_none()));
        assert!(ICE.iter().all(|(_, jar)| jar.starts_with(b"PK")));
    }

    #[test]
    fn renames_duplicates_and_deletes() {

        let root = root("manage");
        let main = default(&root, "1.21.11", "Iceberg").unwrap();

        assert_eq!((main.name.as_str(), main.own), ("1.21.11 Iceberg", false));
        assert_eq!(rename(&root, &main.id, "  Main   1.21.11 ").unwrap().name, "Main 1.21.11");
        assert_eq!(default(&root, "1.21.11", "Iceberg").unwrap(), read(&root, &main.id).unwrap());

        fs::create_dir_all(root.join("1.21.11-iceberg/saves/World")).unwrap();
        fs::create_dir_all(root.join("1.21.11-iceberg/logs")).unwrap();
        fs::write(root.join("1.21.11-iceberg/saves/World/level.dat"), "world").unwrap();

        let copied = duplicate(&root, &main.id, "PvP").unwrap();

        assert_eq!((copied.id.as_str(), copied.own), ("pvp", true));
        assert_eq!(fs::read_to_string(root.join("pvp/saves/World/level.dat")).unwrap(), "world");
        assert!(root.join("pvp/mods/ice.jar").exists() && !root.join("pvp/logs").exists());
        assert_eq!(duplicate(&root, "pvp", "PvP").unwrap().id, "pvp-2");
        assert_eq!(list(&root).len(), 3);

        let bin = |folder: &Path| fs::remove_dir_all(folder).map_err(|e| e.to_string());

        assert!(discard(&root, &main.id, &bin).is_err() && discard(&root, "nothing", &bin).is_err());

        #[cfg(windows)]
        {

            let held = fs::File::open(root.join("pvp/mods/ice.jar")).unwrap();

            assert!(discard(&root, "pvp", &bin).is_err() && root.join("pvp/instance.json").exists());
            drop(held);
        }

        discard(&root, "pvp", &bin).unwrap();
        assert!(!root.join("pvp").exists() && root.join("pvp-2").exists());
        assert_eq!(rename(&root, &main.id, " ").unwrap().name, "1.21.11 Iceberg");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "puts a folder in the real Recycle Bin"]
    fn recycles() {

        let root = root("iceberg-bin-check");

        create(&root, "Bin check", "1.21.11", "Fabric").unwrap();
        discard(&root, "bin-check", &recycle).unwrap();
        assert!(!root.join("bin-check").exists());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn leaves_nothing_behind_on_a_bad_download() {

        let root = root("bad");
        let source = serve(2);

        create(&root, "a", "1.21", "Fabric").unwrap();

        assert!(add(&root, "a", vec![item(&source, "ok", "ok.jar", &jar()), item(&source, "bad", "bad.jar", "00")], &source).is_err());
        assert_eq!(fs::read_dir(root.join("a/mods")).unwrap().count(), 0);
        assert!(add(&root, "a", vec![item("http://elsewhere/", "x", "x.jar", &jar())], &source).is_err());
        assert!(add(&root, "a", vec![item(&source, "x", "../x.jar", &jar())], &source).is_err());
        assert!(add(&root, "../a", vec![], &source).is_err());
        assert!(read(&root, "a").unwrap().content.is_empty());

        fs::remove_dir_all(root).unwrap();
    }
}