//! The list checks that `ea check` leaves to the repository's `ontology.json`.

mod common;
use common::*;
use serde_json::json;

const PUMP: &str = "cases/2026-01-05-pump-seal";

fn out_of(s: &Scratch) -> (i32, String) {
    let (code, out, _) = ea(&s.root, &["check"]);
    (code, out)
}

#[test]
fn a_blank_entry_of_a_tag_list_is_blank() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["goes_wrong"] = json!(["leak", ""]));
    let (code, out) = out_of(&s);
    assert_eq!(code, 1);
    assert!(out.contains(&format!("{PUMP}/tags.json: goes_wrong[1]: is blank")), "{out}");
    assert!(!out.contains("is not on"), "{out}");
}

#[test]
fn a_blank_kind_is_blank() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["hypotheses"]["H1"] = json!(" "));
    let (_, out) = out_of(&s);
    assert!(out.contains(&format!("{PUMP}/tags.json: hypotheses.H1: is blank")), "{out}");
}

#[test]
fn lists_without_a_declaration_is_a_problem() {
    let s = copy_of("books");
    remove(&s.root, "ontology.json");
    let (code, out) = out_of(&s);
    assert_eq!((code, out.as_str()), (1, "ontology.json: file: missing, a repository with lists/ declares them\n"));
}

#[test]
fn no_lists_and_no_declaration_is_ok() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    remove(&s.root, "ontology.json");
    let (code, out) = out_of(&s);
    assert_eq!((code, out.as_str()), (0, "books ok (2 done, 1 in progress)\n"));
}

#[test]
fn a_declaration_that_does_not_parse_is_reported_and_the_rest_is_checked() {
    let s = copy_of("books");
    put(&s.root, "ontology.json", "{");
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["short"] = json!(""));
    let (code, out) = out_of(&s);
    assert_eq!(code, 1);
    assert!(out.lines().any(|l| l.starts_with("ontology.json: file: not valid JSON")), "{out}");
    assert!(out.contains(&format!("{PUMP}/tags.json: short: is blank")), "{out}");
}

#[test]
fn the_tags_of_an_unfinished_case_are_not_opened() {
    let s = copy_of("books");
    put(&s.root, "cases/2026-01-20-oven-ramp/tags.json", "{ not json");
    let (code, out) = out_of(&s);
    assert_eq!((code, out.as_str()), (0, "books ok (2 done, 1 in progress)\n"));
}

#[test]
fn a_list_with_a_faulty_entry_is_not_judged_for_repeats() {
    let s = copy_of("books");
    put(
        &s.root,
        "lists/goes-wrong.json",
        r#"[{"id": "leak", "title": "t", "means": "m", "note": "x"}, {"id": "leak", "title": "t", "means": "m"}]"#,
    );
    let (_, out) = out_of(&s);
    assert!(out.contains("lists/goes-wrong.json: [0].note: unknown field"), "{out}");
    assert!(!out.contains("is already used"), "{out}");
}

#[test]
fn a_done_case_that_does_not_read_is_not_judged_by_its_tags() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["title"] = json!(""));
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["machine"] = json!("lathe"));
    let (_, out) = out_of(&s);
    assert!(out.lines().any(|l| l.starts_with(&format!("{PUMP}/case.json"))), "{out}");
    assert!(!out.contains("\"lathe\" is not on"), "{out}");
}

#[test]
fn an_empty_list_has_no_id() {
    let s = copy_of("books");
    put(&s.root, "lists/hold-back.json", "[]");
    let (_, out) = out_of(&s);
    assert!(out.contains("lists/hold-back.json: list: no id at [].id"), "{out}");
}

/// Each list repeat that `ea check` judges through the declaration: the file, the entry that
/// repeats the first, and the field where the repeat is reported.
#[test]
fn a_repeated_id_or_question_is_reported_in_each_list() {
    let cases = [
        ("equipment", "id", "fluid-machines"),
        ("data-shape", "question", "units"),
        ("methods", "id", "own-baseline"),
        ("faults-from", "id", "in-service"),
        ("hold-back", "id", "by-time"),
        ("hypothesis-kinds", "id", "shows"),
    ];
    for (list, key, value) in cases {
        let s = copy_of("books");
        let rel = format!("lists/{list}.json");
        edit(&s.root, &rel, |v| {
            let first = v[0].clone();
            v.as_array_mut().unwrap().insert(1, first);
        });
        let (_, out) = out_of(&s);
        let want = format!("{rel}: [1].{key}: \"{value}\" is already used");
        assert!(out.contains(&want), "{want}\n{out}");
    }
}

#[test]
fn a_use_that_reaches_no_value_is_a_note() {
    let s = copy_of("books");
    edit(&s.root, "ontology.json", |v| v["uses"][4]["field"] = json!("method[]"));
    let (code, out) = out_of(&s);
    assert_eq!(
        (code, out.as_str()),
        (0, "note: ontology.json: uses[4]: cases/*/tags.json method[] reaches no value\nbooks ok (2 done, 1 in progress)\n")
    );
}
