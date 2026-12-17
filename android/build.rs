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
}
