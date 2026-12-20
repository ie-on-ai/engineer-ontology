//! `ea methods`: the methods on the list with the cases that used each, those a record's ticks
//! allow, and those no closed case has used. A record named on the command line is opened even
//! when no done case reads it, and the check still does not judge it.

mod common;
use common::*;
use serde_json::json;

const PUMP: &str = "cases/2026-01-05-pump-seal";
const PRESS: &str = "cases/2026-01-12-press-drift";
const OVEN_A: &str = "datasets/oven-a.json";

const OWN_BASELINE: &str = "\
own-baseline: the machine against its own baseline
  when          there is a period known to be normal, or states that are set
  needs         normal-period or set-states
  questions     2, 5
  used in       1 case: Pump seal (against the first week)
";
const CHANGE_POINTS: &str = "\
change-points: change points in a level
  when          the level moves slowly
  needs         slow
  questions     5
  used in       1 case: Press drift
";
const PEER_COMPARE: &str = "\
peer-compare: the machine against its peers
  when          several machines do the same work
  needs         several-units
  questions     3
  used in       not yet
";
const OVEN_A_HAS: &str = "oven-a: one-unit, normal-period, slow\n";

/// Runs `ea methods` with more arguments and returns all three: code, output, error.
fn methods(s: &Scratch, more: &[&str]) -> (i32, String, String) {
    let mut args = vec!["methods"];
    args.extend_from_slice(more);
    ea(&s.root, &args)
}

/// What a run that went well looks like.
fn well(out: String) -> (i32, String, String) {
    (0, out, String::new())
}

#[test]
fn every_method_is_listed_with_its_cases() {
    let s = copy_of("books");
    assert_eq!(methods(&s, &[]), well(format!("{OWN_BASELINE}\n{CHANGE_POINTS}\n{PEER_COMPARE}\n3 methods, 1 not yet used\n")));
}

#[test]
fn not_yet_lists_the_methods_no_case_has_used() {
    let s = copy_of("books");
    assert_eq!(methods(&s, &["--not-yet"]), well(format!("{PEER_COMPARE}\n1 of 3 methods not yet used\n")));
}

#[test]
fn for_a_record_lists_the_methods_its_ticks_allow() {
    let s = copy_of("books");
    assert_eq!(
        methods(&s, &["--for", "oven-a"]),
        well(format!("{OVEN_A_HAS}\n{OWN_BASELINE}\n{CHANGE_POINTS}\n2 of 3 methods fit these ticks\n"))
    );
}

#[test]
fn for_and_not_yet_together() {
    let s = copy_of("books");
    assert_eq!(
        methods(&s, &["--for", "oven-a", "--not-yet"]),
        well(format!("{OVEN_A_HAS}\n0 of 3 methods fit these ticks and are not yet used\n"))
    );
    // One that fits and is not yet used: the record's ticks now say several machines.
    edit(&s.root, OVEN_A, |v| v["shape"] = json!(["several-units"]));
    assert_eq!(
        methods(&s, &["--for", "oven-a", "--not-yet"]),
        well(format!("oven-a: several-units\n\n{PEER_COMPARE}\n1 of 3 methods fits these ticks and is not yet used\n"))
    );
}

#[test]
fn one_method_fits_in_the_singular() {
    let s = copy_of("books");
    assert_eq!(
        methods(&s, &["--for", "pump-a"]),
        well(format!("pump-a: one-unit, normal-period\n\n{OWN_BASELINE}\n1 of 3 methods fits these ticks\n"))
    );
}

#[test]
fn a_need_met_by_any_one_tick_fits() {
    let s = copy_of("books");
    edit(&s.root, OVEN_A, |v| v["shape"] = json!(["set-states"]));
    assert_eq!(methods(&s, &["--for", "oven-a"]), well(format!("oven-a: set-states\n\n{OWN_BASELINE}\n1 of 3 methods fits these ticks\n")));
}

#[test]
fn every_need_of_a_method_must_be_met() {
    let s = copy_of("books");
    edit(&s.root, "lists/methods.json", |v| v[1]["needs"] = json!(["slow", "several-units"]));
    // oven-a is slow but is one machine: change-points no longer fits.
    assert_eq!(methods(&s, &["--for", "oven-a"]).1, format!("{OVEN_A_HAS}\n{OWN_BASELINE}\n1 of 3 methods fits these ticks\n"));
    let (_, out, _) = methods(&s, &[]);
    assert!(out.contains("  needs         slow; several-units\n"), "{out}");
}

#[test]
fn a_record_no_done_case_reads_is_opened_by_name() {
    let s = copy_of("books");
    assert_eq!(methods(&s, &["--for", "oven-a"]).0, 0);
    // The check still does not judge a record that no done case reads.
    put(&s.root, OVEN_A, "not json");
    assert_eq!(ea(&s.root, &["check"]), well("books ok (2 done, 1 in progress)\n".to_string()));
    // And a command that names no record does not open it either.
    assert_eq!(methods(&s, &[]).0, 0);
}

#[test]
fn a_record_without_ticks_says_so() {
    let s = copy_of("books");
    assert_eq!(
        methods(&s, &["--for", "spare"]),
        (1, "datasets/spare.json: shape: not ticked yet, tick it from lists/data-shape.json\n".to_string(), String::new())
    );
    // A shape with nothing in it is not ticked either.
    edit(&s.root, OVEN_A, |v| v["shape"] = json!([]));
    assert_eq!(
        methods(&s, &["--for", "oven-a"]),
        (1, "datasets/oven-a.json: shape: not ticked yet, tick it from lists/data-shape.json\n".to_string(), String::new())
    );
}

#[test]
fn a_misspelt_tick_in_a_named_record_is_a_problem() {
    let s = copy_of("books");
    edit(&s.root, OVEN_A, |v| v["shape"][1] = "nromal".into());
    assert_eq!(
        methods(&s, &["--for", "oven-a"]),
        (1, "datasets/oven-a.json: shape[1]: \"nromal\" is not a tick on lists/data-shape.json\n".to_string(), String::new())
    );
}

#[test]
fn a_named_record_that_is_not_json_is_a_problem() {
    let s = copy_of("books");
    put(&s.root, OVEN_A, "{\"name\": ");
    let (code, out, err) = methods(&s, &["--for", "oven-a"]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with("datasets/oven-a.json: file: not valid JSON"), "{out}");
}

#[test]
fn a_named_record_is_read_as_a_record_of_a_done_case_is() {
    let s = copy_of("books");
    edit(&s.root, OVEN_A, |v| v["access"] = "free".into());
    let (code, out, err) = methods(&s, &["--for", "oven-a"]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with("datasets/oven-a.json: access: "), "{out}");
}

#[test]
fn a_name_with_no_record_is_a_wrong_command_line() {
    let s = copy_of("books");
    assert_eq!(methods(&s, &["--for", "nothing"]), (2, String::new(), "ea: --for: no record named \"nothing\" in datasets/\n".to_string()));
    // A name is a record's name and never a path: the index is a JSON file, but it is no record.
    assert_eq!(
        methods(&s, &["--for", "../cases/index"]),
        (2, String::new(), "ea: --for: no record named \"../cases/index\" in datasets/\n".to_string())
    );
}

#[test]
fn a_done_case_without_tags_is_left_out_and_named() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP}/tags.json"));
    let (code, out, err) = methods(&s, &[]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("  questions     2, 5\n  used in       not yet\n\nchange-points: "), "{out}");
    assert!(out.ends_with("\n3 methods, 2 not yet used\n\n1 closed case has no tags and is left out: 2026-01-05-pump-seal\n"), "{out}");

    remove(&s.root, &format!("{PRESS}/tags.json"));
    let (code, out, _) = methods(&s, &["--not-yet"]);
    assert_eq!(code, 0);
    assert!(
        out.ends_with(
            "\n3 of 3 methods not yet used\n\n2 closed cases have no tags and are left out: 2026-01-05-pump-seal, 2026-01-12-press-drift\n"
        ),
        "{out}"
    );
}

#[test]
fn a_method_on_no_list_in_a_case_is_not_a_use() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS}/tags.json"), |v| v["methods"] = json!(["made-up"]));
    let (code, out, err) = methods(&s, &[]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("  questions     5\n  used in       not yet\n\npeer-compare: "), "{out}");
    assert!(out.ends_with("\n3 methods, 2 not yet used\n"), "{out}");
    assert!(!out.contains("made-up"), "{out}");
}

#[test]
fn several_cases_of_one_method_are_counted_and_named_in_id_order() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS}/tags.json"), |v| v["methods"] = json!(["change-points", "own-baseline"]));
    let (_, out, _) = methods(&s, &[]);
    assert!(out.contains("  used in       2 cases: Pump seal (against the first week); Press drift\n"), "{out}");
}

#[test]
fn a_blank_note_is_no_note() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["method_notes"]["own-baseline"] = "  ".into());
    let (_, out, _) = methods(&s, &[]);
    assert!(out.contains("  used in       1 case: Pump seal\n"), "{out}");
    let (_, out, _) = methods(&s, &["--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v[0]["cases"], json!([{"id": "2026-01-05-pump-seal", "short": "Pump seal"}]));
}

#[test]
fn long_text_wraps_at_100_characters() {
    let s = copy_of("books");
    let long = "word ".repeat(60);
    edit(&s.root, "lists/methods.json", |v| {
        v[0]["title"] = long.trim_end().into();
        v[0]["when"] = long.trim_end().into();
    });
    let (code, out, _) = methods(&s, &[]);
    assert_eq!(code, 0);
    assert!(out.lines().all(|line| line.chars().count() <= 100 && !line.ends_with(' ')), "{out}");
    // The title goes on under the method's id, the value under itself.
    assert!(out.starts_with("own-baseline: word word"), "{out}");
    assert!(out.contains("\n    word word"), "{out}");
    assert!(out.contains("\n  when          word word"), "{out}");
    assert!(out.contains("\n                word word"), "{out}");
}

#[test]
fn a_repo_without_lists_says_so() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    assert_eq!(methods(&s, &[]), (1, String::new(), "ea: this repository has no lists/, so there is nothing to sort by\n".to_string()));
    assert_eq!(
        methods(&s, &["--for", "oven-a", "--json"]),
        (1, String::new(), "ea: this repository has no lists/, so there is nothing to sort by\n".to_string())
    );
}

#[test]
fn methods_as_json() {
    let s = copy_of("books");
    let (code, out, err) = methods(&s, &["--json"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.ends_with("]\n"), "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 3);
    assert_eq!(
        v[0],
        json!({
            "id": "own-baseline",
            "title": "the machine against its own baseline",
            "when": "there is a period known to be normal, or states that are set",
            "questions": [2, 5],
            "needs": [["normal-period", "set-states"]],
            "cases": [{"id": "2026-01-05-pump-seal", "short": "Pump seal", "note": "against the first week"}]
        })
    );
    let keys: Vec<&str> = v[0].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["id", "title", "when", "questions", "needs", "cases"]);
    assert_eq!(v[1]["needs"], json!([["slow"]]));
    assert_eq!(v[1]["cases"], json!([{"id": "2026-01-12-press-drift", "short": "Press drift"}]));
    assert_eq!(v[2]["cases"], json!([]));
}

#[test]
fn json_takes_the_same_narrowing() {
    let s = copy_of("books");
    let ids = |more: &[&str]| -> Vec<String> {
        let (code, out, err) = methods(&s, more);
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        v.as_array().unwrap().iter().map(|method| method["id"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(ids(&["--json", "--not-yet"]), ["peer-compare"]);
    assert_eq!(ids(&["--json", "--for", "oven-a"]), ["own-baseline", "change-points"]);
    assert_eq!(ids(&["--json", "--for", "oven-a", "--not-yet"]), Vec::<String>::new());
}

#[test]
fn as_json_the_line_about_cases_without_tags_goes_to_standard_error() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP}/tags.json"));
    let (code, out, err) = methods(&s, &["--json"]);
    assert_eq!(code, 0);
    assert_eq!(err, "ea: 1 closed case has no tags and is left out: 2026-01-05-pump-seal\n");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v[0]["cases"], json!([]));
}

#[test]
fn a_file_of_a_done_case_that_does_not_read_stops_it() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS}/case.json"), "{\"id\": ");
    let (code, out, err) = methods(&s, &[]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert!(out.contains(&format!("{PRESS}/case.json: file: not valid JSON")), "{out}");
    assert!(!out.contains("own-baseline"), "{out}");
}

#[test]
fn a_record_is_named_by_name_file_or_path() {
    let s = copy_of("books");
    let by_name = methods(&s, &["--for", "oven-a"]);
    for typed in ["oven-a.json", "datasets/oven-a.json"] {
        assert_eq!(methods(&s, &["--for", typed]), by_name, "{typed}");
    }
    assert_eq!(
        methods(&s, &["--for", "../cases/index"]),
        (2, String::new(), "ea: --for: no record named \"../cases/index\" in datasets/\n".to_string())
    );
    assert_eq!(methods(&s, &["--for", ""]), (2, String::new(), "ea: --for: no record named \"\" in datasets/\n".to_string()));
}
