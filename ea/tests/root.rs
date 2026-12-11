mod common;
use std::path::PathBuf;
use std::process::Command;

const NOT_A_ROOT: &str = "a root holds both cases/ and datasets/";

/// A fresh folder under the system's temporary folder; `folders` are made inside it.
fn fresh(name: &str, folders: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ea-cli-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in folders {
        std::fs::create_dir_all(dir.join(f)).unwrap();
    }
    dir
}

#[test]
fn version_prints() {
    let out = Command::new(env!("CARGO_BIN_EXE_ea")).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ea 0.1.0\n");
}

#[test]
fn no_root_is_an_error() {
    let t = fresh("no-root", &[]);
    let out = Command::new(env!("CARGO_BIN_EXE_ea")).arg("check").current_dir(&t).env_remove("EA_ROOT").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stderr), format!("ea: no repository root here or above ({NOT_A_ROOT})\n"));
    std::fs::remove_dir_all(&t).unwrap();
}

#[test]
fn a_wrong_command_line_exits_2() {
    let out = Command::new(env!("CARGO_BIN_EXE_ea")).arg("no-such-command").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn the_root_is_found_from_a_folder_inside_it() {
    let t = fresh("inside", &["cases", "datasets", "docs/deep"]);
    // `counts`, not `check`: a root without its index is behind, and that is not what is asked here.
    let out = Command::new(env!("CARGO_BIN_EXE_ea")).arg("counts").current_dir(t.join("docs/deep")).env_remove("EA_ROOT").output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    std::fs::remove_dir_all(&t).unwrap();
}

#[test]
fn a_root_given_by_hand_must_hold_both_folders() {
    let t = fresh("by-hand", &["cases"]);
    let (code, out, err) = common::ea(&t, &["check"]);
    assert_eq!((code, out.as_str(), err.as_str()), (1, "", format!("ea: --root: not a repository root ({NOT_A_ROOT})\n").as_str()));
    std::fs::remove_dir_all(&t).unwrap();
}

#[test]
fn ea_root_is_used_when_no_root_is_given() {
    let good = fresh("env-good", &["cases", "datasets"]);
    let elsewhere = fresh("env-elsewhere", &[]);
    let out = Command::new(env!("CARGO_BIN_EXE_ea")).arg("counts").current_dir(&elsewhere).env("EA_ROOT", &good).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let out = Command::new(env!("CARGO_BIN_EXE_ea")).arg("check").current_dir(&good).env("EA_ROOT", &elsewhere).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stderr), format!("ea: EA_ROOT: not a repository root ({NOT_A_ROOT})\n"));
    std::fs::remove_dir_all(&good).unwrap();
    std::fs::remove_dir_all(&elsewhere).unwrap();
}
