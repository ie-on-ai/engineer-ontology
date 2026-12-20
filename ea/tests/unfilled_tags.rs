//! A closed case whose tags name no machine kind has nothing to be sorted by: so it is when its
//! `tags.json` is still the template's, with every field there and every field blank. Every
//! look-up takes such a case as one without tags: it leaves the case out, or lists it with what
//! it has, and names it. `ea check` goes on saying what the tags lack.

mod common;
use common::*;

const PUMP_ID: &str = "2026-01-05-pump-seal";
const PUMP_TAGS: &str = "cases/2026-01-05-pump-seal/tags.json";

/// The tags as the case template has them.
const TEMPLATE: &str = r#"{
  "short": "", "data": "", "questions": [], "machine": "", "part": "",
  "goes_wrong": [], "faults_from": [], "hold_back": [], "methods": [], "method_notes": {},
  "hypotheses": {}, "review": [], "rules_added": []
}"#;

/// The look-ups, each in the ways it can be asked.
const LOOK_UPS: [&[&str]; 21] = [
    &["methods"],
    &["methods", "--json"],
    &["methods", "--not-yet"],
    &["methods", "--for", "oven-a"],
    &["like", "--machine", "pump"],
    &["like", "--group", "fluid-machines"],
    &["like", "--fails", "leak"],
    &["like", "--record", "oven-a"],
    &["like", "--text", "seal"],
    &["cases"],
    &["cases", "--json"],
    &["cases", "--md"],
    &["cases", "--machine", "pump"],
    &["cases", "--question", "2"],
    &["hypotheses"],
    &["hypotheses", "--json"],
    &["hypotheses", "--kind", "shows"],
    &["records"],
    &["records", "--machine", "pump"],
    &["coverage"],
    &["show", "pump-seal"],
];

/// What each look-up gives on a copy of the books, after a change to the copy.
fn looked_up(change: impl FnOnce(&Scratch)) -> Vec<(i32, String, String)> {
    let s = copy_of("books");
    change(&s);
    LOOK_UPS.iter().map(|args| ea(&s.root, args)).collect()
}

/// Every look-up gives the same for the two states of the books, to the letter.
fn the_same(one: &[(i32, String, String)], other: &[(i32, String, String)]) {
    for ((args, one), other) in LOOK_UPS.iter().zip(one).zip(other) {
        assert_eq!(one, other, "{args:?}");
    }
}

#[test]
fn the_templates_tags_are_no_tags_in_every_look_up() {
    let without = looked_up(|s| remove(&s.root, PUMP_TAGS));
    let blank = looked_up(|s| put(&s.root, PUMP_TAGS, TEMPLATE));
    the_same(&blank, &without);
}

#[test]
fn tags_that_name_no_machine_kind_are_no_tags() {
    // The other fields may be filled: without a machine kind there is nothing to sort the case by.
    let without = looked_up(|s| remove(&s.root, PUMP_TAGS));
    let no_machine = looked_up(|s| edit(&s.root, PUMP_TAGS, |v| v["machine"] = " ".into()));
    the_same(&no_machine, &without);
}

#[test]
fn a_case_with_the_templates_tags_is_left_out_and_named() {
    let s = copy_of("books");
    put(&s.root, PUMP_TAGS, TEMPLATE);
    let left_out = format!("\n1 closed case has no tags and is left out: {PUMP_ID}\n");

    let (code, out, err) = ea(&s.root, &["like", "--machine", "pump"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.starts_with("Same machine kind: pump (no closed case)\n") && out.ends_with(&left_out), "{out}");

    // It stands in no row of its own: there is no machine kind without a name, and no group for it.
    let (code, out, err) = ea(&s.root, &["like", "--text", "seal"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(!out.contains("machine kind :") && !out.contains("Same machine kind:  ") && out.ends_with(&left_out), "{out}");
    let (code, out, err) = ea(&s.root, &["coverage"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(!out.contains("no group") && out.ends_with(&left_out), "{out}");

    // A listing shows it with what it has, and names it.
    let (code, out, err) = ea(&s.root, &["cases"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.starts_with(&format!("{PUMP_ID}    -\n    question 2; no tags; 2 hypotheses: 1 supported, 0 rejected, 1 cannot tell\n")),
        "{out}"
    );
    assert!(out.ends_with(&format!("2 closed cases\n\n1 closed case has no tags: {PUMP_ID}\n")), "{out}");

    let (code, out, err) = ea(&s.root, &["show", "pump-seal"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("none yet (bin/ea check says what a closed case owes)\n"), "{out}");
}

#[test]
fn the_check_still_says_what_the_templates_tags_lack() {
    let s = copy_of("books");
    put(&s.root, PUMP_TAGS, TEMPLATE);
    let problems = problems_of_the_books(&s.root);
    for field in ["short: is blank", "machine: is blank", "methods: is empty", "hypotheses: H1 has no kind"] {
        assert!(problems.contains(&format!("{PUMP_TAGS}: {field}")), "{field}: {problems:?}");
    }
}
