//! `onto upgrade` and `onto --upgrade`: a release read from `file://` addresses, so no test needs the
//! network. Each test builds a made-up release: an archive holding a program and the files that
//! come beside it, the checksum list, and the release's JSON as the releases API gives it.

use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const TARGET: &str = "x86_64-unknown-linux-musl";
const NEW: &str = "#!/bin/sh\necho onto 99.0.0\n";

/// A folder of its own for one test, removed when dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

static N: AtomicUsize = AtomicUsize::new(0);

fn scratch(name: &str) -> Scratch {
    let dir = std::env::temp_dir().join(format!("onto-upgrade-{name}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

fn url_of(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    if text.starts_with('/') { format!("file://{text}") } else { format!("file:///{text}") }
}

fn sha256(path: &Path) -> String {
    Sha256::digest(fs::read(path).unwrap()).iter().map(|b| format!("{b:02x}")).collect()
}

/// How the made-up release is to be broken, if at all.
#[derive(Default)]
struct Broken {
    wrong_sum: bool,
    no_line: bool,
    no_sums: bool,
    no_archive: bool,
    archive_gone: bool,
}

/// Writes a release `tag` under `dir/release` and returns the address of its JSON.
fn release(dir: &Path, tag: &str, broken: Broken) -> String {
    let rel = dir.join("release");
    let top_name = format!("engineer-ontology-{tag}-{TARGET}");
    let top = rel.join("pack").join(&top_name);
    fs::create_dir_all(top.join("workbench")).unwrap();
    fs::create_dir_all(top.join("skills")).unwrap();
    fs::write(top.join("onto"), NEW).unwrap();
    fs::write(top.join("ea"), "other program").unwrap();
    fs::write(top.join("workbench/index.html"), "<p>workbench</p>").unwrap();
    fs::write(top.join("skills/README.md"), "skills").unwrap();
    fs::write(top.join("AGENTS.md"), "agents").unwrap();
    let archive_name = format!("{top_name}.tar.gz");
    let archive = rel.join(&archive_name);
    let status = Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(rel.join("pack")).arg(&top_name).status().unwrap();
    assert!(status.success());
    let sum = if broken.wrong_sum { "0".repeat(64) } else { sha256(&archive) };
    let listed = if broken.no_line { "other.tar.gz" } else { archive_name.as_str() };
    fs::write(rel.join("SHA256SUMS"), format!("{sum}  {listed}\n")).unwrap();
    if broken.archive_gone {
        fs::remove_file(&archive).unwrap();
    }
    let mut assets = Vec::new();
    if !broken.no_archive {
        assets.push(serde_json::json!({"name": archive_name, "browser_download_url": url_of(&archive)}));
    }
    if !broken.no_sums {
        assets.push(serde_json::json!({"name": "SHA256SUMS", "browser_download_url": url_of(&rel.join("SHA256SUMS"))}));
    }
    let json = serde_json::json!({
        "tag_name": tag,
        "html_url": format!("https://example.org/releases/{tag}"),
        "assets": assets,
    });
    fs::write(rel.join("release.json"), serde_json::to_string_pretty(&json).unwrap()).unwrap();
    url_of(&rel.join("release.json"))
}

/// Runs `onto` in `dir`, which is no repository, with the release at `url` and the target fixed.
fn onto(dir: &Path, url: &str, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_onto"))
        .args(args)
        .current_dir(dir)
        .env_remove("ONTO_ROOT")
        .env_remove("ENGINEER_ONTOLOGY_UPGRADE_URL")
        .env_remove("ENGINEER_ONTOLOGY_UPGRADE_TARGET")
        .env("ONTO_UPGRADE_URL", url)
        .env("ONTO_UPGRADE_TARGET", TARGET)
        .output()
        .unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// A folder holding an old `onto`, as an install would.
fn installed(dir: &Path) -> PathBuf {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("onto"), "old program").unwrap();
    bin
}

#[test]
fn a_newer_release_is_reported_outside_any_repository() {
    let s = scratch("check");
    let url = release(&s.0, "v99.0.0", Broken::default());
    let (code, out, err) = onto(&s.0, &url, &["upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(env!("CARGO_PKG_VERSION")), "{out}");
    assert!(out.contains(TARGET), "{out}");
    assert!(out.contains("99.0.0") && out.contains("v99.0.0"), "{out}");
    assert!(out.contains("onto upgrade --apply"), "{out}");
}

#[test]
fn the_flag_does_what_the_command_does() {
    let s = scratch("flag");
    let url = release(&s.0, "v99.0.0", Broken::default());
    let (code, out, err) = onto(&s.0, &url, &["--upgrade"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("onto upgrade --apply"), "{out}");
}

#[test]
fn the_check_as_json() {
    let s = scratch("json");
    let url = release(&s.0, "v99.0.0", Broken::default());
    let (code, out, err) = onto(&s.0, &url, &["upgrade", "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(v["tool"], "onto");
    assert_eq!(v["status"], "available");
    assert_eq!(v["current"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["latest"], "99.0.0");
    assert_eq!(v["tag"], "v99.0.0");
    assert_eq!(v["target"], TARGET);
    assert_eq!(v["update_available"], true);
    assert_eq!(v["archive"], format!("engineer-ontology-v99.0.0-{TARGET}.tar.gz"));
    assert_eq!(v["next"], "onto upgrade --apply");
}

#[test]
fn an_older_release_leaves_everything_as_it_is() {
    let s = scratch("older");
    let url = release(&s.0, "v0.0.1", Broken::default());
    let bin = installed(&s.0);
    let (code, out, err) = onto(&s.0, &url, &["upgrade", "--apply", "--dir", bin.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("up to date"), "{out}");
    assert_eq!(fs::read_to_string(bin.join("onto")).unwrap(), "old program");
    let (code, out, _) = onto(&s.0, &url, &["upgrade", "--json"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["status"], "up-to-date");
    assert_eq!(v["update_available"], false);
}

#[test]
fn apply_replaces_the_program_and_nothing_else() {
    let s = scratch("apply");
    let url = release(&s.0, "v99.0.0", Broken::default());
    let bin = installed(&s.0);
    let (code, out, err) = onto(&s.0, &url, &["upgrade", "--apply", "--dir", bin.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(fs::read_to_string(bin.join("onto")).unwrap(), NEW);
    assert_eq!(names_in(&bin), vec!["onto"]);
    assert!(out.contains("verified"), "{out}");
    assert!(out.contains(&sha256(&s.0.join(format!("release/engineer-ontology-v99.0.0-{TARGET}.tar.gz")))), "{out}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(bin.join("onto")).unwrap().permissions().mode() & 0o777, 0o755);
    }
}

#[test]
fn apply_by_the_flag_and_as_json() {
    let s = scratch("apply-flag");
    let url = release(&s.0, "v99.0.0", Broken::default());
    let bin = installed(&s.0);
    let (code, out, err) = onto(&s.0, &url, &["--upgrade", "--apply", "--dir", bin.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(fs::read_to_string(bin.join("onto")).unwrap(), NEW);
    fs::write(bin.join("onto"), "old program").unwrap();
    let (code, out, err) = onto(&s.0, &url, &["upgrade", "--apply", "--json", "--dir", bin.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(v["status"], "installed");
    assert_eq!(v["sha256_verified"], true);
    assert!(v["installed"].as_str().unwrap().ends_with("onto"), "{out}");
    assert_eq!(fs::read_to_string(bin.join("onto")).unwrap(), NEW);
}

/// Applies a broken release and checks that it fails and leaves the old program alone.
fn refused(name: &str, broken: Broken, said: &str) {
    let s = scratch(name);
    let url = release(&s.0, "v99.0.0", broken);
    let bin = installed(&s.0);
    let (code, out, err) = onto(&s.0, &url, &["upgrade", "--apply", "--dir", bin.to_str().unwrap()]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains(said), "{name}: {err}");
    assert_eq!(fs::read_to_string(bin.join("onto")).unwrap(), "old program");
    assert_eq!(names_in(&bin), vec!["onto"]);
}

#[test]
fn a_checksum_that_does_not_match_installs_nothing() {
    refused("mismatch", Broken { wrong_sum: true, ..Broken::default() }, "SHA-256");
}

#[test]
fn an_archive_missing_from_the_checksum_list_installs_nothing() {
    refused("no-line", Broken { no_line: true, ..Broken::default() }, "SHA256SUMS");
}

#[test]
fn a_release_without_a_checksum_list_installs_nothing() {
    refused("no-sums", Broken { no_sums: true, ..Broken::default() }, "SHA256SUMS");
}

#[test]
fn a_release_without_an_archive_for_the_target_installs_nothing() {
    refused("no-archive", Broken { no_archive: true, ..Broken::default() }, TARGET);
}

#[test]
fn an_archive_that_cannot_be_downloaded_installs_nothing() {
    refused("gone", Broken { archive_gone: true, ..Broken::default() }, "download");
}

#[test]
fn a_failure_as_json_is_said_on_standard_output() {
    let s = scratch("json-fail");
    let url = release(&s.0, "v99.0.0", Broken { wrong_sum: true, ..Broken::default() });
    let bin = installed(&s.0);
    let (code, out, _) = onto(&s.0, &url, &["upgrade", "--apply", "--json", "--dir", bin.to_str().unwrap()]);
    assert_eq!(code, 1);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(v["status"], "error");
    assert!(v["error"].as_str().unwrap().contains("SHA-256"), "{out}");
}

#[test]
fn a_release_that_does_not_read_is_an_error() {
    let s = scratch("bad-json");
    fs::write(s.0.join("release.json"), "{\"tag_name\": \"not a version\"}").unwrap();
    let (code, _, err) = onto(&s.0, &url_of(&s.0.join("release.json")), &["upgrade"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.starts_with("onto: upgrade: "), "{err}");
}

#[test]
fn the_shared_variable_names_the_release_when_the_tools_own_is_unset() {
    let s = scratch("shared-url");
    let url = release(&s.0, "v99.0.0", Broken::default());
    let out = Command::new(env!("CARGO_BIN_EXE_onto"))
        .args(["upgrade", "--json"])
        .current_dir(&s.0)
        .env_remove("ONTO_ROOT")
        .env_remove("ONTO_UPGRADE_URL")
        .env_remove("ONTO_UPGRADE_TARGET")
        .env("ENGINEER_ONTOLOGY_UPGRADE_URL", &url)
        .env("ENGINEER_ONTOLOGY_UPGRADE_TARGET", TARGET)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!((v["latest"].as_str(), v["target"].as_str()), (Some("99.0.0"), Some(TARGET)));
}

#[test]
fn apply_without_upgrade_is_refused() {
    let s = scratch("apply-alone");
    let (code, out, _) = onto(&s.0, "file:///nowhere", &["--apply"]);
    assert_eq!((code, out.as_str()), (2, ""));
}

#[test]
fn the_flag_with_a_command_is_refused() {
    let s = scratch("flag-and-command");
    let (code, out, _) = onto(&s.0, "file:///nowhere", &["--upgrade", "check"]);
    assert_eq!((code, out.as_str()), (2, ""));
}

#[test]
fn no_command_still_shows_the_usage_and_exits_2() {
    let s = scratch("bare");
    let (code, out, err) = onto(&s.0, "file:///nowhere", &[]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("Usage: onto"), "{err}");
    let (code, out, err) = onto(&s.0, "file:///nowhere", &["--root", "."]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("requires a subcommand"), "{err}");
}

#[test]
fn the_help_groups_the_commands_and_shows_the_upgrade() {
    let s = scratch("help");
    let (code, out, err) = onto(&s.0, "file:///nowhere", &["--help"]);
    assert_eq!(code, 0, "{err}");
    for wanted in ["upgrade", "--upgrade", "Commands on a repository's books", "Standalone commands", "Examples:", "onto upgrade --apply"] {
        assert!(out.contains(wanted), "{wanted:?} missing from:\n{out}");
    }
    let (code, out, _) = onto(&s.0, "file:///nowhere", &["upgrade", "--help"]);
    assert_eq!(code, 0);
    for wanted in ["--apply", "--json", "--dir"] {
        assert!(out.contains(wanted), "{wanted:?} missing from:\n{out}");
    }
}
