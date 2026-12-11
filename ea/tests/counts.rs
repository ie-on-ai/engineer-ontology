//! `ea counts`: counted from the files as they stand. Nothing of an unfinished case moves a
//! number counted over done cases, and no number is printed from a repo that does not read.

mod common;
use common::*;
use serde_json::json;

const PUMP: &str = "cases/2026-01-05-pump-seal";
const PRESS: &str = "cases/2026-01-12-press-drift";
const OVEN: &str = "cases/2026-01-20-oven-ramp";

const TEXT: &str = "\
cases        2 done, 1 in progress
by question  1: 0    2: 1    3: 0    4: 0    5: 1
hypotheses   5       supported 2    rejected 2    cannot tell 1
findings     3
rules        3       measuring 2    working 1
tests        3
records      5       read by a done case 3
";

/// Runs `ea counts --json`, expects exit code 0, and returns the object printed.
fn counted(s: &Scratch) -> serde_json::Value {
    let (code, out, err) = ea(&s.root, &["counts", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    serde_json::from_str(&out).unwrap()
}

#[test]
fn counts_print_as_text() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["counts"]), (0, TEXT.to_string(), String::new()));
}

#[test]
fn counts_print_as_json_in_a_fixed_order() {
    let s = copy_of("books");
    let (code, out, _) = ea(&s.root, &["counts", "--json"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let names: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(
        names,
        [
            "cases_done",
            "cases_in_progress",
            "q1",
            "q2",
            "q3",
            "q4",
            "q5",
            "q1_tagged",
            "q2_tagged",
            "q3_tagged",
            "q4_tagged",
            "q5_tagged",
            "hypotheses",
            "supported",
            "rejected",
            "cannot_tell",
            "findings",
            "rules",
            "rules_measuring",
            "rules_working",
            "tests",
            "records",
            "records_read"
        ]
    );
    assert_eq!(v["q3"], 0);
    assert_eq!(v["q3_tagged"], 1);
    assert_eq!(v["records_read"], 3);
}

#[test]
fn counts_as_json_have_one_name_to_a_line() {
    let s = copy_of("books");
    let (_, out, _) = ea(&s.root, &["counts", "--json"]);
    assert!(out.starts_with("{\n  \"cases_done\": 2,\n  \"cases_in_progress\": 1,\n  \"q1\": 0,\n"), "{out}");
    assert!(out.ends_with("  \"records_read\": 3\n}\n"), "{out}");
}

#[test]
fn an_unfinished_case_moves_nothing_counted_over_done_cases() {
    let s = copy_of("books");
    edit(&s.root, &format!("{OVEN}/case.json"), |v| {
        v["status"] = "testing".into();
        v["hypotheses"] = json!([{"id": "H1", "statement": "made up", "status": "proposed"}]);
        v["findings"] = json!([{"id": "F1", "statement": "made up"}]);
    });
    put(&s.root, &format!("{OVEN}/tests/test-oven.R"), "stopifnot(TRUE)\n");
    assert_eq!(ea(&s.root, &["counts"]), (0, TEXT.to_string(), String::new()));
}

#[test]
fn records_are_counted_as_the_files_stand() {
    let s = copy_of("books");
    put(&s.root, "datasets/extra.json", "{\"name\": \"extra\"}\n");
    let (code, out, _) = ea(&s.root, &["counts"]);
    assert_eq!(code, 0);
    assert_eq!(out.lines().last(), Some("records      6       read by a done case 3"));
}

#[test]
fn rule_files_are_listed_largest_first_then_by_name() {
    let s = copy_of("books");
    put(&s.root, "rules/r.md", "## use-brackets: made up\n\n**Last used:** not yet used here\n");
    let (code, out, _) = ea(&s.root, &["counts"]);
    assert_eq!(code, 0);
    assert_eq!(out.lines().nth(4), Some("rules        4       measuring 2    r 1    working 1"));
}

#[test]
fn counts_stop_when_a_file_does_not_read() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS}/case.json"), "{ \"id\":");
    for args in [&["counts"][..], &["counts", "--json"][..]] {
        let (code, out, err) = ea(&s.root, args);
        assert_eq!((code, err.as_str()), (1, ""), "{out}");
        assert_eq!(out.lines().count(), 1, "{out}");
        assert!(out.starts_with(&format!("{PRESS}/case.json: file: not valid JSON")), "{out}");
    }
}

#[test]
fn counts_go_on_when_the_books_only_disagree() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["machine"] = "lathe".into());
    assert_eq!(ea(&s.root, &["counts"]), (0, TEXT.to_string(), String::new()));
}

#[test]
fn a_done_case_without_tags_counts_under_its_own_question() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PRESS}/tags.json"));
    let v = counted(&s);
    assert_eq!((&v["q3_tagged"], &v["q5_tagged"]), (&json!(0), &json!(1)));
}

#[test]
fn tags_that_list_no_question_count_as_no_tags() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS}/tags.json"), |v| v["questions"] = json!([]));
    let v = counted(&s);
    assert_eq!((&v["q3_tagged"], &v["q5_tagged"]), (&json!(0), &json!(1)));
}

#[test]
fn a_question_listed_twice_counts_once() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS}/tags.json"), |v| v["questions"] = json!([5, 3, 5]));
    let v = counted(&s);
    assert_eq!((&v["q3_tagged"], &v["q5_tagged"]), (&json!(1), &json!(1)));
}

#[test]
fn a_record_named_twice_is_read_once() {
    let s = copy_of("books");
    // The pump case now reads the press's second record too: still three records in all.
    put(&s.root, &format!("{PUMP}/reads.json"), "{\"datasets\": [\"pump-a\", \"press-b\"]}\n");
    assert_eq!(counted(&s)["records_read"], 3);
}
