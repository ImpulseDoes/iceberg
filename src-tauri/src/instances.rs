use crate::home::{home, store};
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
const ICE: &[u8] = include_bytes!("../../src/vendor/ice/ice.jar");
const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];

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
    id: String,
    name: String,
    game: String,
    loader: String,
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

fn list(root: &Path) -> Vec<Instance> {

    let mut all: Vec<_> = fs::read_dir(root).into_iter().flatten().flatten().filter_map(|e| read(root, e.file_name().to_str()?).ok()).collect();

    all.sort_by_key(|i| i.name.to_lowercase());

    all
}

pub fn folders(root: &Path) -> Vec<(PathBuf, String)> {
    list(root).into_iter().map(|i| (root.join(i.id), i.game)).collect()
}

fn create(root: &Path, name: &str, game: &str, loader: &str) -> Result<Instance, String> {

    let name = name.trim();
    let slug = slug(name);

    if name.is_empty() {
        return Err("Give the instance a name.".into());
    }

    fs::create_dir_all(root).map_err(|e| e.to_string())?;

    for n in 1.. {

        let id = if n == 1 { slug.clone() } else { format!("{slug}-{n}") };

        match fs::create_dir(root.join(&id)) {
            Ok(()) => {

                let instance = Instance { id, name: name.into(), game: game.into(), loader: loader.into(), content: Vec::new() };

                write(root, &instance)?;

                equip(&root.join(&instance.id), loader)?;

                return Ok(instance);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Could not create the instance: {e}")),
        }
    }

    unreachable!()
}

fn equip(folder: &Path, loader: &str) -> Result<(), String> {

    let mods = folder.join("mods");
    let jar = mods.join("ice.jar");

    if loader != "Iceberg" || fs::read(&jar).is_ok_and(|old| old == ICE) {
        return Ok(());
    }

    fs::create_dir_all(&mods).and_then(|_| fs::write(&jar, ICE)).map_err(|e| format!("Could not add Ice: {e}"))
}

pub fn pick(root: &Path, game: &str, loader: &str) -> Result<PathBuf, String> {

    let name = format!("{game} {loader}");
    let fitting: Vec<_> = list(root).into_iter().filter(|i| i.game == game && i.loader == loader).collect();
    let known = fitting.iter().find(|i| i.id == slug(&name)).or(fitting.first()).map(|i| i.id.clone());

    let folder = root.join(match known {
        Some(id) => id,
        None => create(root, &name, game, loader)?.id,
    });

    equip(&folder, loader)?;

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

#[tauri::command]
pub fn create_instance(app: tauri::AppHandle, name: String, game: String, loader: String) -> Result<Instance, String> {
    create(&home(&app)?.join("instances"), &name, &game, &loader)
}

#[tauri::command]
pub async fn add_content(app: tauri::AppHandle, id: String, items: Vec<Download>) -> Result<Instance, String> {

    tauri::async_runtime::spawn_blocking(move || {

        let _gate = gate();

        add(&home(&app)?.join("instances"), &id, items, CDN)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn remove_content(app: tauri::AppHandle, id: String, project: String) -> Result<Instance, String> {

    tauri::async_runtime::spawn_blocking(move || {

        let _gate = gate();

        remove(&home(&app)?.join("instances"), &id, &project)
    })
    .await
    .map_err(|e| e.to_string())?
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

        assert_eq!(fs::read(root.join("ours/mods/ice.jar")).unwrap(), ICE);
        assert!(ICE.starts_with(b"PK") && !root.join("plain/mods").exists());

        fs::write(root.join("ours/mods/ice.jar"), "old").unwrap();

        assert_eq!(pick(&root, "1.21.11", "Iceberg").unwrap(), root.join("ours"));
        assert_eq!(fs::read(root.join("ours/mods/ice.jar")).unwrap(), ICE);
        assert_eq!(pick(&root, "1.21.11", "Quilt").unwrap(), root.join("1.21.11-quilt"));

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