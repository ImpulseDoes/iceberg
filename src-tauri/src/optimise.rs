use crate::{
    instances,
    launch::{plan, wants, Game, Roots, LOADER},
    loaders,
};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Duration,
};

const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const WORKERS: usize = 8;
const CLUSTER: u64 = 4096;

pub fn optimise(roots: &Roots, ready: &Game, java: &str) {

    let root = &roots.ours;

    let _ = unused(roots, ready, java);

    sweep(&root.join("cache"), WEEK, &|name| name.ends_with(".part"));

    for (folder, game, loader) in instances::folders(&root.join("instances")) {
        instance(&folder, &game, &loader);
    }

    let natives = root.join("versions").join(&ready.id).join("natives");

    sweep(&natives, Duration::ZERO, &|name| name.starts_with("jna"));

    let mut files: Vec<_> = ready.files.iter().filter(|f| f.squeeze).map(|f| f.path.clone()).collect();

    files.extend(fs::read_dir(natives).into_iter().flatten().flatten().map(|e| e.path()));

    squeeze(&files);
}

fn unused(roots: &Roots, ready: &Game, java: &str) -> Result<(), String> {

    let root = &roots.ours;
    let mut keep = HashSet::new();

    let mut need = |game: &Game| {

        keep.extend(game.files.iter().map(|f| f.path.clone()));
        keep.insert(root.join(format!("assets/indexes/{}.json", game.assets)));

        if java.is_empty() {
            keep.insert(root.join(format!("runtime/{}.json", wants(&game.profile, &game.vanilla)["javaVersion"]["component"].as_str().unwrap_or("jre-legacy"))));
        }
    };

    let versions = root.join("versions");

    let folders = instances::folders(&root.join("instances"));
    let used: HashSet<_> = folders.iter().map(|(_, game, loader)| loaders::id(game, loader)).chain([ready.id.clone()]).collect();

    forget(&versions, &used);

    let versions: Vec<_> = fs::read_dir(versions).map_err(|e| e.to_string())?.flatten().collect();

    for entry in &versions {

        let id = entry.file_name().to_string_lossy().into_owned();
        let (game, loader) = loaders::split(&id);

        if id == ready.id {
            need(ready);
        } else if used.contains(&id) && entry.path().join(format!("{id}.json")).exists() {
            need(&plan(roots, game, loader, java)?);
        }
    }

    let keep: HashSet<PathBuf> = keep.into_iter().map(|p| p.components().collect()).collect();

    for folder in ["libraries", "bundled", "assets/objects", "assets/indexes", "runtime"] {
        tidy(&root.join(folder).components().collect::<PathBuf>(), &keep);
    }

    for entry in versions {
        sweep(&entry.path(), Duration::ZERO, &|name| name.ends_with(".part") || (name.ends_with(".jar") && !keep.contains(&entry.path().join(name))));
    }

    Ok(())
}

fn forget(versions: &Path, used: &HashSet<String>) {

    let games: HashSet<_> = used.iter().map(|id| loaders::split(id).0).collect();

    for entry in fs::read_dir(versions).into_iter().flatten().flatten() {

        let id = entry.file_name().to_string_lossy().into_owned();

        if !used.contains(&id) && !games.contains(id.as_str()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn instance(folder: &Path, game: &str, loader: &str) {

    let fabric = folder.join(".fabric");
    let current = format!("minecraft-{game}-{LOADER}");

    sweep(folder, WEEK, &|name| name.starts_with("hs_err_pid") || name.starts_with("replay_pid"));
    sweep(&folder.join("logs"), WEEK, &|name| name.ends_with(".log.gz"));
    sweep(&folder.join("crash-reports"), WEEK, &|name| name.starts_with("crash-"));
    sweep(&fabric.join("processedMods"), WEEK, &|name| name.ends_with(".jar"));

    for name in ["mods", "resourcepacks", "shaderpacks"] {
        sweep(&folder.join(name), WEEK, &|name| name.ends_with(".part"));
    }

    if loader != "Iceberg" {
        return;
    }

    for entry in fs::read_dir(fabric.join("remappedJars")).into_iter().flatten().flatten() {
        if entry.file_name() != current.as_str() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn sweep(folder: &Path, age: Duration, junk: &dyn Fn(&str) -> bool) {

    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {

        let old = |m: fs::Metadata| m.is_file() && (age.is_zero() || m.modified().is_ok_and(|t| t.elapsed().is_ok_and(|e| e > age)));

        if junk(&entry.file_name().to_string_lossy()) && entry.metadata().is_ok_and(old) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn tidy(folder: &Path, keep: &HashSet<PathBuf>) {

    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {

        let path = entry.path();

        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            tidy(&path, keep);
            let _ = fs::remove_dir(&path);
        } else if !keep.contains(&path) {
            let _ = fs::remove_file(&path);
        }
    }
}

fn squeeze(files: &[PathBuf]) {

    let next = AtomicUsize::new(0);

    std::thread::scope(|s| {
        for _ in 0..WORKERS.min(files.len()) {
            s.spawn(|| {
                while let Some(file) = files.get(next.fetch_add(1, Relaxed)) {
                    if file.metadata().is_ok_and(|m| m.is_file() && m.len() > CLUSTER) && !squeezed(file) {
                        compress(file);
                    }
                }
            });
        }
    });
}

#[cfg(windows)]
fn squeezed(file: &Path) -> bool {

    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{WofIsExternalFile, FILE_PROVIDER_COMPRESSION_LZX, WOF_FILE_COMPRESSION_INFO_V1, WOF_PROVIDER_FILE};

    let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let mut info = WOF_FILE_COMPRESSION_INFO_V1 { Algorithm: u32::MAX, Flags: 0 };
    let (mut outside, mut provider, mut size) = (0, 0, size_of_val(&info) as u32);

    let result = unsafe { WofIsExternalFile(path.as_ptr(), &mut outside, &mut provider, (&raw mut info).cast(), &mut size) };

    result == 0 && outside != 0 && provider == WOF_PROVIDER_FILE && info.Algorithm == FILE_PROVIDER_COMPRESSION_LZX
}

#[cfg(windows)]
fn compress(file: &Path) -> bool {

    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::{
        Foundation::GENERIC_READ,
        Storage::FileSystem::{WofSetFileDataLocation, FILE_PROVIDER_COMPRESSION_LZX, FILE_WRITE_ATTRIBUTES, WOF_FILE_COMPRESSION_INFO_V1, WOF_PROVIDER_FILE},
    };

    let Ok(open) = fs::OpenOptions::new().access_mode(GENERIC_READ | FILE_WRITE_ATTRIBUTES).open(file) else { return false };
    let info = WOF_FILE_COMPRESSION_INFO_V1 { Algorithm: FILE_PROVIDER_COMPRESSION_LZX, Flags: 0 };

    unsafe { WofSetFileDataLocation(open.as_raw_handle(), WOF_PROVIDER_FILE, (&raw const info).cast(), size_of_val(&info) as u32) == 0 }
}

#[cfg(not(windows))]
fn squeezed(_: &Path) -> bool {
    true
}

#[cfg(not(windows))]
fn compress(_: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn folder(name: &str) -> PathBuf {

        let dir = std::env::temp_dir().join(format!("iceberg-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        fs::create_dir_all(&dir).unwrap();

        dir
    }

    fn put(path: PathBuf, days: u64) -> PathBuf {

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "x").unwrap();
        fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60)).unwrap();

        path
    }

    #[test]
    fn leaves_everything_the_player_made() {

        let dir = folder("instance");

        let junk = ["logs/2020-01-01-1.log.gz", "crash-reports/crash-1.txt", "hs_err_pid1.log", "mods/a.jar.part", ".fabric/processedMods/a.jar", ".fabric/remappedJars/minecraft-1.0-0.1/a.jar"];
        let current = format!(".fabric/remappedJars/minecraft-1.21.11-{LOADER}/a.jar");
        let mine = ["saves/World/level.dat", "saves/World/logs/a.log.gz", "screenshots/a.png", "mods/a.jar", "resourcepacks/a.zip", "config/a.json", "options.txt", "servers.dat", "logs/latest.log", &current];

        let junk = junk.map(|p| put(dir.join(p), 30));
        let mine = mine.map(|p| put(dir.join(p), 900));
        let fresh = put(dir.join("logs/2020-01-02-1.log.gz"), 1);

        instance(&dir, "1.21.11", "Iceberg");

        assert!(junk.iter().all(|p| !p.exists()));
        assert!(mine.iter().all(|p| p.exists()) && fresh.exists());

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tidies_only_what_nothing_needs() {

        let dir = folder("tidy");
        let good = put(dir.join("a/good"), 0);

        put(dir.join("b/c/old"), 0);
        tidy(&dir, &HashSet::from([good.clone()]));

        assert!(good.exists() && !dir.join("b").exists());

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn forgets_versions_no_instance_uses() {

        let dir = folder("versions");

        for id in ["1.21.4", "1.21.4-iceberg", "1.21.11", "1.21.11-iceberg", "1.21.11-forge", "26.4.1", "26.4.1-neoforge"] {
            put(dir.join(id).join("a.json"), 0);
        }

        forget(&dir, &HashSet::from(["1.21.11-iceberg".to_owned(), "26.4.1-neoforge".to_owned()]));

        assert!(!dir.join("1.21.4").exists() && !dir.join("1.21.4-iceberg").exists() && !dir.join("1.21.11-forge").exists());
        assert!(["1.21.11", "1.21.11-iceberg", "26.4.1", "26.4.1-neoforge"].iter().all(|id| dir.join(id).exists()));

        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn squeezes_without_changing_a_byte() {

        let dir = folder("squeeze");
        let file = dir.join("words");
        let text = "iceberg ".repeat(50_000);

        fs::write(&file, &text).unwrap();
        squeeze(&[file.clone(), dir.join("gone")]);

        assert!(squeezed(&file));
        assert_eq!(fs::read_to_string(&file).unwrap(), text);

        fs::remove_dir_all(dir).unwrap();
    }
}