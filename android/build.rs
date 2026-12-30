//! Stamps the build, for the version box at the bottom of Technical
//! settings:
//!
//! - `BEEP_BUILD`, the build number, the third part of the version
//!   (`0.1.185`): how many commits changed the app (`tools/build-number`).
//!   Gradle passes it in, the one it gives the APK's `versionName`
//!   (`app/build.gradle.kts`); without it, as for the desktop build, this
//!   asks the tool itself, and it's 0 where that can't say.
//! - `BEEP_BUILT`, when it was built, Unix seconds (from `SOURCE_DATE_EPOCH`
//!   when that's set, for a build that must come out the same each time).
//! - `BEEP_CODE`, a fingerprint of the code it's built from
//!   (`tools/code-id`), for the Status page to say whether the server's
//!   build is of the same code. From Gradle too, which puts the same one in
//!   the APK for the server to read; empty where git can't say.
//! - `BEEP_WATCH_APP_BUILT`, when the watch app this app carries
//!   (`src/watch-app.json`) was made, Unix seconds: the time of the last
//!   commit that changed it, or the file's own time when it has changes
//!   not committed (or git can't say).
//! - `BEEP_WATCH_APP_HISTORY`, when each watch app version this repository
//!   has carried was made, `0.0.23=1797503456,0.0.22=…`: the last commit
//!   whose `src/watch-app.json` had it. The watch only says its version, so
//!   this is how the Watch app row dates the one on the watch. Empty in a
//!   shallow clone's missing history, or where git can't say.
//!
//! It runs again when the app's own files change, so the time is when the
//! code in the APK was compiled. Not on every Gradle build: that would
//! recompile the whole crate each time for nothing.

use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    for path in ["src", "fonts", "Cargo.toml", "Cargo.lock", "build.rs"] {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-env-changed=BEEP_BUILD");
    let number = |s: String| s.trim().parse::<u32>().ok();
    let build = std::env::var("BEEP_BUILD")
        .ok()
        .and_then(number)
        .or_else(|| {
            let out = Command::new("sh").arg("tools/build-number").output().ok()?;
            number(String::from_utf8(out.stdout).ok()?)
        })
        .unwrap_or(0);
    println!("cargo:rustc-env=BEEP_BUILD={build}");

    println!("cargo:rerun-if-env-changed=BEEP_CODE");
    let code = std::env::var("BEEP_CODE").ok().or_else(|| {
        let out = Command::new("sh").arg("tools/code-id").output().ok()?;
        String::from_utf8(out.stdout).ok()
    });
    println!(
        "cargo:rustc-env=BEEP_CODE={}",
        code.unwrap_or_default().trim()
    );

    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let built = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs())
        });
    println!("cargo:rustc-env=BEEP_BUILT={built}");

    println!("cargo:rustc-env=BEEP_WATCH_APP_BUILT={}", watch_app_built());
    println!(
        "cargo:rustc-env=BEEP_WATCH_APP_HISTORY={}",
        watch_app_history()
    );
}

/// Each version `src/watch-app.json` has had, with the time of the last
/// commit that held it: see the module's doc.
fn watch_app_history() -> String {
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    let Ok(out) = Command::new("git")
        .args(["log", "--format=%H %ct", "--", "src/watch-app.json"])
        .output()
    else {
        return String::new();
    };
    let commits: Vec<(String, u64)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let (hash, time) = l.split_once(' ')?;
            Some((hash.to_string(), time.parse().ok()?))
        })
        .collect();
    // Every commit's file in one `git cat-file --batch`.
    let Ok(mut child) = Command::new("git")
        .args(["cat-file", "--batch"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
    else {
        return String::new();
    };
    let asks: String = commits
        .iter()
        .map(|(hash, _)| format!("{hash}:./src/watch-app.json\n"))
        .collect();
    let mut stdin = child.stdin.take().expect("piped");
    let writer = std::thread::spawn(move || stdin.write_all(asks.as_bytes()));
    let mut all = Vec::new();
    let _ = child.stdout.take().expect("piped").read_to_end(&mut all);
    let _ = writer.join();
    let _ = child.wait();
    // Answers come in order: "<hash> blob <size>\n<bytes>\n", or
    // "<what> missing\n".
    let mut made: BTreeMap<String, u64> = BTreeMap::new();
    let mut rest = &all[..];
    for (_, time) in &commits {
        let Some(end) = rest.iter().position(|&b| b == b'\n') else {
            break;
        };
        let head = String::from_utf8_lossy(&rest[..end]).to_string();
        rest = &rest[end + 1..];
        let Some(size) = head.split(' ').nth(2).and_then(|n| n.parse::<usize>().ok()) else {
            continue;
        };
        if rest.len() < size {
            break;
        }
        let file = String::from_utf8_lossy(&rest[..size]).to_string();
        rest = &rest[(size + 1).min(rest.len())..];
        let version = file
            .split_once("\"version\": \"")
            .and_then(|(_, v)| v.split_once('"'))
            .map(|(v, _)| v.to_string());
        if let Some(v) = version {
            let t = made.entry(v).or_insert(0);
            *t = (*t).max(*time);
        }
    }
    made.iter()
        .map(|(v, t)| format!("{v}={t}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// When `src/watch-app.json` was made: see the module's doc.
fn watch_app_built() -> u64 {
    const FILE: &str = "src/watch-app.json";
    let git = |args: &[&str]| {
        let out = Command::new("git").args(args).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8(out.stdout).ok())
            .flatten()
    };
    let changed = git(&["status", "--porcelain", "--", FILE]).is_none_or(|s| !s.trim().is_empty());
    let committed =
        git(&["log", "-1", "--format=%ct", "--", FILE]).and_then(|s| s.trim().parse::<u64>().ok());
    let mtime = || {
        std::fs::metadata(FILE)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs())
    };
    match committed {
        Some(t) if !changed => t,
        _ => mtime(),
    }
}
