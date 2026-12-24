use serde_json::Value;
use sha1::{Digest, Sha1};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
        Mutex,
    },
    time::{Duration, Instant},
};

const WORKERS: usize = 16;
const TRIES: usize = 3;

#[derive(Clone, Debug)]
pub struct File {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub squeeze: bool,
}

impl File {
    pub fn new(info: &Value, path: PathBuf) -> Result<Self, String> {

        let url = info["url"].as_str().ok_or_else(|| format!("{} has no download address.", path.display()))?;

        Ok(Self { url: url.into(), path, sha1: info["sha1"].as_str().map(String::from), size: info["size"].as_u64(), squeeze: false })
    }

    pub fn ready(&self) -> bool {
        self.fits(&self.path)
    }

    fn fits(&self, path: &Path) -> bool {
        path.metadata().is_ok_and(|m| m.is_file() && self.size.is_none_or(|size| m.len() == size))
    }

    pub fn same(&self, path: &Path) -> bool {
        self.fits(path) && self.sha1.is_some() && hash(path) == self.sha1
    }

    pub fn or_from(self, path: PathBuf) -> Self {
        if self.same(&path) { Self { path, ..self } } else { self }
    }

    pub fn link(&self, path: &Path) {

        if self.ready() || !self.same(path) {
            return;
        }

        if let Some(folder) = self.path.parent() {
            let _ = fs::create_dir_all(folder);
            let _ = fs::remove_file(&self.path);
            let _ = fs::hard_link(path, &self.path).or_else(|_| fs::copy(path, &self.path).map(|_| ()));
        }
    }
}

fn sum(mut from: impl Read, mut each: impl FnMut(&[u8]) -> Result<(), String>) -> Result<String, String> {

    let mut hash = Sha1::new();
    let mut chunk = vec![0; 1 << 16];

    loop {

        let n = from.read(&mut chunk).map_err(|e| e.to_string())?;

        if n == 0 {
            break;
        }

        hash.update(&chunk[..n]);
        each(&chunk[..n])?;
    }

    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn hash(path: &Path) -> Option<String> {
    fs::File::open(path).ok().and_then(|f| sum(f, |_| Ok(())).ok())
}

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .max_idle_connections_per_host(WORKERS)
        .user_agent("iceberg-client/0.1")
        .build()
}

pub fn inside(root: &Path, path: &str) -> Result<PathBuf, String> {

    let path = Path::new(path);

    if path.components().all(|c| matches!(c, Component::Normal(_))) {
        Ok(root.join(path))
    } else {
        Err(format!("{} points outside the Iceberg folder.", path.display()))
    }
}

pub fn json(file: &File) -> Result<Value, String> {

    if !file.ready() {
        fetch(&agent(), file, &|_| ())?;
    }

    let text = fs::read_to_string(&file.path).map_err(|e| e.to_string())?;

    serde_json::from_str(&text).map_err(|e| format!("{} is damaged: {e}", file.path.display()))
}

pub fn all(files: &[File], tell: &(dyn Fn(u64, u64) + Sync)) -> Result<(), String> {

    let mut seen = HashSet::new();
    let missing: Vec<_> = files.iter().filter(|f| seen.insert(&f.path) && !f.ready()).collect();

    if missing.is_empty() {
        return Ok(());
    }

    let total = missing.iter().filter_map(|f| f.size).sum();
    let (next, done) = (AtomicUsize::new(0), AtomicU64::new(0));
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let told = Mutex::new(Instant::now());
    let agent = agent();

    let count = |n: u64| {

        let now = done.fetch_add(n, Relaxed) + n;

        if let Ok(mut last) = told.try_lock() {
            if last.elapsed() > Duration::from_millis(100) {
                *last = Instant::now();
                tell(now, total);
            }
        }
    };

    tell(0, total);

    std::thread::scope(|s| {
        for _ in 0..WORKERS.min(missing.len()) {
            s.spawn(|| {
                while let Some(file) = missing.get(next.fetch_add(1, Relaxed)) {

                    if failed.lock().unwrap().is_some() {
                        break;
                    }

                    if let Err(e) = fetch(&agent, file, &count) {
                        failed.lock().unwrap().get_or_insert(e);
                    }
                }
            });
        }
    });

    failed.into_inner().unwrap().map_or(Ok(()), Err)
}

fn fetch(agent: &ureq::Agent, file: &File, count: &dyn Fn(u64)) -> Result<(), String> {

    let name = file.path.file_name().unwrap_or_default().to_string_lossy();
    let mut counted = 0;
    let mut problem = String::new();

    for _ in 0..TRIES {

        let mut got = 0;

        let result = once(agent, file, &mut |n| {

            got += n;

            if got > counted {
                count(got - counted);
                counted = got;
            }
        });

        match result {
            Ok(()) => return Ok(()),
            Err(e) => problem = e,
        }
    }

    Err(format!("Could not download {name}: {problem}"))
}

fn once(agent: &ureq::Agent, file: &File, count: &mut dyn FnMut(u64)) -> Result<(), String> {

    let folder = file.path.parent().ok_or("it has no folder")?;
    let draft = file.path.with_file_name(format!("{}.{}.part", file.path.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));

    fs::create_dir_all(folder).map_err(|e| e.to_string())?;

    let body = agent.get(&file.url).call().map_err(|e| e.to_string())?.into_reader();
    let mut out = fs::File::create(&draft).map_err(|e| e.to_string())?;

    let sum = sum(body, |part| {

        count(part.len() as u64);

        out.write_all(part).map_err(|e| e.to_string())
    })?;

    drop(out);

    if file.sha1.as_ref().is_some_and(|wanted| *wanted != sum) {

        let _ = fs::remove_file(&draft);

        return Err("the file arrived damaged".into());
    }

    fs::rename(&draft, &file.path).map_err(|e| e.to_string())
}

pub fn mend(files: &[File]) -> bool {

    let next = AtomicUsize::new(0);
    let mended = AtomicUsize::new(0);

    std::thread::scope(|s| {
        for _ in 0..WORKERS {
            s.spawn(|| {
                while let Some(file) = files.get(next.fetch_add(1, Relaxed)) {
                    if file.sha1.is_some() && !file.same(&file.path) && fs::remove_file(&file.path).is_ok() {
                        mended.fetch_add(1, Relaxed);
                    }
                }
            });
        }
    });

    mended.into_inner() > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn serve(times: usize) -> String {

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());

        std::thread::spawn(move || {
            for _ in 0..times {

                let (mut s, _) = listener.accept().unwrap();

                assert!(s.read(&mut [0; 4096]).unwrap() > 0);
                write!(s, "HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\njar").unwrap();
            }
        });

        url
    }

    #[test]
    fn fetches_only_what_is_missing_and_checks_it() {

        let dir = std::env::temp_dir().join(format!("iceberg-test-{}-download", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let sum: String = Sha1::digest(b"jar").iter().map(|b| format!("{b:02x}")).collect();
        let url = serve(1 + TRIES);
        let file = |name: &str, sha1: &str| File { url: url.clone(), path: dir.join(name), sha1: Some(sha1.into()), size: Some(3), squeeze: false };

        let last = AtomicU64::new(0);

        all(&[file("a/good", &sum), file("a/good", &sum)], &|_, total| last.store(total, Relaxed)).unwrap();
        assert_eq!((fs::read(dir.join("a/good")).unwrap(), last.load(Relaxed)), (b"jar".to_vec(), 3));

        all(&[file("a/good", &sum)], &|_, _| panic!("nothing was missing")).unwrap();
        assert!(all(&[file("bad", "00")], &|_, _| ()).unwrap_err().contains("damaged"));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);

        assert!(!mend(&[file("a/good", &sum), file("gone", &sum)]));
        fs::write(dir.join("a/good"), "rar").unwrap();
        assert!(file("a/good", &sum).ready() && mend(&[file("a/good", &sum)]) && !dir.join("a/good").exists());

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn borrows_only_identical_files() {

        let dir = std::env::temp_dir().join(format!("iceberg-test-{}-borrow", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let theirs = dir.join("theirs");
        let ours = dir.join("ours");

        fs::create_dir_all(&theirs).unwrap();
        fs::write(theirs.join("good"), "jar").unwrap();
        fs::write(theirs.join("changed"), "rar").unwrap();

        let hash = sum(&b"jar"[..], |_| Ok(())).unwrap();
        let file = |name: &str| File { url: String::new(), path: ours.join("a").join(name), sha1: Some(hash.clone()), size: Some(3), squeeze: false };

        assert_eq!(file("good").or_from(theirs.join("good")).path, theirs.join("good"));
        assert_eq!(file("changed").or_from(theirs.join("changed")).path, ours.join("a/changed"));
        assert_eq!(File { sha1: None, ..file("good") }.or_from(theirs.join("good")).path, ours.join("a/good"));

        file("good").link(&theirs.join("good"));
        file("changed").link(&theirs.join("changed"));
        assert!(file("good").ready() && !file("changed").ready());

        fs::remove_dir_all(&ours).unwrap();
        assert_eq!(fs::read(theirs.join("good")).unwrap(), b"jar");

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stays_inside_its_folder() {

        let root = Path::new("root");

        assert_eq!(inside(root, "bin/javaw.exe").unwrap(), root.join("bin/javaw.exe"));
        assert!(inside(root, "../x").is_err() && inside(root, "/x").is_err() && inside(root, "C:/x").is_err());
    }
}