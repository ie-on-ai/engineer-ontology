//! `ea lessons`: the closed cases' review lines and rules added, narrowed by the listings'
//! filters and by words in the lessons themselves.

mod common;
use common::*;
use serde_json::{Value, json};

const PRESS_CASE: &str = "cases/2026-01-12-press-drift";

const PUMP: &str = "\
2026-01-05-pump-seal  Pump seal
    pump; own-baseline
    review  The first rule counted the day of the change itself.
    rule    count-first: Count the units and the events before any statistics.
";
const PUMP_RULE: &str = "\
2026-01-05-pump-seal  Pump seal
    pump; own-baseline
    rule    count-first: Count the units and the events before any statistics.
";
const PRESS: &str = "\
2026-01-12-press-drift  Press drift
    press; change-points
    review  Plot the level, not only the limit.
    rule    name-the-unit: Say what one row is before comparing rows.
    rule    ask-before-test: Write the decision rule before the test runs.
";

fn lessons(s: &Scratch, more: &[&str]) -> (i32, String, String) {
    let mut args = vec!["lessons"];
    args.extend_from_slice(more);
    ea(&s.root, &args)
}

fn with_lessons(s: &Scratch) {
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |tags| {
        tags["review"] = json!(["Plot the level, not only the limit."]);
        tags["rules_added"] = json!(["name-the-unit", "ask-before-test"]);
    });
}

fn ok(text: String) -> (i32, String, String) {
    (0, text, String::new())
}

#[test]
fn lessons_list_each_closed_case_with_its_review_lines_and_rules() {
    let s = copy_of("books");
    assert_eq!(lessons(&s, &[]), ok(format!("{PUMP}\n2 lessons in 1 closed case\n")));
    with_lessons(&s);
    assert_eq!(lessons(&s, &[]), ok(format!("{PUMP}{PRESS}\n5 lessons in 2 closed cases\n")));
}

#[test]
fn filters_narrow_the_cases_whose_lessons_are_listed() {
    let s = copy_of("books");
    with_lessons(&s);
    let press = ok(format!("{PRESS}\n3 lessons in 1 closed case\n"));
    assert_eq!(lessons(&s, &["--method", "change-points"]), press);
    assert_eq!(lessons(&s, &["--machine", "pump"]), ok(format!("{PUMP}\n2 lessons in 1 closed case\n")));
    assert_eq!(lessons(&s, &["--group", "forming-machines"]), press);
}

#[test]
fn words_find_lessons_on_any_machine() {
    let s = copy_of("books");
    with_lessons(&s);
    let head = "2026-01-12-press-drift  Press drift\n    press; change-points\n";
    let one = |line: &str| ok(format!("{head}{line}\n1 lesson in 1 closed case\n"));
    assert_eq!(lessons(&s, &["--text", "limit"]), one("    review  Plot the level, not only the limit.\n"));
    assert_eq!(lessons(&s, &["--text", "count"]), ok(format!("{PUMP}\n2 lessons in 1 closed case\n")));
    assert_eq!(lessons(&s, &["--text", "row"]), one("    rule    name-the-unit: Say what one row is before comparing rows.\n"));
    assert_eq!(lessons(&s, &["--text", "ask"]), one("    rule    ask-before-test: Write the decision rule before the test runs.\n"));
    assert_eq!(lessons(&s, &["--text", "zebra"]), ok("no lesson\n".to_string()));
}

#[test]
fn a_rule_without_a_heading_shows_its_id_alone() {
    let s = copy_of("books");
    put(&s.root, "rules/extra.md", "# Extra\n\n## bare-rule\n");
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |tags| {
        tags["rules_added"] = json!(["bare-rule", "no-such-rule"]);
        tags["review"] = json!([]);
    });
    let (code, out, _) = lessons(&s, &[]);
    assert_eq!(code, 0);
    assert!(out.contains("    rule    bare-rule\n    rule    no-such-rule\n"), "{out}");
}

#[test]
fn blank_lessons_are_left_out() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |tags| {
        tags["review"] = json!(["", "  "]);
        tags["rules_added"] = json!([" "]);
    });
    assert_eq!(lessons(&s, &[]), ok(format!("{PUMP}\n2 lessons in 1 closed case\n")));
}

#[test]
fn a_long_lesson_wraps_under_its_own_text() {
    let s = copy_of("books");
    let words: Vec<String> = (1..=30).map(|n| format!("w{n:02}")).collect();
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |tags| {
        tags["review"] = json!([words.join(" ")]);
        tags["rules_added"] = json!([]);
    });
    let (code, out, _) = lessons(&s, &[]);
    assert_eq!(code, 0);
    let wanted = format!("    review  {}\n{}{}\n", words[..22].join(" "), " ".repeat(12), words[22..].join(" "));
    assert!(out.contains(&wanted), "{out}");
}

#[test]
fn the_lessons_as_json_and_as_a_table() {
    let s = copy_of("books");
    with_lessons(&s);
    let (code, out, _) = lessons(&s, &["--json"]);
    assert_eq!(code, 0);
    let list: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 5);
    assert_eq!(
        list[0],
        json!({"case": "2026-01-05-pump-seal", "short": "Pump seal", "machine": "pump", "methods": ["own-baseline"], "from": "review", "text": "The first rule counted the day of the change itself."})
    );
    assert_eq!(
        list[1],
        json!({"case": "2026-01-05-pump-seal", "short": "Pump seal", "machine": "pump", "methods": ["own-baseline"], "from": "rule", "rule": "count-first", "text": "Count the units and the events before any statistics."})
    );
    let table = "\
| Case | Machine | Methods | From | Lesson |
|---|---|---|---|---|
| 2026-01-05-pump-seal | pump | own-baseline | review | The first rule counted the day of the change itself. |
| 2026-01-05-pump-seal | pump | own-baseline | rule | count-first: Count the units and the events before any statistics. |
| 2026-01-12-press-drift | press | change-points | review | Plot the level, not only the limit. |
| 2026-01-12-press-drift | press | change-points | rule | name-the-unit: Say what one row is before comparing rows. |
| 2026-01-12-press-drift | press | change-points | rule | ask-before-test: Write the decision rule before the test runs. |
";
    assert_eq!(lessons(&s, &["--md"]), ok(table.to_string()));
}

#[test]
fn the_lessons_refuse_as_the_hypotheses_do() {
    let s = copy_of("books");
    assert_eq!(
        lessons(&s, &["--status", "context"]),
        (2, String::new(), "ea: --status: a case that is not done is read for its status alone, so only ea cases lists it\n".to_string())
    );
    assert_eq!(lessons(&s, &["--text", ""]), (2, String::new(), "ea: --text: no words given\n".to_string()));
    let hypotheses = ea(&s.root, &["hypotheses", "--method", "nothing-like-this"]);
    assert_eq!(hypotheses.0, 2);
    assert_eq!(lessons(&s, &["--method", "nothing-like-this"]), hypotheses);
}

#[test]
fn the_text_help_of_the_lessons_says_where_they_look() {
    let s = copy_of("books");
    let line = "With these words: in a review line, or in a rule's id and title";
    let (_, help, _) = ea(&s.root, &["lessons", "--help"]);
    assert!(help.contains(line), "{help}");
    let (_, other, _) = ea(&s.root, &["hypotheses", "--help"]);
    assert!(!other.contains(line), "{other}");
    assert!(other.contains("--text"), "{other}");
}

#[test]
fn a_rule_id_with_outer_spaces_is_shown_trimmed() {
    let s = copy_of("books");
    with_lessons(&s);
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |tags| {
        tags["review"] = json!([]);
        tags["rules_added"] = json!([" ask-before-test "]);
    });
    let line = "    rule    ask-before-test: Write the decision rule before the test runs.\n";
    let head = "2026-01-12-press-drift  Press drift\n    press; change-points\n";
    assert_eq!(lessons(&s, &[]), ok(format!("{PUMP}{head}{line}\n3 lessons in 2 closed cases\n")));
    let (_, md, _) = lessons(&s, &["--md"]);
    assert!(md.contains("| rule | ask-before-test: Write the decision rule before the test runs. |"), "{md}");
}

#[test]
fn a_blank_rule_entry_does_not_match_a_heading_without_an_id() {
    let s = copy_of("books");
    put(&s.root, "rules/extra.md", "# Extra\n\n## : orphan title\n");
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |tags| {
        tags["review"] = json!([]);
        tags["rules_added"] = json!(["name-the-unit", " "]);
    });
    let (code, out, _) = lessons(&s, &[]);
    assert_eq!(code, 0);
    assert!(out.contains("    rule    name-the-unit: Say what one row is before comparing rows.\n"), "{out}");
    assert!(!out.contains("orphan"), "{out}");
    assert!(out.ends_with("\n3 lessons in 2 closed cases\n"), "{out}");
}

#[test]
fn a_done_case_without_tags_is_named_as_the_hypotheses_name_it() {
    let s = copy_of("books");
    with_lessons(&s);
    remove(&s.root, "cases/2026-01-05-pump-seal/tags.json");
    let (_, hyp, _) = ea(&s.root, &["hypotheses"]);
    let (_, _, hyp_json_err) = ea(&s.root, &["hypotheses", "--json"]);
    let untagged = hyp.rsplit_once("\n\n").unwrap().1.to_string();
    assert!(!untagged.is_empty() && !hyp_json_err.is_empty());
    let (code, out, _) = lessons(&s, &[]);
    assert_eq!(code, 0);
    assert!(out.ends_with(&format!("\n\n{untagged}")), "{out}");
    let (code, json_out, err) = lessons(&s, &["--json"]);
    assert_eq!(code, 0);
    assert_eq!(err, hyp_json_err);
    assert!(!json_out.contains(&untagged));
}

#[test]
fn a_rule_a_case_extended_is_a_lesson_of_that_case_after_the_rules_it_added() {
    let s = copy_of("books");
    with_lessons(&s);
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |tags| tags["rules_extended"] = json!(["count-first"]));
    let extends = "    extends count-first: Count the units and the events before any statistics.\n";
    assert_eq!(lessons(&s, &[]), ok(format!("{PUMP}{PRESS}{extends}\n6 lessons in 2 closed cases\n")));
    // Words find it by the rule's id and title, as they find a rule added.
    let press = "2026-01-12-press-drift  Press drift\n    press; change-points\n";
    assert_eq!(lessons(&s, &["--text", "events"]), ok(format!("{PUMP_RULE}{press}{extends}\n2 lessons in 2 closed cases\n")));
}

#[test]
fn a_rule_extended_as_json_and_as_a_table() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |tags| tags["rules_extended"] = json!([" count-first ", " "]));
    let (code, out, _) = lessons(&s, &["--json"]);
    assert_eq!(code, 0);
    let list: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 3);
    assert_eq!(
        list[2],
        json!({"case": "2026-01-12-press-drift", "short": "Press drift", "machine": "press", "methods": ["change-points"], "from": "extended", "rule": "count-first", "text": "Count the units and the events before any statistics."})
    );
    let (_, md, _) = lessons(&s, &["--md"]);
    assert!(md.ends_with("| 2026-01-12-press-drift | press | change-points | extended | count-first: Count the units and the events before any statistics. |\n"), "{md}");
}

#[test]
fn the_help_of_the_lessons_names_the_rules_extended() {
    let s = copy_of("books");
    let (_, help, _) = ea(&s.root, &["--help"]);
    assert!(help.contains("each review line, rule added and rule extended"), "{help}");
}
