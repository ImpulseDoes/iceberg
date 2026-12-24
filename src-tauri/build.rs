use std::{env, fmt::Write, fs, path::Path, process::Command};

fn jars() {

    let folder = fs::canonicalize("../src/vendor/ice").expect("The Ice jars are missing.");
    let number = |id: &str| id.split('.').filter_map(|n| n.parse::<u32>().ok()).collect::<Vec<_>>();
    let names = fs::read_dir(&folder).unwrap().flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".jar").map(str::to_owned));
    
    let mut drops: Vec<_> = names.filter(|n| n.starts_with(|c: char| c.is_ascii_digit())).collect();
    let mut code = String::from("&[");

    drops.sort_by_key(|d| number(d));

    for drop in drops {
        write!(code, "({drop:?}, include_bytes!({:?})),", folder.join(format!("{drop}.jar"))).unwrap();
    }

    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("ice.rs"), code + "]").unwrap();
    println!("cargo:rerun-if-changed=../src/vendor/ice");
}

fn main() {

    let commit = Command::new("git").args(["rev-parse", "--short=8", "HEAD"]).output().ok().filter(|o| o.status.success());
    let commit = commit.and_then(|o| String::from_utf8(o.stdout).ok()).unwrap_or("unknown".into());

    println!("cargo:rustc-env=COMMIT={}", commit.trim());
    println!("cargo:rerun-if-changed=../.git/logs/HEAD");

    jars();
    tauri_build::build()
}