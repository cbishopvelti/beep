//! Stamps the build with when it was built, for the version box at the
//! bottom of Technical settings: `BEEP_BUILT`, Unix seconds (from
//! `SOURCE_DATE_EPOCH` when that's set, for a build that must come out the
//! same each time).
//!
//! It runs again when the app's own files change, so the time is when the
//! code in the APK was compiled. Not on every Gradle build: that would
//! recompile the whole crate each time for nothing.

use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    for path in ["src", "fonts", "Cargo.toml", "Cargo.lock", "build.rs"] {
        println!("cargo:rerun-if-changed={path}");
    }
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
