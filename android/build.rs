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
//!
//! - `BEEP_WATCH_APP_BUILT`, when the watch app this app carries
//!   (`src/watch-app.json`) was made, Unix seconds: the time of the last
//!   commit that changed it, or the file's own time when it has changes
//!   not committed (or git can't say).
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
