//! Helpers shared by the tests: a private copy of a fixture, and the binary run on it.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A private copy of a fixture, or an empty folder. It is removed when dropped.
pub struct Scratch {
    pub root: PathBuf,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

static COPIES: AtomicUsize = AtomicUsize::new(0);

fn fresh_name(name: &str) -> PathBuf {
    let n = COPIES.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!("onto-test-{}-{}-{}", name, std::process::id(), n))
}

/// Copies `tests/fixtures/<fixture>` to a folder that no other test uses.
pub fn copy_of(fixture: &str) -> Scratch {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(fixture);
    let root = fresh_name(fixture);
    let _ = fs::remove_dir_all(&root);
    copy_dir(&from, &root);
    Scratch { root }
}

/// An empty folder that no other test uses.
pub fn empty(name: &str) -> Scratch {
    let root = fresh_name(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    Scratch { root }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())) {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// Runs the binary on `root` and returns its exit code, standard output and standard error.
pub fn onto(root: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_onto")).arg("--root").arg(root).args(args).env_remove("ONTO_ROOT").output().unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// Runs `onto check`, expects exit code 1, and returns the lines it prints about the books
/// themselves. A change to the books moves the generated text too, and the check says so in the
/// same run; what it says of `catalog.md` is left out here.
pub fn problems_of_the_books(root: &Path) -> Vec<String> {
    let (code, out, _) = onto(root, &["check"]);
    assert_eq!(code, 1, "{out}");
    out.lines().filter(|line| !line.starts_with("catalog.md: ")).map(String::from).collect()
}

/// Writes a file under `root`, making its folders.
pub fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Reads a JSON file under `root`, changes it and writes it back.
pub fn edit(root: &Path, rel: &str, f: impl FnOnce(&mut serde_json::Value)) {
    let path = root.join(rel);
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{rel}: {e}"));
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rel}: {e}"));
    f(&mut value);
    fs::write(path, serde_json::to_string_pretty(&value).unwrap() + "\n").unwrap();
}

/// Deletes a file or a folder under `root`.
pub fn remove(root: &Path, rel: &str) {
    let path = root.join(rel);
    if path.is_dir() {
        fs::remove_dir_all(path).unwrap();
    } else {
        fs::remove_file(path).unwrap();
    }
}
