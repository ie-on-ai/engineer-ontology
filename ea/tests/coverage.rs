//! `ea coverage`: what has been done, as four grids: closed cases by group and question,
//! methods by use, hypotheses by kind and verdict, and ticks by record. Each grid adds up: what
//! is on no list, or has no kind or verdict yet, stands in a row or a column of its own.

mod common;
use common::*;
use serde_json::json;

const PUMP_CASE: &str = "cases/2026-01-05-pump-seal";
const PRESS_CASE: &str = "cases/2026-01-12-press-drift";

const COVERAGE: &str = "\
Closed cases by group and question (a case counts under each question it answers)

                  1  2  3  4  5
Fluid machines    .  1  .  .  .
Forming machines  .  .  1  .  1

Methods by use

1  own-baseline
    Pump seal
1  change-points
    Press drift
0  peer-compare

Hypotheses by kind and verdict

         supported  rejected  cannot tell
shows    1          1         0
beats    0          1         1
changed  1          0         0

Ticks by record (2 of the 3 records read by a closed case are ticked)

units
    one-unit 2, several-units 0
known-state
    normal-period 1, set-states 0
pace
    slow 1
";

fn coverage(s: &Scratch) -> (i32, String, String) {
    ea(&s.root, &["coverage"])
}

/// Runs `ea coverage`, expects it to go well, and returns the body of one grid: the first is 1.
fn grid(s: &Scratch, number: usize) -> String {
    let (code, out, err) = coverage(s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    // A head, a blank line, a body, a blank line: the bodies are every second part.
    out.split("\n\n").nth(number * 2 - 1).unwrap_or_else(|| panic!("no grid {number}: {out}")).trim_end_matches('\n').to_string()
}

#[test]
fn the_four_grids_print() {
    let s = copy_of("books");
    assert_eq!(coverage(&s), (0, COVERAGE.to_string(), String::new()));
}

#[test]
fn a_group_without_a_case_has_a_row_of_dots() {
    let s = copy_of("books");
    edit(&s.root, "lists/equipment.json", |v| {
        let group = json!({"id": "thermal-machines", "title": "Thermal machines", "does": "heat a part", "machines": [{"id": "oven", "title": "oven"}]});
        v.as_array_mut().unwrap().push(group);
    });
    assert_eq!(
        grid(&s, 1),
        "                  1  2  3  4  5\nFluid machines    .  1  .  .  .\nForming machines  .  .  1  .  1\nThermal machines  .  .  .  .  ."
    );
}

#[test]
fn methods_are_listed_most_used_first_and_in_list_order_among_equals() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |v| v["methods"] = json!(["change-points", "own-baseline"]));
    assert_eq!(grid(&s, 2), "2  own-baseline\n    Pump seal; Press drift\n1  change-points\n    Press drift\n0  peer-compare");
}

#[test]
fn a_done_case_without_tags_is_named() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP_CASE}/tags.json"));
    let (code, out, err) = coverage(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.ends_with("\n    slow 1\n\n1 closed case has no tags and is left out: 2026-01-05-pump-seal\n"), "{out}");
    // It is in none of the three grids that go by tags.
    assert_eq!(grid(&s, 1), "                  1  2  3  4  5\nFluid machines    .  .  .  .  .\nForming machines  .  .  1  .  1");
    assert_eq!(grid(&s, 2), "1  change-points\n    Press drift\n0  own-baseline\n0  peer-compare");
    assert_eq!(
        grid(&s, 3),
        "         supported  rejected  cannot tell\nshows    0          1         0\nbeats    0          1         0\nchanged  1          0         0"
    );
    // The ticks go by the records that a closed case reads, with tags or without.
    assert!(
        out.contains("\nTicks by record (2 of the 3 records read by a closed case are ticked)\n\nunits\n    one-unit 2, several-units 0\n"),
        "{out}"
    );
}

#[test]
fn a_kind_on_no_list_has_its_own_row() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |v| v["hypotheses"]["H3"] = "guess".into());
    assert_eq!(
        grid(&s, 3),
        "         supported  rejected  cannot tell\nshows    1          1         0\nbeats    0          0         1\nchanged  1          0         0\nguess    0          1         0"
    );
}

#[test]
fn a_hypothesis_without_a_kind_or_a_verdict_is_still_counted() {
    // The check says what is missing. The grid goes on, and still adds up to the hypotheses.
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| {
        v["hypotheses"].as_object_mut().unwrap().remove("H2");
    });
    edit(&s.root, &format!("{PRESS_CASE}/case.json"), |v| {
        v["verdicts"].as_array_mut().unwrap().pop();
    });
    // The head begins with spaces, so it is not written after a line break that would eat them.
    let without = "         supported  rejected  cannot tell  no verdict
shows    1          1         0            0
beats    0          0         0            1
changed  1          0         0            0
no kind  0          0         1            0";
    assert_eq!(grid(&s, 3), without);
    // A kind that is blank is no kind.
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["hypotheses"]["H2"] = " ".into());
    assert_eq!(grid(&s, 3), without);
}

#[test]
fn what_has_no_kind_comes_after_every_kind() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| {
        v["hypotheses"].as_object_mut().unwrap().remove("H2");
    });
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |v| v["hypotheses"]["H3"] = "guess".into());
    let rows: Vec<String> = grid(&s, 3).lines().skip(1).map(|line| line.split("  ").next().unwrap().to_string()).collect();
    assert_eq!(rows, ["shows", "beats", "changed", "guess", "no kind"]);
}

#[test]
fn a_machine_kind_in_no_group_has_its_own_row() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["machine"] = "lathe".into());
    assert_eq!(
        grid(&s, 1),
        "                  1  2  3  4  5\nFluid machines    .  .  .  .  .\nForming machines  .  .  1  .  1\nno group          .  1  .  .  ."
    );
}

#[test]
fn a_method_on_no_list_is_listed_with_its_cases() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["methods"] = json!(["own-baseline", "by-eye"]));
    assert_eq!(grid(&s, 2), "1  own-baseline\n    Pump seal\n1  change-points\n    Press drift\n1  by-eye\n    Pump seal\n0  peer-compare");
}

#[test]
fn a_tick_on_no_list_has_a_row_of_its_own() {
    let s = copy_of("books");
    edit(&s.root, "datasets/press-a.json", |v| v["shape"] = json!(["one-unit", "slow", "odd-tick", "odd-tick"]));
    edit(&s.root, "datasets/pump-a.json", |v| v["shape"] = json!(["one-unit", "normal-period", "odd-tick", "another"]));
    assert_eq!(
        grid(&s, 4),
        "units\n    one-unit 2, several-units 0\nknown-state\n    normal-period 1, set-states 0\npace\n    slow 1\non no list\n    odd-tick 2, another 1"
    );
}

#[test]
fn a_record_counts_once_for_a_tick_whoever_reads_it() {
    let s = copy_of("books");
    put(&s.root, &format!("{PUMP_CASE}/reads.json"), "{\"datasets\": [\"pump-a\", \"press-a\"]}");
    edit(&s.root, "datasets/press-b.json", |v| v["shape"] = json!(["slow", "slow"]));
    let (_, out, _) = coverage(&s);
    assert!(out.contains("\nTicks by record (3 of the 3 records read by a closed case are ticked)\n"), "{out}");
    assert_eq!(grid(&s, 4), "units\n    one-unit 2, several-units 0\nknown-state\n    normal-period 1, set-states 0\npace\n    slow 2");
}

#[test]
fn a_tick_and_its_number_stay_on_one_line() {
    let s = copy_of("books");
    // The first tick with its number leaves room for the second tick's name, and not for its number.
    let first = format!("t{}", "x".repeat(79));
    edit(&s.root, "lists/data-shape.json", |v| {
        let ticks = json!([{"id": first, "title": "made up"}, {"id": "second-tick1", "title": "made up"}]);
        v.as_array_mut().unwrap().push(json!({"question": "many", "asks": "Made up?", "ticks": ticks}));
    });
    assert!(grid(&s, 4).ends_with(&format!("\nmany\n    {first} 0,\n    second-tick1 0")), "{}", grid(&s, 4));
}

#[test]
fn a_cases_name_stays_on_one_line() {
    let s = copy_of("books");
    // The pump's name leaves room for "Press", and not for "drift".
    let long = format!("P{}", "x".repeat(87));
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["short"] = long.clone().into());
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |v| v["methods"] = json!(["change-points", "own-baseline"]));
    assert!(grid(&s, 2).starts_with(&format!("2  own-baseline\n    {long};\n    Press drift\n1  change-points\n")), "{}", grid(&s, 2));
}

#[test]
fn a_case_whose_short_name_is_blank_goes_by_its_id() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["short"] = " ".into());
    assert!(grid(&s, 2).starts_with("1  own-baseline\n    2026-01-05-pump-seal\n"));
}

#[test]
fn a_group_whose_title_is_blank_goes_by_its_id() {
    let s = copy_of("books");
    edit(&s.root, "lists/equipment.json", |v| v[0]["title"] = " ".into());
    assert!(grid(&s, 1).contains("\nfluid-machines    .  1  .  .  .\n"));
}

#[test]
fn coverage_needs_the_lists() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    assert_eq!(coverage(&s), (1, String::new(), "ea: this repository has no lists/, so there is nothing to sort by\n".to_string()));
}

#[test]
fn a_file_that_does_not_read_stops_it() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS_CASE}/case.json"), "{\"id\": ");
    let (code, out, err) = coverage(&s);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert!(out.contains(&format!("{PRESS_CASE}/case.json: file: not valid JSON")), "{out}");
    assert!(!out.contains("Methods by use"), "{out}");
}

/// Runs `ea coverage --json`, expects it to go well, and returns what it printed, read.
fn coverage_json(s: &Scratch) -> serde_json::Value {
    let (code, out, err) = ea(&s.root, &["coverage", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("not JSON ({e}): {out}"))
}

#[test]
fn the_four_grids_print_as_json() {
    let s = copy_of("books");
    let questions = |counts: [u64; 5]| json!({"1": counts[0], "2": counts[1], "3": counts[2], "4": counts[3], "5": counts[4]});
    let kind = |kind: &str, counts: [u64; 4]| json!({"kind": kind, "listed": true, "supported": counts[0], "rejected": counts[1], "cannot_tell": counts[2], "no_verdict": counts[3]});
    let tick = |id: &str, records: u64| json!({"id": id, "records": records});
    assert_eq!(
        coverage_json(&s),
        json!({
            "cases_by_group_and_question": [
                {"group": "fluid-machines", "title": "Fluid machines", "questions": questions([0, 1, 0, 0, 0])},
                {"group": "forming-machines", "title": "Forming machines", "questions": questions([0, 0, 1, 0, 1])},
            ],
            "methods_by_use": [
                {"id": "own-baseline", "listed": true, "cases": [{"id": "2026-01-05-pump-seal", "short": "Pump seal"}]},
                {"id": "change-points", "listed": true, "cases": [{"id": "2026-01-12-press-drift", "short": "Press drift"}]},
                {"id": "peer-compare", "listed": true, "cases": []},
            ],
            "hypotheses_by_kind_and_verdict": [kind("shows", [1, 1, 0, 0]), kind("beats", [0, 1, 1, 0]), kind("changed", [1, 0, 0, 0])],
            "ticks_by_record": {
                "read": 3,
                "ticked": 2,
                "questions": [
                    {"question": "units", "ticks": [tick("one-unit", 2), tick("several-units", 0)]},
                    {"question": "known-state", "ticks": [tick("normal-period", 1), tick("set-states", 0)]},
                    {"question": "pace", "ticks": [tick("slow", 1)]},
                ],
            },
            "untagged": [],
        })
    );
}

#[test]
fn what_is_on_no_list_is_null_or_not_listed_in_json() {
    // The rows that the text gives their own words: no group, a method or a kind on no list, no
    // kind, a tick on no list, and a closed case with no tags.
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |v| {
        v["machine"] = "lathe".into();
        v["methods"] = json!(["change-points", "by-eye"]);
        v["hypotheses"]["H3"] = "guess".into();
        v["hypotheses"].as_object_mut().unwrap().remove("H1");
    });
    edit(&s.root, "datasets/press-a.json", |v| v["shape"] = json!(["one-unit", "slow", "odd-tick"]));
    remove(&s.root, &format!("{PUMP_CASE}/tags.json"));
    let got = coverage_json(&s);
    assert_eq!(
        got["cases_by_group_and_question"][2],
        json!({"group": null, "title": null, "questions": {"1": 0, "2": 0, "3": 1, "4": 0, "5": 1}})
    );
    let by_eye = got["methods_by_use"].as_array().unwrap().iter().find(|method| method["id"] == "by-eye").cloned();
    assert_eq!(by_eye, Some(json!({"id": "by-eye", "listed": false, "cases": [{"id": "2026-01-12-press-drift", "short": "Press drift"}]})));
    let kinds = got["hypotheses_by_kind_and_verdict"].as_array().unwrap();
    assert_eq!(kinds[3], json!({"kind": "guess", "listed": false, "supported": 0, "rejected": 1, "cannot_tell": 0, "no_verdict": 0}));
    assert_eq!(kinds[4], json!({"kind": null, "listed": false, "supported": 1, "rejected": 0, "cannot_tell": 0, "no_verdict": 0}));
    assert_eq!(got["ticks_by_record"]["questions"][3], json!({"question": null, "ticks": [{"id": "odd-tick", "records": 1}]}));
    assert_eq!(got["untagged"], json!(["2026-01-05-pump-seal"]));
}

#[test]
fn coverage_as_json_needs_the_lists_too() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    assert_eq!(
        ea(&s.root, &["coverage", "--json"]),
        (1, String::new(), "ea: this repository has no lists/, so there is nothing to sort by\n".to_string())
    );
}
