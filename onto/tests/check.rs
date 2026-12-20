//! `onto check` on copies of the fixture `track`: the books' problems, in their exact words.

mod common;
use common::{copy_of, edit, empty, onto, problems_of_the_books, put, remove};
use serde_json::json;
use std::process::Command;

const NOT_JUDGED: &str = "onto: the generated text and the pinned numbers were not judged, because a file does not read\n";

/// Fails unless `line` is one of `lines`.
fn has(lines: &[String], line: &str) {
    assert!(lines.iter().any(|l| l == line), "no line {line:?} in {lines:#?}");
}

#[test]
fn the_track_is_in_order() {
    let t = copy_of("track");
    assert_eq!(onto(&t.root, &["check"]), (0, "books ok (3 records, 5 lists, 6 uses)\n".into(), String::new()));
}

#[test]
fn a_value_off_its_list() {
    let t = copy_of("track");
    edit(&t.root, "cards/03.json", |v| v["family"] = json!("linear"));
    // The count `cards.linear` comes, and `cards.graph` drops to 0, so the counts block is behind.
    let want = "cards/03.json: family: \"linear\" is not on lists/families.json\ncatalog.md: or:begin counts: stale, run onto write\n";
    assert_eq!(onto(&t.root, &["check"]), (1, want.into(), String::new()));
}

#[test]
fn a_card_that_follows_no_card() {
    let t = copy_of("track");
    edit(&t.root, "cards/02.json", |v| v["follows"] = json!(["09"]));
    has(&problems_of_the_books(&t.root), "cards/02.json: follows[0]: \"09\" is not on cards/*.json");
}

#[test]
fn a_condition_decides() {
    let t = copy_of("track");
    edit(&t.root, "cards/01.json", |v| v["checks"][1]["step"] = json!("proof"));
    let lines = problems_of_the_books(&t.root);
    has(&lines, "cards/01.json: checks[c2].step: \"proof\" is not on lists/steps.json");
    // The draft's `sketch` is on no list, and its condition fails, so it is not checked.
    assert!(lines.iter().all(|l| !l.starts_with("cards/03.json")), "{lines:#?}");
}

#[test]
fn a_list_item_names_a_list() {
    let t = copy_of("track");
    edit(&t.root, "lists/concepts.json", |v| v[0]["family"] = json!("nope"));
    has(&problems_of_the_books(&t.root), "lists/concepts.json: [0].family: \"nope\" is not on lists/families.json");
}

#[test]
fn korean_keeps_its_letters() {
    let t = copy_of("track");
    edit(&t.root, "cards/01.json", |v| v["teaches"] = json!(["쌍대"]));
    has(&problems_of_the_books(&t.root), "cards/01.json: teaches[0]: \"쌍대\" is not on lists/concepts.json");
}

#[test]
fn wrong_kinds() {
    let t = copy_of("track");
    edit(&t.root, "cards/01.json", |v| v["tools"] = json!([3]));
    has(&problems_of_the_books(&t.root), "cards/01.json: tools[0]: not a string");
    edit(&t.root, "cards/01.json", |v| v["tools"] = json!("solver-a"));
    has(&problems_of_the_books(&t.root), "cards/01.json: tools: not an array");
}

#[test]
fn a_missing_list_is_said_once_and_its_uses_wait() {
    let t = copy_of("track");
    remove(&t.root, "lists/tools.json");
    assert_eq!(onto(&t.root, &["check"]), (1, "lists/tools.json: list: missing\n".into(), NOT_JUDGED.into()));
}

#[test]
fn a_list_that_does_not_read() {
    let t = copy_of("track");
    put(&t.root, "lists/families.json", "{");
    let (code, out, err) = onto(&t.root, &["check"]);
    assert_eq!(code, 1);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with("lists/families.json: file: not valid JSON ("), "{out}");
    assert!(!out.contains("family"), "{out}");
    assert_eq!(err, NOT_JUDGED);
}

#[test]
fn ids_must_be_unique_across_levels() {
    let t = copy_of("track");
    edit(&t.root, "lists/steps.json", |v| {
        v[0]["steps"].as_array_mut().unwrap().push(json!({"id": "check", "title": "Check another way"}));
    });
    has(&problems_of_the_books(&t.root), "lists/steps.json: [1].steps[0].id: \"check\" is already used");

    let t = copy_of("track");
    edit(&t.root, "lists/families.json", |v| v.as_array_mut().unwrap().push(json!({"id": "lp"})));
    has(&problems_of_the_books(&t.root), "lists/families.json: [3].id: \"lp\" is already used");
}

#[test]
fn a_path_that_reaches_no_id() {
    let t = copy_of("track");
    put(&t.root, "lists/families.json", "[{\"name\": \"lp\"}]\n");
    let lines = problems_of_the_books(&t.root);
    has(&lines, "lists/families.json: list: no id at [].id");
    for line in [
        "cards/01.json: family: \"lp\" is not on lists/families.json",
        "cards/02.json: family: \"lp\" is not on lists/families.json",
        "cards/03.json: family: \"graph\" is not on lists/families.json",
        "lists/concepts.json: [0].family: \"lp\" is not on lists/families.json",
        "lists/concepts.json: [1].family: \"lp\" is not on lists/families.json",
        "lists/concepts.json: [2].family: \"graph\" is not on lists/families.json",
    ] {
        has(&lines, line);
    }
}

#[test]
fn the_root_is_found_upward() {
    let t = copy_of("track");
    let out =
        Command::new(env!("CARGO_BIN_EXE_onto")).arg("check").current_dir(t.root.join("cards")).env_remove("ONTO_ROOT").output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("books ok ("), "{}", String::from_utf8_lossy(&out.stdout));

    let e = empty("no-root");
    let out = Command::new(env!("CARGO_BIN_EXE_onto")).arg("check").current_dir(&e.root).env_remove("ONTO_ROOT").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "onto: no ontology.json here or above\n");
}

#[test]
fn a_root_by_hand_must_hold_the_declaration() {
    let e = empty("by-hand");
    let (code, out, err) = onto(&e.root, &["check"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(err, format!("onto: no ontology.json in {}\n", e.root.display()));
}

#[test]
fn onto_root_is_read_without_root() {
    let t = copy_of("track");
    let e = empty("elsewhere");
    let out = Command::new(env!("CARGO_BIN_EXE_onto")).arg("check").current_dir(&e.root).env("ONTO_ROOT", &t.root).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("books ok ("));

    let out = Command::new(env!("CARGO_BIN_EXE_onto")).arg("check").current_dir(&t.root).env("ONTO_ROOT", &e.root).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stderr), format!("onto: no ontology.json in {}\n", e.root.display()));
}

#[test]
fn a_broken_declaration_stops_the_check() {
    let t = copy_of("track");
    put(&t.root, "ontology.json", "{\"version\": 1}\n");
    assert_eq!(onto(&t.root, &["check"]), (1, "ontology.json: prefix: missing\n".into(), String::new()));
}

#[test]
fn a_wrong_command_line_exits_2() {
    let t = copy_of("track");
    assert_eq!(onto(&t.root, &["no-such-command"]).0, 2);
}

#[test]
fn a_blank_value_is_blank() {
    let t = copy_of("track");
    edit(&t.root, "cards/01.json", |v| v["family"] = json!("  "));
    let lines = problems_of_the_books(&t.root);
    has(&lines, "cards/01.json: family: is blank");
    assert!(lines.iter().all(|l| !l.starts_with("cards/01.json: family: \"")), "{lines:#?}");
}

#[cfg(unix)]
#[test]
fn a_linked_list_file_is_not_followed() {
    let t = copy_of("track");
    let elsewhere = t.root.join("elsewhere.json");
    std::fs::rename(t.root.join("lists/tools.json"), &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, t.root.join("lists/tools.json")).unwrap();
    let lines = problems_of_the_books(&t.root);
    has(&lines, "lists/tools.json: list: is a symbolic link, which is not followed");
    assert!(!lines.iter().any(|l| l == "lists/tools.json: list: missing"), "{lines:#?}");
}

#[test]
fn a_use_that_reaches_no_value_is_a_note() {
    let t = copy_of("track");
    edit(&t.root, "ontology.json", |v| v["uses"][0]["field"] = json!("familly"));
    assert_eq!(
        onto(&t.root, &["check"]),
        (
            0,
            "note: ontology.json: uses[0]: cards/*.json familly reaches no value\nbooks ok (3 records, 5 lists, 6 uses)\n".into(),
            String::new()
        )
    );
}
