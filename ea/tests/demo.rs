//! The demo of the loop (`demo/loop.sh`): what it prints is pinned in `demo/loop.txt`, which a
//! README may show as it is, so a change to what `ea` prints there fails here first.
#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn demo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("demo")
}

fn run_demo() -> (i32, String, String) {
    let out = Command::new("sh")
        .arg(demo().join("loop.sh"))
        .env("EA", env!("CARGO_BIN_EXE_ea"))
        .env("EA_ROOT", "/nonexistent-root-the-demo-must-ignore")
        .output()
        .unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// Every file under `dir`, with its bytes, in a stable order.
fn files_of(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                files.push((path.clone(), fs::read(&path).unwrap()));
            }
        }
    }
    files.sort();
    files
}

#[test]
fn the_demo_prints_its_pinned_transcript() {
    let (code, out, err) = run_demo();
    assert_eq!(code, 0, "{err}");
    let pinned = fs::read_to_string(demo().join("loop.txt")).unwrap();
    assert_eq!(out, pinned, "demo/loop.sh no longer prints demo/loop.txt; if the change is meant, write the new output there");
}

#[test]
fn a_rule_reaches_the_next_analysis_only_once_its_case_is_closed() {
    let (code, out, err) = run_demo();
    assert_eq!(code, 0, "{err}");
    let rule = "rule    count-first:";
    let closing = out.find("$ ea check").expect("the demo checks the books after closing the case");
    assert!(out[..closing].contains("no lesson"), "before the case closes, no lesson is served:\n{out}");
    assert!(!out[..closing].contains(rule), "{out}");
    assert!(out[closing..].contains(rule), "after the case closes, its rule is served:\n{out}");
}

#[test]
fn the_demo_leaves_its_own_folder_as_it_found_it() {
    let before = files_of(&demo());
    let (code, _, err) = run_demo();
    assert_eq!(code, 0, "{err}");
    assert_eq!(files_of(&demo()), before, "demo/loop.sh changed a file under demo/; it must work on a copy");
}
