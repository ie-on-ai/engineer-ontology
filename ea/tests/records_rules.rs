//! Records, `reads.json` and rules: a record that a done case reads is judged, one that no done
//! case reads is only counted; every rule has a "Last used" line that names a case.

mod common;
use common::*;

const PUMP: &str = "cases/2026-01-05-pump-seal";
const PRESS: &str = "cases/2026-01-12-press-drift";

/// The lines `ea check` prints about the books; those about generated text are left out.
fn problems(s: &Scratch) -> Vec<String> {
    problems_of_the_books(&s.root)
}

fn ok(s: &Scratch) {
    assert_eq!(ea(&s.root, &["check"]), (0, "books ok (2 done, 1 in progress)\n".to_string(), String::new()));
}

/// Replaces one piece of text in a file. The piece must be there exactly once.
fn replace_in(s: &Scratch, rel: &str, from: &str, to: &str) {
    let text = std::fs::read_to_string(s.root.join(rel)).unwrap();
    assert_eq!(text.matches(from).count(), 1, "{rel}: {from:?}");
    put(&s.root, rel, &text.replace(from, to));
}

#[test]
fn a_record_is_named_after_its_file() {
    let s = copy_of("books");
    edit(&s.root, "datasets/pump-a.json", |v| v["name"] = "other".into());
    assert_eq!(problems(&s), ["datasets/pump-a.json: name: is \"other\", the file is \"pump-a\""]);
}

#[test]
fn the_case_dataset_needs_a_record() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["dataset"] = "pump-x".into());
    assert_eq!(problems(&s), [format!("{PUMP}/case.json: dataset: no record file datasets/pump-x.json")]);
}

#[test]
fn reads_must_include_the_case_dataset() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS}/reads.json"), "{\"datasets\": [\"press-b\"]}\n");
    assert_eq!(problems(&s), [format!("{PRESS}/reads.json: datasets: must include \"press-a\", the dataset in case.json")]);
}

#[test]
fn every_record_read_needs_a_file() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS}/reads.json"), "{\"datasets\": [\"press-a\", \"press-z\"]}\n");
    assert_eq!(problems(&s), [format!("{PRESS}/reads.json: datasets[1]: no record file datasets/press-z.json")]);
}

#[test]
fn an_unknown_field_in_reads_is_a_problem() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS}/reads.json"), "{\"dataset\": [\"press-a\"]}\n");
    assert_eq!(problems(&s), [format!("{PRESS}/reads.json: dataset: unknown field"), format!("{PRESS}/reads.json: datasets: missing")]);
}

#[test]
fn reads_must_not_be_empty_or_repeat() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS}/reads.json"), "{\"datasets\": []}\n");
    assert_eq!(problems(&s), [format!("{PRESS}/reads.json: datasets: is empty")]);
    put(&s.root, &format!("{PRESS}/reads.json"), "{\"datasets\": [\"press-a\", \"press-b\", \"press-a\"]}\n");
    assert_eq!(problems(&s), [format!("{PRESS}/reads.json: datasets[2]: \"press-a\" is listed twice")]);
    put(&s.root, &format!("{PRESS}/reads.json"), "{\"datasets\": [\"press-a\", 7]}\n");
    assert_eq!(problems(&s), [format!("{PRESS}/reads.json: datasets[1]: must be text, found 7")]);
}

#[test]
fn access_must_be_known() {
    let s = copy_of("books");
    edit(&s.root, "datasets/pump-a.json", |v| v["access"] = "free".into());
    assert_eq!(problems(&s), ["datasets/pump-a.json: access: must be one of open, sign-in, by-hand; found \"free\""]);
}

#[test]
fn a_note_is_needed_when_access_is_not_open() {
    let s = copy_of("books");
    edit(&s.root, "datasets/pump-a.json", |v| v["access"] = "sign-in".into());
    assert_eq!(problems(&s), ["datasets/pump-a.json: fetch_note: missing, needed when access is sign-in"]);
}

#[test]
fn publish_needs_a_known_decision() {
    let s = copy_of("books");
    edit(&s.root, "datasets/pump-a.json", |v| v["publish"] = serde_json::json!({"decision": "maybe"}));
    assert_eq!(problems(&s), ["datasets/pump-a.json: publish.decision: must be one of yes, no, undecided; found \"maybe\""]);
}

#[test]
fn a_yes_needs_its_date() {
    let s = copy_of("books");
    edit(&s.root, "datasets/pump-a.json", |v| v["publish"] = serde_json::json!({"decision": "yes"}));
    assert_eq!(problems(&s), ["datasets/pump-a.json: publish.date: missing, needed when the decision is yes"]);
}

#[test]
fn listing_holds_outcome_is_true_or_false() {
    let s = copy_of("books");
    edit(&s.root, "datasets/pump-a.json", |v| v["listing_holds_outcome"] = "yes".into());
    assert_eq!(problems(&s), ["datasets/pump-a.json: listing_holds_outcome: must be true or false"]);
}

#[test]
fn every_problem_of_a_record_is_named_at_once() {
    let s = copy_of("books");
    edit(&s.root, "datasets/pump-a.json", |v| {
        v["fetch_note"] = 5.into();
        v["licence"] = "".into();
        v["shape"] = serde_json::json!(["one-unit", 3]);
        v["manifest"] = serde_json::json!({"rel_path": "files.csv"});
        v["publish"] = "yes".into();
    });
    assert_eq!(
        problems(&s),
        [
            "datasets/pump-a.json: fetch_note: must be text, found 5",
            "datasets/pump-a.json: licence: is blank",
            "datasets/pump-a.json: manifest.sha256: missing",
            "datasets/pump-a.json: publish: must be an object, found \"yes\"",
            "datasets/pump-a.json: shape[1]: must be text, found 3",
        ]
    );
}

#[test]
fn a_record_that_a_done_case_reads_must_be_valid_json() {
    let s = copy_of("books");
    put(&s.root, "datasets/press-b.json", "not json\n");
    let lines = problems(&s);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("datasets/press-b.json: file: not valid JSON"), "{lines:?}");
}

#[test]
fn the_other_fields_of_a_record_are_free() {
    let s = copy_of("books");
    edit(&s.root, "datasets/pump-a.json", |v| {
        v["bytes"] = "many".into();
        v["all_files"] = 3.into();
    });
    ok(&s);
}

#[test]
fn a_record_no_done_case_reads_is_not_judged() {
    let s = copy_of("books");
    put(&s.root, "datasets/oven-a.json", "not json\n");
    edit(&s.root, "datasets/spare.json", |v| {
        v["name"] = "other".into();
        v["access"] = "free".into();
    });
    ok(&s);
}

#[test]
fn a_rule_needs_a_last_used_line() {
    let s = copy_of("books");
    replace_in(&s, "rules/measuring.md", "**Last used:** 2026-01-12-press-drift — one row is one stroke\n", "");
    assert_eq!(problems(&s), ["rules/measuring.md: name-the-unit: no \"Last used\" line"]);
}

#[test]
fn last_used_names_a_case_or_says_not_yet() {
    let s = copy_of("books");
    replace_in(&s, "rules/measuring.md", "**Last used:** 2026-01-05-pump-seal", "**Last used:** 2026-01-06-nothing");
    assert_eq!(
        problems(&s),
        ["rules/measuring.md: count-first: \"Last used\" begins with \"2026-01-06-nothing\", which is neither a case nor \"not yet used\""]
    );
}

#[test]
fn last_used_may_name_an_unfinished_case() {
    let s = copy_of("books");
    replace_in(&s, "rules/measuring.md", "**Last used:** 2026-01-12-press-drift", "**Last used:** 2026-01-20-oven-ramp");
    ok(&s);
}

#[test]
fn a_heading_inside_fenced_code_is_not_a_rule() {
    let s = copy_of("books");
    let text = std::fs::read_to_string(s.root.join("rules/working.md")).unwrap();
    put(
        &s.root,
        "rules/working.md",
        &format!("{text}\nHow a rule is written:\n\n```\n## not-a-rule: an example inside fenced code\n```\n"),
    );
    ok(&s);
}
