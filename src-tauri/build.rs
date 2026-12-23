use std::process::Command;

fn main() {

    let commit = Command::new("git").args(["rev-parse", "--short=8", "HEAD"]).output().ok().filter(|o| o.status.success());
    let commit = commit.and_then(|o| String::from_utf8(o.stdout).ok()).unwrap_or("unknown".into());

    println!("cargo:rustc-env=COMMIT={}", commit.trim());
    println!("cargo:rerun-if-changed=../.git/logs/HEAD");

    tauri_build::build()
}