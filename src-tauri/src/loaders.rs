use crate::{
    archive::{Archive, LIMIT},
    download::{self, inside, File},
    home::store,
    launch::{self, libraries, maven, Roots},
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const ALL: [&str; 5] = ["Iceberg", "NeoForge", "Fabric", "Quilt", "Forge"];
const FABRIC: &str = "https://meta.fabricmc.net/v2/versions/loader";
const QUILT: &str = "https://meta.quiltmc.org/v3/versions/loader";
const NEOFORGE: &str = "https://maven.neoforged.net";
const FORGE: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const PROMOTIONS: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const MOJANG: [&str; 3] = ["org.lwjgl", "net.java.jinput", "net.java.jutils"];

pub type Say<'a> = &'a (dyn Fn(&'static str, Option<u64>) + Sync);

pub struct Base {
    pub java: PathBuf,
    pub client: PathBuf,
}

pub fn id(game: &str, loader: &str) -> String {
    if loader == "Vanilla" { game.into() } else { format!("{game}-{}", loader.to_lowercase()) }
}

pub fn split(id: &str) -> (&str, &'static str) {
    ALL.iter().find_map(|l| Some((id.strip_suffix(&l.to_lowercase())?.strip_suffix('-')?, *l))).unwrap_or((id, "Vanilla"))
}

pub fn patched(loader: &str) -> bool {
    matches!(loader, "Forge" | "NeoForge")
}

fn file(root: &Path, game: &str, loader: &str) -> Result<PathBuf, String> {

    let id = id(game, loader);

    inside(root, &format!("versions/{id}/{id}.json"))
}

pub fn read(root: &Path, game: &str, loader: &str) -> Result<Value, String> {

    let text = fs::read_to_string(file(root, game, loader)?).map_err(|_| format!("{loader} for {game} isn't installed."))?;

    serde_json::from_str(&text).map_err(|e| format!("The {loader} profile for {game} is damaged: {e}"))
}

pub fn made(root: &Path, profile: &Value) -> Result<Vec<File>, String> {
    profile["made"].as_array().into_iter().flatten().map(|f| File::new(f, inside(&root.join("libraries"), f["path"].as_str().unwrap_or_default())?)).collect()
}

fn touched(mods: &Path, profile: &Path) -> bool {

    let time = |path: &Path| path.metadata().and_then(|m| m.modified()).ok();

    time(mods).is_some_and(|t| time(profile).is_none_or(|p| t > p))
}

pub fn ready(roots: &Roots, game: &str, loader: &str, mods: &Path, base: &dyn Fn() -> Result<Base, String>, say: Say) -> Result<(), String> {

    let root = &roots.ours;
    let path = file(root, game, loader)?;
    let known = read(root, game, loader).ok().filter(|p| made(root, p).is_ok_and(|all| all.iter().all(File::ready)));

    if known.is_some() && !touched(mods, &path) {
        return Ok(());
    }

    let keep = |profile: &Value| {

        fs::create_dir_all(path.parent().unwrap_or(root)).map_err(|e| e.to_string())?;
        store(&path, &serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?)
    };

    let fetch = || -> Result<Value, String> {

        let build = newest(game, loader)?;

        if let Some(same) = known.as_ref().filter(|p| p["build"] == build) {
            return Ok(same.clone());
        }

        let mut profile = match loader {
            "Fabric" => get(&format!("{FABRIC}/{game}/{build}/profile/json"))?,
            "Quilt" => get(&format!("{QUILT}/{game}/{build}/profile/json"))?,
            _ => install(roots, game, loader, &build, &base()?, say)?,
        };

        profile["id"] = json!(id(game, loader));
        profile["inheritsFrom"] = json!(game);
        profile["build"] = json!(build);

        Ok(profile)
    };

    match fetch() {
        Ok(profile) => keep(&profile),
        Err(_) if known.is_some() => Ok(()),
        Err(e) => Err(e),
    }
}

fn text(url: &str) -> Result<String, String> {

    let site = url.split('/').nth(2).unwrap_or(url);

    download::agent().get(url).call().map_err(|e| e.to_string()).and_then(|r| r.into_string().map_err(|e| e.to_string())).map_err(|e| format!("Could not reach {site}: {e}"))
}

fn get(url: &str) -> Result<Value, String> {
    serde_json::from_str(&text(url)?).map_err(|e| format!("{url} sent something unreadable: {e}"))
}

fn order(version: &str) -> (bool, Vec<u64>) {
    (!version.contains('-'), version.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect())
}

fn latest<'a>(all: impl Iterator<Item = &'a str>) -> Option<String> {
    all.max_by_key(|v| order(v)).map(String::from)
}

fn series(game: &str) -> Option<String> {

    let parts: Vec<u32> = game.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;

    match parts[..] {
        [1, drop] => Some(format!("{drop}.0.")),
        [1, drop, patch] => Some(format!("{drop}.{patch}.")),
        [year, drop] => Some(format!("{year}.{drop}.0.")),
        [year, drop, patch] => Some(format!("{year}.{drop}.{patch}.")),
        _ => None,
    }
}

fn newest(game: &str, loader: &str) -> Result<String, String> {

    let none = || format!("{loader} has no version for {game}.");

    match loader {
        "Fabric" => {

            let all = get(&format!("{FABRIC}/{game}"))?;
            let all: Vec<_> = all.as_array().into_iter().flatten().map(|l| &l["loader"]).collect();

            all.iter().find(|l| l["stable"] == true).or(all.first()).and_then(|l| l["version"].as_str()).map(String::from).ok_or_else(none)
        }
        "Quilt" => latest(get(&format!("{QUILT}/{game}"))?.as_array().into_iter().flatten().filter_map(|l| l["loader"]["version"].as_str())).ok_or_else(none),
        "NeoForge" => {

            let series = series(game).ok_or_else(none)?;
            let all = get(&format!("{NEOFORGE}/api/maven/versions/releases/net/neoforged/neoforge"))?;

            latest(all["versions"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|v| v.starts_with(&series) && !v.contains('+'))).ok_or_else(none)
        }
        "Forge" => {

            let promotions = get(PROMOTIONS)?;
            let build = ["latest", "recommended"].iter().find_map(|kind| promotions["promos"][format!("{game}-{kind}")].as_str()).ok_or_else(none)?;
            let name = format!("{game}-{build}");
            let all = text(&format!("{FORGE}/maven-metadata.xml"))?;

            named(&all, &name).ok_or_else(none)
        }
        _ => Err(none()),
    }
}

fn named(list: &str, name: &str) -> Option<String> {

    let mut all = list.split("<version>").skip(1).filter_map(|part| part.split('<').next());

    all.find(|v| v.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))).map(String::from)
}

fn install(roots: &Roots, game: &str, loader: &str, build: &str, base: &Base, say: Say) -> Result<Value, String> {

    let desk = roots.ours.join(format!("cache/install-{}", std::process::id()));
    let _ = fs::remove_dir_all(&desk);

    fs::create_dir_all(&desk).map_err(|e| e.to_string())?;

    let url = if loader == "Forge" { format!("{FORGE}/{build}/forge-{build}-installer.jar") } else { format!("{NEOFORGE}/releases/net/neoforged/neoforge/{build}/neoforge-{build}-installer.jar") };
    let done = work(roots, game, &url, &desk, base, say).map_err(|e| format!("Could not install {loader} {build}: {e}"));
    let _ = fs::remove_dir_all(&desk);

    done
}

fn parse(jar: &mut Archive, name: &str) -> Result<Value, String> {

    let bytes = jar.read(name.trim_start_matches('/'), LIMIT).ok_or_else(|| format!("the installer has no {name}."))?;

    serde_json::from_slice(&bytes).map_err(|e| format!("{name} is damaged: {e}"))
}

fn output(libraries: &Path, path: &str) -> Result<Value, String> {

    let file = inside(libraries, path)?;
    let size = file.metadata().map_err(|_| format!("{path} was never made."))?.len();

    Ok(json!({ "path": path, "url": "", "sha1": download::hash(&file), "size": size }))
}

fn work(roots: &Roots, game: &str, url: &str, desk: &Path, base: &Base, say: Say) -> Result<Value, String> {

    let root = &roots.ours;
    let shelf = root.join("libraries");
    let installer = desk.join("installer.jar");
    let sum = text(&format!("{url}.sha1")).ok().map(|t| t.trim().to_lowercase()).filter(|t| t.len() == 40 && t.bytes().all(|b| b.is_ascii_hexdigit()));
    let count = |done: u64, total: u64| say("Downloading", Some(done.min(total) * 100 / total.max(1)));

    say("Installing", None);
    download::all(&[File { url: url.into(), path: installer.clone(), sha1: sum, size: None, squeeze: false }], &|_, _| ())?;

    let mut jar = Archive::open(&installer, &|_| true).ok_or("the installer is damaged.")?;
    let setup = parse(&mut jar, "install_profile.json")?;

    if setup["versionInfo"].is_object() {
        return old(&mut jar, &setup, &shelf);
    }

    let mut version = parse(&mut jar, setup["json"].as_str().unwrap_or("version.json"))?;
    let mut files = libraries(&shelf, &version, &Value::Null)?;
    let mut made: Vec<String> = files.iter().filter(|f| f.url.is_empty()).filter_map(|f| relative(&shelf, &f.path)).collect();

    let tools = tools(&setup);

    for library in setup["libraries"].as_array().into_iter().flatten() {

        let artifact = &library["downloads"]["artifact"];
        let path = artifact["path"].as_str().unwrap_or_default();

        files.push(File::new(artifact, inside(&shelf, path)?)?);

        if path.ends_with(".jar") && !tools.contains(library["name"].as_str().unwrap_or_default()) {
            made.push(path.into());
        }
    }

    for file in &files {

        let path = relative(&shelf, &file.path).unwrap_or_default();
        let packed = format!("maven/{path}");

        if jar.has(&packed) && !file.same(&file.path) {
            jar.unpack(&packed, &file.path)?;
        } else {
            file.link(&roots.theirs.join("libraries").join(path));
        }
    }

    files.retain(|f| !f.url.is_empty());
    download::all(&files, &count)?;
    say("Installing", None);

    let path = |name: &str| maven(name).ok_or_else(|| format!("{name} isn't a library Iceberg understands.")).map(|(_, path)| path);
    let show = |path: &Path| path.to_string_lossy().into_owned();
    let mut values = HashMap::from([
        ("SIDE".to_owned(), "client".to_owned()),
        ("MINECRAFT_JAR".into(), show(&base.client)),
        ("MINECRAFT_VERSION".into(), game.into()),
        ("ROOT".into(), show(root)),
        ("INSTALLER".into(), show(&installer)),
        ("LIBRARY_DIR".into(), show(&shelf)),
    ]);

    for (key, value) in setup["data"].as_object().into_iter().flatten() {

        let value = value["client"].as_str().unwrap_or_default();

        values.insert(key.clone(), if let Some(name) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {

            let path = path(name)?;
            let file = inside(&shelf, &path)?;

            if path.ends_with(".jar") {
                made.push(path);
            }

            show(&file)
        } else if let Some(text) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
            text.into()
        } else {

            let file = inside(desk, value.trim_start_matches('/'))?;

            jar.unpack(value.trim_start_matches('/'), &file)?;
            show(&file)
        });
    }

    let fill = |text: &str| -> Result<String, String> {

        if let Some(name) = text.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
            return Ok(show(&inside(&shelf, &path(name)?)?));
        }

        Ok(values.iter().fold(text.to_owned(), |text, (key, value)| text.replace(&format!("{{{key}}}"), value)).trim_matches('\'').to_owned())
    };

    let mut java = base.java.clone();
    let steps: Vec<_> = setup["processors"].as_array().into_iter().flatten().filter(|p| p["sides"].as_array().is_none_or(|s| s.iter().any(|s| s == "client"))).collect();

    for (n, step) in steps.iter().enumerate() {

        say("Installing", Some(n as u64 * 100 / steps.len() as u64));

        let outputs: Vec<(PathBuf, String)> = step["outputs"].as_object().into_iter().flatten().map(|(file, sum)| Ok((fill(file)?.into(), fill(sum.as_str().unwrap_or_default())?))).collect::<Result<_, String>>()?;
        let good = |(file, sum): &(PathBuf, String)| download::hash(file).as_ref() == Some(sum);

        if !outputs.is_empty() && outputs.iter().all(good) {
            continue;
        }

        let tool = inside(&shelf, &path(step["jar"].as_str().unwrap_or_default())?)?;
        let mut classpath = vec![show(&tool)];

        for name in step["classpath"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            classpath.push(show(&inside(&shelf, &path(name)?)?));
        }

        let arguments: Vec<_> = step["args"].as_array().into_iter().flatten().filter_map(Value::as_str).map(fill).collect::<Result<_, _>>()?;

        for file in made.iter().map(|p| shelf.join(p)).chain(outputs.iter().map(|(file, _)| file.clone())) {
            fs::create_dir_all(file.parent().unwrap_or(&shelf)).map_err(|e| e.to_string())?;
        }

        let main = main(&tool)?;

        let attempt = |java: &Path| {

            for (file, _) in &outputs {
                let _ = fs::remove_file(file);
                let _ = fs::remove_file(format!("{}.cache", file.display()));
            }

            run(java, desk, &classpath, &main, &arguments)?;

            let Some((file, _)) = outputs.iter().find(|o| !good(o)) else { return Ok(()) };

            Err(format!("{} came out wrong. Try again.", file.file_name().unwrap_or_default().to_string_lossy()))
        };

        if attempt(&java).is_err() {

            java = launch::spare(roots, &count)?;
            attempt(&java)?;
        }
    }

    made.sort();
    made.dedup();
    made.retain(|path| shelf.join(path).is_file());
    version["made"] = made.iter().map(|path| output(&shelf, path)).collect::<Result<_, _>>()?;

    Ok(version)
}

fn tools(setup: &Value) -> HashSet<&str> {
    setup["processors"].as_array().into_iter().flatten().flat_map(|p| p["classpath"].as_array().into_iter().flatten().chain([&p["jar"]])).filter_map(Value::as_str).collect()
}

fn relative(shelf: &Path, file: &Path) -> Option<String> {
    file.strip_prefix(shelf).ok().map(|p| p.to_string_lossy().replace('\\', "/"))
}

fn main(jar: &Path) -> Result<String, String> {

    let bytes = Archive::open(jar, &|name| name == "META-INF/MANIFEST.MF").and_then(|mut jar| jar.read("META-INF/MANIFEST.MF", 1 << 20)).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n").replace("\n ", "");
    let name = text.lines().find_map(|l| l.strip_prefix("Main-Class:"));

    name.map(|n| n.trim().to_owned()).ok_or_else(|| format!("{} can't be run.", jar.file_name().unwrap_or_default().to_string_lossy()))
}

fn run(java: &Path, desk: &Path, classpath: &[String], main: &str, arguments: &[String]) -> Result<(), String> {

    let mut command = Command::new(java);

    command.arg("-cp").arg(classpath.join(if cfg!(windows) { ";" } else { ":" })).arg(main).args(arguments).current_dir(desk).stdin(Stdio::null());

    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);

    let end = command.output().map_err(|e| format!("Java would not start: {e}"))?;

    if end.status.success() {
        return Ok(());
    }

    let text = [end.stdout, end.stderr].map(|t| String::from_utf8_lossy(&t).into_owned()).concat();
    let reason = text.lines().rfind(|l| l.contains("Exception") || l.contains("Error")).or(text.lines().last()).unwrap_or("it gave no reason");

    Err(format!("{main} failed, {}", reason.trim()))
}

fn old(jar: &mut Archive, setup: &Value, shelf: &Path) -> Result<Value, String> {

    let mut version = setup["versionInfo"].clone();
    let name = setup["install"]["path"].as_str().unwrap_or_default();
    let (_, path) = maven(name).ok_or("the installer names no library.")?;

    jar.unpack(setup["install"]["filePath"].as_str().unwrap_or_default(), &inside(shelf, &path)?)?;

    let forge = output(shelf, &path)?;
    let mut list = vec![json!({ "name": name, "downloads": { "artifact": forge } })];

    for library in setup["versionInfo"]["libraries"].as_array().into_iter().flatten() {

        let own = library["name"].as_str().unwrap_or_default();

        if own == name || library["clientreq"] == false || library["natives"].is_object() || MOJANG.iter().any(|m| own.starts_with(m)) {
            continue;
        }

        let site = library["url"].as_str().unwrap_or("https://libraries.minecraft.net").replacen("http://", "https://", 1);

        list.push(json!({ "name": own, "url": site }));
    }

    version["libraries"] = json!(list);
    version["made"] = json!([forge]);

    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::zip;

    #[test]
    fn names_every_version_folder() {

        for loader in ALL.iter().chain(&["Vanilla"]) {
            assert_eq!(split(&id("1.21.11", loader)), ("1.21.11", *loader));
        }

        assert_eq!(split("1.14.4-rc-1"), ("1.14.4-rc-1", "Vanilla"));
        assert_eq!(id("26.4.1", "NeoForge"), "26.4.1-neoforge");
    }

    #[test]
    fn picks_the_newest_build() {

        assert_eq!(latest(["0.20.0-beta.9", "0.9.0", "0.24.0", "0.30.0-beta.1"].into_iter()).unwrap(), "0.24.0");
        assert_eq!(latest(["26.4.1.4-beta", "26.4.1.12-beta", "26.4.1.5-beta"].into_iter()).unwrap(), "26.4.1.12-beta");
        assert_eq!(["1.21", "1.21.11", "26.1", "26.4.1", "26w14a"].map(series), [Some("21.0.".into()), Some("21.11.".into()), Some("26.1.0.".into()), Some("26.4.1.".into()), None]);

        let list = "<version>1.8.9-11.15.1.23180</version><version>1.8.9-11.15.1.2318-1.8.9</version><version>1.20.1-47.4.32</version>";

        assert_eq!(named(list, "1.8.9-11.15.1.2318").unwrap(), "1.8.9-11.15.1.2318-1.8.9");
        assert_eq!(named(list, "1.20.1-47.4.32").unwrap(), "1.20.1-47.4.32");
        assert!(named(list, "1.20.1-47.4.3").is_none());
    }

    #[test]
    fn knows_tools_from_parts_of_the_game() {

        let setup = json!({ "processors": [{ "jar": "a:tool:1", "classpath": ["a:help:1"] }], "libraries": [{ "name": "net.neoforged:neoforge:21.11.48:universal" }] });

        assert_eq!(tools(&setup), HashSet::from(["a:tool:1", "a:help:1"]));
        assert!(tools(&json!({})).is_empty());
    }

    #[test]
    fn unpacks_an_old_installer() {

        let dir = std::env::temp_dir().join(format!("iceberg-test-{}-old-forge", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        fs::create_dir_all(&dir).unwrap();

        let setup = json!({
            "install": { "path": "net.minecraftforge:forge:1.7.10-10", "filePath": "forge-universal.jar" },
            "versionInfo": { "mainClass": "Launch", "minecraftArguments": "--tweakClass X", "libraries": [
                { "name": "net.minecraftforge:forge:1.7.10-10", "url": "http://files/" },
                { "name": "lzma:lzma:0.0.1" },
                { "name": "org.scala-lang:scala-library:2.11.1", "url": "http://maven/", "clientreq": true },
                { "name": "only:server:1", "clientreq": false },
                { "name": "org.lwjgl.lwjgl:lwjgl:2.9.0" },
            ] },
        });

        fs::write(dir.join("installer.jar"), zip(&[("forge-universal.jar", "forge"), ("META-INF/MANIFEST.MF", "Main-Class: net.minecraft\r\n forge.Installer\r\n")])).unwrap();

        let shelf = dir.join("libraries");
        let version = old(&mut Archive::open(&dir.join("installer.jar"), &|_| true).unwrap(), &setup, &shelf).unwrap();
        let files = libraries(&shelf, &version, &Value::Null).unwrap();

        assert_eq!(files.iter().map(|f| f.url.as_str()).collect::<Vec<_>>(), ["", "https://libraries.minecraft.net/lzma/lzma/0.0.1/lzma-0.0.1.jar", "https://maven/org/scala-lang/scala-library/2.11.1/scala-library-2.11.1.jar"]);
        assert!(files[0].same(&shelf.join("net/minecraftforge/forge/1.7.10-10/forge-1.7.10-10.jar")));
        assert!(made(&dir, &version).unwrap()[0].ready());
        assert_eq!(main(&dir.join("installer.jar")).unwrap(), "net.minecraftforge.Installer");

        fs::remove_dir_all(dir).unwrap();
    }
}