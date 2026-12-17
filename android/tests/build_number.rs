//! The build number, the third part of the app's version (`0.1.185`):
//! `tools/build-number`, run in checkouts made here.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A new git checkout with this repo's `android/tools/build-number` in it.
fn checkout(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("beep-build-number-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("android/tools")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/build-number"),
        dir.join("android/tools/build-number"),
    )
    .unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    dir
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn write(dir: &Path, file: &str, text: &str) {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn commit(dir: &Path, file: &str, text: &str) {
    write(dir, file, text);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", file]);
}

fn number(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("sh")
        .current_dir(dir)
        .arg("android/tools/build-number")
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn counts_the_commits_that_changed_the_app() {
    let dir = checkout("counts");
    // No commit yet.
    assert_eq!(number(&dir, &[]), "0");

    // The tool itself, the README and the tests aren't the app.
    commit(&dir, "android/README.md", "one");
    commit(&dir, "android/tests/a.rs", "one");
    commit(&dir, "app.js", "the watch app");
    assert_eq!(number(&dir, &[]), "0");

    commit(&dir, "android/src/lib.rs", "one");
    commit(&dir, "server/priv/client_schema/001.sql", "one");
    commit(&dir, "android/app/build.gradle.kts", "one");
    assert_eq!(number(&dir, &[]), "3");

    // Changes not committed yet have the number their commit will, staged,
    // new or neither.
    write(&dir, "android/src/lib.rs", "two");
    assert_eq!(number(&dir, &[]), "4");
    assert_eq!(number(&dir, &["--head"]), "3");
    git(&dir, &["add", "-A"]);
    assert_eq!(number(&dir, &[]), "4");
    git(&dir, &["commit", "-q", "-m", "two"]);
    assert_eq!(number(&dir, &[]), "4");
    write(&dir, "android/src/new.rs", "new");
    assert_eq!(number(&dir, &[]), "5");
    write(&dir, "android/README.md", "two");
    assert_eq!(number(&dir, &["--head"]), "4");

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_merge_is_never_lower_than_either_side() {
    let dir = checkout("merge");
    commit(&dir, "android/src/lib.rs", "one");
    git(&dir, &["checkout", "-q", "-b", "feat"]);
    commit(&dir, "android/src/a.rs", "a");
    commit(&dir, "android/src/a.rs", "aa");
    let feat: u32 = number(&dir, &[]).parse().unwrap();
    assert_eq!(feat, 3);
    git(&dir, &["checkout", "-q", "main"]);
    commit(&dir, "android/src/b.rs", "b");
    let main: u32 = number(&dir, &[]).parse().unwrap();
    assert_eq!(main, 2);
    git(&dir, &["merge", "-q", "--no-ff", "-m", "merge", "feat"]);
    let merged: u32 = number(&dir, &[]).parse().unwrap();
    assert!(
        merged > feat && merged > main,
        "{merged} after {feat} and {main}"
    );

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn is_0_where_git_cannot_say() {
    // No checkout at all.
    let dir = std::env::temp_dir().join(format!("beep-build-number-{}-none", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("android/tools")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/build-number"),
        dir.join("android/tools/build-number"),
    )
    .unwrap();
    // A checkout above the temporary folder isn't this app's.
    let out = Command::new("sh")
        .current_dir(&dir)
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
        .arg("android/tools/build-number")
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "0");
    fs::remove_dir_all(&dir).unwrap();

    // A shallow clone has only the end of the history.
    let full = checkout("full");
    commit(&full, "android/src/lib.rs", "one");
    commit(&full, "android/src/lib.rs", "two");
    commit(&full, "android/src/lib.rs", "three");
    assert_eq!(number(&full, &[]), "3");
    let shallow =
        std::env::temp_dir().join(format!("beep-build-number-{}-shallow", std::process::id()));
    let _ = fs::remove_dir_all(&shallow);
    let url = format!("file://{}", full.display());
    let status = Command::new("git")
        .args(["clone", "-q", "--depth", "1", &url])
        .arg(&shallow)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(number(&shallow, &[]), "0");

    fs::remove_dir_all(&full).unwrap();
    fs::remove_dir_all(&shallow).unwrap();
}

#[test]
fn the_version_ends_in_the_build_number() {
    let parts: Vec<&str> = beep_android::VERSION.split('.').collect();
    assert_eq!(parts.len(), 3, "{}", beep_android::VERSION);
    assert_eq!(parts[0], env!("CARGO_PKG_VERSION_MAJOR"));
    assert_eq!(parts[1], env!("CARGO_PKG_VERSION_MINOR"));
    assert!(parts[2].parse::<u32>().is_ok(), "{}", beep_android::VERSION);
}
