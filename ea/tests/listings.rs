//! The listings: `ea cases`, `ea hypotheses` and `ea records`, with the filters they share, as
//! text, as JSON and as a Markdown table. A filter chooses rows; it never changes a row.

mod common;
use common::*;
use serde_json::{Value, json};

const PUMP_ID: &str = "2026-01-05-pump-seal";
const PRESS_ID: &str = "2026-01-12-press-drift";
const PUMP_CASE: &str = "cases/2026-01-05-pump-seal";
const PRESS_CASE: &str = "cases/2026-01-12-press-drift";
const LISTINGS: [&str; 3] = ["cases", "hypotheses", "records"];
const NO_LISTS: &str = "ea: this repository has no lists/, so there is nothing to sort by\n";

/// What a listing of records says of the fixture's two records that no closed case reads, when a
/// filter leaves them out: at the end of its last line, or on standard error beside JSON and
/// beside a table.
const LEFT_OUT: &str = " (the 2 that no closed case reads are left out)\n";
const LEFT_OUT_ERR: &str = "ea: the 2 records that no closed case reads are left out\n";

const CASES: &str = "\
2026-01-05-pump-seal    Pump seal
    question 2; pump; own-baseline; 2 hypotheses: 1 supported, 0 rejected, 1 cannot tell
2026-01-12-press-drift  Press drift
    questions 3, 5; press; change-points; 3 hypotheses: 1 supported, 2 rejected, 0 cannot tell

2 closed cases
";
const PUMP_ALONE: &str = "\
2026-01-05-pump-seal  Pump seal
    question 2; pump; own-baseline; 2 hypotheses: 1 supported, 0 rejected, 1 cannot tell

1 closed case
";
const PRESS_ALONE: &str = "\
2026-01-12-press-drift  Press drift
    questions 3, 5; press; change-points; 3 hypotheses: 1 supported, 2 rejected, 0 cannot tell

1 closed case
";
const HYPOTHESES: &str = "\
2026-01-05-pump-seal    H1  shows    supported
    The current rises before a seal change.
2026-01-05-pump-seal    H2  beats    cannot tell
    The rise gives more notice than the fixed alarm limit.
2026-01-12-press-drift  H1  changed  supported
    Stroke time drifted upward over the two years.
2026-01-12-press-drift  H2  shows    rejected
    The drift shows as more \"slow\" strokes.
2026-01-12-press-drift  H3  beats    rejected
    A change-point watch gives more notice than the fixed limit.

5 hypotheses: 2 supported, 2 rejected, 1 cannot tell
";
/// The two that speak of notice, which are also the two of the kind `beats`.
const BEATS: &str = "\
2026-01-05-pump-seal    H2  beats  cannot tell
    The rise gives more notice than the fixed alarm limit.
2026-01-12-press-drift  H3  beats  rejected
    A change-point watch gives more notice than the fixed limit.

2 hypotheses: 0 supported, 1 rejected, 1 cannot tell
";
const RECORDS: &str = "\
oven-a   not read by a closed case
press-a  1 case  by-hand  -          undecided
    one-unit, slow
press-b  1 case  -        -          -
    not ticked
pump-a   1 case  open     CC-BY-4.0  yes
    one-unit, normal-period
spare    not read by a closed case

5 records, 3 read by a closed case
";
const PRESS_A_ALONE: &str = "press-a  1 case  by-hand  -  undecided\n    one-unit, slow\n\n1 record\n";
const PRESS_RECORDS: &str = "\
press-a  1 case  by-hand  -  undecided
    one-unit, slow
press-b  1 case  -        -  -
    not ticked

2 records
";
const CASES_MD: &str = "\
| Case | Short name | Question | Machine | Methods | Hypotheses | Supported | Rejected | Cannot tell |
|---|---|---|---|---|---|---|---|---|
| 2026-01-05-pump-seal | Pump seal | 2 | pump | own-baseline | 2 | 1 | 0 | 1 |
| 2026-01-12-press-drift | Press drift | 3, 5 | press | change-points | 3 | 1 | 2 | 0 |
";
const HYPOTHESES_MD: &str = "\
| Case | Hypothesis | Kind | Verdict | Statement |
|---|---|---|---|---|
| 2026-01-05-pump-seal | H1 | shows | supported | The current rises before a seal change. |
| 2026-01-05-pump-seal | H2 | beats | cannot tell | The rise gives more notice than the fixed alarm limit. |
| 2026-01-12-press-drift | H1 | changed | supported | Stroke time drifted upward over the two years. |
| 2026-01-12-press-drift | H2 | shows | rejected | The drift shows as more \"slow\" strokes. |
| 2026-01-12-press-drift | H3 | beats | rejected | A change-point watch gives more notice than the fixed limit. |
";
const RECORDS_MD: &str = "\
| Record | Read by | Ticks | Access | Licence | Publish |
|---|---|---|---|---|---|
| oven-a | no closed case | - | - | - | - |
| press-a | 2026-01-12-press-drift | one-unit, slow | by-hand | - | undecided |
| press-b | 2026-01-12-press-drift | not ticked | - | - | - |
| pump-a | 2026-01-05-pump-seal | one-unit, normal-period | open | CC-BY-4.0 | yes |
| spare | no closed case | - | - | - | - |
";

fn list(s: &Scratch, what: &str, more: &[&str]) -> (i32, String, String) {
    let mut args = vec![what];
    args.extend_from_slice(more);
    ea(&s.root, &args)
}

/// What a listing gives when it goes well: exit code 0 and nothing on standard error.
fn well(out: &str) -> (i32, String, String) {
    (0, out.to_string(), String::new())
}

/// A pinned listing of records, with the words about the two records that are left out.
fn left(out: &str) -> String {
    format!("{}{LEFT_OUT}", out.trim_end_matches('\n'))
}

/// Runs `ea records` as JSON under a filter that leaves out the two records no closed case reads,
/// expects the line about them on standard error, and returns what it printed, read.
fn records_as_json(s: &Scratch, more: &[&str]) -> Value {
    let mut args = vec!["--json"];
    args.extend_from_slice(more);
    let (code, out, err) = list(s, "records", &args);
    assert_eq!((code, err.as_str()), (0, LEFT_OUT_ERR), "{out}");
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// Runs a listing as JSON, expects it to go well, and returns what it printed, read.
fn as_json(s: &Scratch, what: &str, more: &[&str]) -> Value {
    let mut args = vec!["--json"];
    args.extend_from_slice(more);
    let (code, out, err) = list(s, what, &args);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

fn keys(value: &Value) -> Vec<&str> {
    value.as_object().unwrap().keys().map(String::as_str).collect()
}

fn words(n: usize) -> String {
    "word ".repeat(n / 5).trim_end().to_string()
}

#[test]
fn the_three_listings_print() {
    let s = copy_of("books");
    assert_eq!(list(&s, "cases", &[]), well(CASES));
    assert_eq!(list(&s, "hypotheses", &[]), well(HYPOTHESES));
    assert_eq!(list(&s, "records", &[]), well(RECORDS));
}

#[test]
fn each_filter_narrows_the_cases() {
    let s = copy_of("books");
    let press = [
        ["--question", "3"],
        ["--group", "forming-machines"],
        ["--machine", "press"],
        ["--fails", "drift"],
        ["--method", "change-points"],
        ["--hold-back", "none"],
        ["--faults-from", "none"],
        ["--tick", "slow"],
    ];
    for filter in press {
        assert_eq!(list(&s, "cases", &filter), well(PRESS_ALONE), "{filter:?}");
    }
    let pump = [
        ["--question", "2"],
        ["--group", "fluid-machines"],
        ["--machine", "pump"],
        ["--fails", "leak"],
        ["--method", "own-baseline"],
        ["--hold-back", "by-time"],
        ["--faults-from", "in-service"],
        ["--tick", "normal-period"],
    ];
    for filter in pump {
        assert_eq!(list(&s, "cases", &filter), well(PUMP_ALONE), "{filter:?}");
    }
    // A tick that a record of each case has leaves both.
    assert_eq!(list(&s, "cases", &["--tick", "one-unit"]), well(CASES));
}

#[test]
fn a_case_counts_under_each_question_it_answers() {
    let s = copy_of("books");
    assert_eq!(list(&s, "cases", &["--question", "5"]), well(PRESS_ALONE));
    assert_eq!(list(&s, "cases", &["--question", "3"]), well(PRESS_ALONE));
}

#[test]
fn filters_narrow_together() {
    let s = copy_of("books");
    assert_eq!(list(&s, "cases", &["--machine", "press", "--fails", "leak"]), well("no closed case\n"));
    assert_eq!(list(&s, "cases", &["--machine", "press", "--fails", "drift", "--question", "5"]), well(PRESS_ALONE));
}

#[test]
fn a_limit_kind_is_looked_for_in_the_context() {
    let s = copy_of("books");
    // The press writes its limits as an object, whose text speaks of a spec limit: no trouble, and no kind.
    assert_eq!(list(&s, "cases", &["--limit-kind", "control"]), well(PUMP_ALONE));
    assert_eq!(list(&s, "cases", &["--limit-kind", "specification"]), well("no closed case\n"));
    edit(&s.root, &format!("{PRESS_CASE}/case.json"), |v| {
        v["context"]["limits"] = json!(["a line of text", {"kind": 3}, {"kind": "specification"}])
    });
    assert_eq!(list(&s, "cases", &["--limit-kind", "specification"]), well(PRESS_ALONE));
}

#[test]
fn a_limit_kind_is_one_of_the_four_that_a_case_file_may_have() {
    let s = copy_of("books");
    for kind in ["specification", "control", "baseline", "none"] {
        assert_eq!(list(&s, "cases", &["--limit-kind", kind]).0, 0, "{kind}");
    }
    // Any other word would find nothing, and "no closed case" would read as an answer.
    for kind in ["Control", "spec", "alarm", ""] {
        let (code, out, err) = list(&s, "cases", &["--limit-kind", kind]);
        assert_eq!((code, out.as_str()), (2, ""), "{kind:?}: {err}");
        assert!(err.contains("specification, control, baseline, none"), "{kind:?}: {err}");
    }
}

#[test]
fn words_in_a_title_narrow_the_cases() {
    let s = copy_of("books");
    assert_eq!(list(&s, "cases", &["--text", "seal leak"]), well(PUMP_ALONE));
    // The equipment text, the part and the short name are looked through too.
    assert_eq!(list(&s, "cases", &["--text", "HYDRAULIC"]), well(PRESS_ALONE));
    assert_eq!(list(&s, "cases", &["--text", "ram"]), well(PRESS_ALONE));
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["short"] = "Seal of the feed loop".into());
    let (code, out, _) = list(&s, "cases", &["--text", "feed loop"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("2026-01-05-pump-seal  Seal of the feed loop\n") && out.ends_with("\n1 closed case\n"), "{out}");
    assert_eq!(list(&s, "cases", &["--text", "turbine"]), well("no closed case\n"));
}

#[test]
fn hypotheses_by_kind_and_verdict() {
    let s = copy_of("books");
    assert_eq!(list(&s, "hypotheses", &["--kind", "beats"]), well(BEATS));
    let rejected = "\
2026-01-12-press-drift  H2  shows  rejected
    The drift shows as more \"slow\" strokes.
2026-01-12-press-drift  H3  beats  rejected
    A change-point watch gives more notice than the fixed limit.

2 hypotheses: 0 supported, 2 rejected, 0 cannot tell
";
    assert_eq!(list(&s, "hypotheses", &["--verdict", "rejected"]), well(rejected));
    let cannot_tell = "\
2026-01-05-pump-seal  H2  beats  cannot tell
    The rise gives more notice than the fixed alarm limit.

1 hypothesis: 0 supported, 0 rejected, 1 cannot tell
";
    assert_eq!(list(&s, "hypotheses", &["--verdict", "cannot-tell"]), well(cannot_tell));
    assert_eq!(list(&s, "hypotheses", &["--verdict", "cannot_tell"]), well(cannot_tell));
    assert_eq!(list(&s, "hypotheses", &["--kind", "beats", "--verdict", "cannot-tell"]), well(cannot_tell));
    let (code, out, err) = list(&s, "hypotheses", &["--verdict", "maybe"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("maybe") && err.contains("cannot-tell"), "{err}");
}

#[test]
fn words_in_a_statement_narrow_the_hypotheses() {
    let s = copy_of("books");
    assert_eq!(list(&s, "hypotheses", &["--text", "notice"]), well(BEATS));
    // The words are looked for in the statements, not in the cases: "pump" is in a title only.
    assert_eq!(list(&s, "hypotheses", &["--text", "pump"]), well("no hypothesis\n"));
}

#[test]
fn records_by_tick_and_by_the_cases_that_read_them() {
    let s = copy_of("books");
    // The press case reads two records, and one of them has the tick.
    // No closed case reads oven-a or spare. No case that passes a filter reads them, and their
    // ticks are in files that are not opened: the last line says that they are left out.
    assert_eq!(list(&s, "records", &["--tick", "slow"]), well(&left(PRESS_A_ALONE)));
    assert_eq!(list(&s, "records", &["--machine", "press"]), well(&left(PRESS_RECORDS)));
    let both = "\
press-a  1 case  by-hand  -          undecided
    one-unit, slow
pump-a   1 case  open     CC-BY-4.0  yes
    one-unit, normal-period

2 records
";
    assert_eq!(list(&s, "records", &["--tick", "one-unit"]), well(&left(both)));
    assert_eq!(
        list(&s, "records", &["--question", "2"]),
        well(&left("pump-a  1 case  open  CC-BY-4.0  yes\n    one-unit, normal-period\n\n1 record\n"))
    );
}

#[test]
fn words_narrow_the_records_by_name_and_title() {
    let s = copy_of("books");
    assert_eq!(list(&s, "records", &["--text", "press-"]), well(PRESS_RECORDS));
    edit(&s.root, "datasets/press-a.json", |v| v["title"] = "The first press, with an oil line".into());
    assert_eq!(list(&s, "records", &["--text", "OIL line"]), well(PRESS_A_ALONE));
    // Not in the cases: "drift" is in the title of the case that reads the press records.
    assert_eq!(list(&s, "records", &["--text", "drift"]), well("no record\n"));
}

#[test]
fn words_find_a_record_that_no_closed_case_reads_by_its_name() {
    let s = copy_of("books");
    // A look-up is run when a case begins, and then no closed case reads its record yet.
    assert_eq!(list(&s, "records", &["--text", "OVEN"]), well("oven-a  not read by a closed case\n\n1 record\n"));
    let with_an_a = "\
oven-a   not read by a closed case
press-a  1 case  by-hand  -          undecided
    one-unit, slow
pump-a   1 case  open     CC-BY-4.0  yes
    one-unit, normal-period

3 records
";
    assert_eq!(list(&s, "records", &["--text", "a"]), well(with_an_a));
    // Its file is not opened, so its title is not looked in: "made up" is in the title of oven-a.
    assert_eq!(list(&s, "records", &["--text", "made up"]), well("no record\n"));
    // As a table and as JSON, and nothing on standard error, since nothing was left out.
    assert_eq!(
        list(&s, "records", &["--md", "--text", "spare"]),
        well(
            "| Record | Read by | Ticks | Access | Licence | Publish |\n|---|---|---|---|---|---|\n| spare | no closed case | - | - | - | - |\n"
        )
    );
    assert_eq!(as_json(&s, "records", &["--text", "spare"]), json!([{"name": "spare", "read_by": []}]));
}

#[test]
fn words_find_a_case_by_its_folder_name() {
    let s = copy_of("books");
    // "05" is only in the folder name of the pump case: not in its title, short or part.
    assert_eq!(list(&s, "cases", &["--text", "05"]), well(PUMP_ALONE));
    assert_eq!(list(&s, "cases", &["--text", "12 drift"]), well(PRESS_ALONE));
}

#[test]
fn a_filter_says_how_many_records_it_left_out_unread() {
    let s = copy_of("books");
    // Words beside another filter: a name cannot say whether the record passes the other one.
    assert_eq!(list(&s, "records", &["--text", "oven", "--tick", "slow"]), well(&left("no record\n")));
    // Beside JSON and beside a table, the line goes to standard error.
    for form in ["--json", "--md"] {
        let (code, out, err) = list(&s, "records", &[form, "--tick", "slow"]);
        assert_eq!((code, err.as_str()), (0, LEFT_OUT_ERR), "{form}: {out}");
        assert!(out.contains("press-a") && !out.contains("oven-a"), "{form}: {out}");
    }
    // One such record is said in the singular.
    remove(&s.root, "datasets/spare.json");
    assert_eq!(
        list(&s, "records", &["--tick", "slow"]),
        well("press-a  1 case  by-hand  -  undecided\n    one-unit, slow\n\n1 record (the one that no closed case reads is left out)\n")
    );
    assert_eq!(list(&s, "records", &["--json", "--tick", "slow"]).2, "ea: the one record that no closed case reads is left out\n");
    // When a closed case reads every record, nothing is left out and nothing is said of it.
    remove(&s.root, "datasets/oven-a.json");
    assert_eq!(list(&s, "records", &["--tick", "slow"]), well(PRESS_A_ALONE));
    assert_eq!(list(&s, "records", &["--json", "--tick", "slow"]).2, "");
}

#[test]
fn a_record_counts_every_done_case_that_reads_it() {
    let s = copy_of("books");
    put(&s.root, &format!("{PUMP_CASE}/reads.json"), "{\"datasets\": [\"pump-a\", \"press-a\"]}");
    // A filter chooses the rows and leaves each as it is: the pump case is not a press case, and still reads press-a.
    let press = "\
press-a  2 cases  by-hand  -  undecided
    one-unit, slow
press-b  1 case   -        -  -
    not ticked

2 records
";
    assert_eq!(list(&s, "records", &["--machine", "press"]), well(&left(press)));
    assert_eq!(records_as_json(&s, &["--machine", "press"])[0]["read_by"], json!([PUMP_ID, PRESS_ID]));
}

#[test]
fn the_last_line_of_the_records_agrees_with_the_counts() {
    let s = copy_of("books");
    let (_, counts, _) = ea(&s.root, &["counts", "--json"]);
    let counts: Value = serde_json::from_str(&counts).unwrap();
    let (_, out, _) = list(&s, "records", &[]);
    assert_eq!(out.lines().last().unwrap(), format!("{} records, {} read by a closed case", counts["records"], counts["records_read"]));
}

#[test]
fn unfinished_cases_are_listed_by_status_alone() {
    let s = copy_of("books");
    assert_eq!(list(&s, "cases", &["--status", "context"]), well("2026-01-20-oven-ramp  context\n\n1 case in progress\n"));
    assert_eq!(list(&s, "cases", &["--status", "testing"]), well("no case in progress has the status testing\n"));
    put(&s.root, "cases/2026-01-27-kiln/case.json", "{\"status\": \"context\"}");
    put(&s.root, "cases/2026-01-28-a-longer-name/case.json", "{\"status\": \"checkpoint\"}");
    assert_eq!(
        list(&s, "cases", &["--status", "context"]),
        well("2026-01-20-oven-ramp  context\n2026-01-27-kiln       context\n\n2 cases in progress\n")
    );
    let alone = "ea: --status: a case that is not done is listed by its status alone, so no other filter may stand beside it\n";
    assert_eq!(list(&s, "cases", &["--status", "context", "--machine", "pump"]), (2, String::new(), alone.to_string()));
    assert_eq!(list(&s, "cases", &["--status", "context", "--text", "oven"]), (2, String::new(), alone.to_string()));
    let only_cases = "ea: --status: a case that is not done is read for its status alone, so only ea cases lists it\n";
    assert_eq!(list(&s, "hypotheses", &["--status", "context"]), (2, String::new(), only_cases.to_string()));
    assert_eq!(list(&s, "records", &["--status", "testing"]), (2, String::new(), only_cases.to_string()));
    let (code, out, err) = list(&s, "cases", &["--status", "closed"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
}

#[test]
fn the_status_done_is_what_is_listed_anyway() {
    let s = copy_of("books");
    assert_eq!(list(&s, "cases", &["--status", "done"]), well(CASES));
    assert_eq!(list(&s, "hypotheses", &["--status", "done"]), well(HYPOTHESES));
    // It asks for nothing, so every record file is still listed.
    assert_eq!(list(&s, "records", &["--status", "done"]), well(RECORDS));
}

#[test]
fn a_listing_of_unfinished_cases_says_nothing_of_tags() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP_CASE}/tags.json"));
    assert_eq!(list(&s, "cases", &["--status", "context"]), well("2026-01-20-oven-ramp  context\n\n1 case in progress\n"));
    assert_eq!(list(&s, "cases", &["--status", "context", "--json"]).2, "");
}

#[test]
fn every_filter_counts_as_asking() {
    let s = copy_of("books");
    let each = [
        ["--question", "2"],
        ["--group", "fluid-machines"],
        ["--machine", "pump"],
        ["--fails", "leak"],
        ["--method", "own-baseline"],
        ["--hold-back", "by-time"],
        ["--faults-from", "in-service"],
        ["--tick", "one-unit"],
        ["--limit-kind", "control"],
        ["--kind", "shows"],
        ["--verdict", "supported"],
        ["--text", "pump"],
    ];
    for filter in each {
        // Once anything is asked for, a record that no closed case reads is listed only for its name.
        let (code, out, err) = list(&s, "records", &filter);
        assert_eq!((code, err.as_str()), (0, ""), "{filter:?}");
        assert!(
            out.contains("pump-a  ") && !out.contains("not read by a closed case") && !out.contains("read by a closed case"),
            "{filter:?}: {out}"
        );
        // And nothing may stand beside a status that is not done.
        assert_eq!(list(&s, "cases", &["--status", "context", filter[0], filter[1]]).0, 2, "{filter:?}");
    }
}

#[test]
fn a_repository_without_records_says_so() {
    let s = copy_of("books");
    for name in ["oven-a", "press-a", "press-b", "pump-a", "spare"] {
        remove(&s.root, &format!("datasets/{name}.json"));
    }
    assert_eq!(list(&s, "records", &[]), well("no record\n"));
}

#[test]
fn a_machine_kind_goes_by_its_title() {
    let s = copy_of("books");
    edit(&s.root, "lists/equipment.json", |v| v[0]["machines"][0]["title"] = "centrifugal pump".into());
    let (_, out, _) = list(&s, "cases", &["--machine", "pump"]);
    assert!(out.contains("\n    question 2; centrifugal pump; own-baseline; "), "{out}");
    let (_, out, _) = list(&s, "cases", &["--md", "--machine", "pump"]);
    assert!(out.contains("| Pump seal | 2 | centrifugal pump | own-baseline |"), "{out}");
    // As JSON a case keeps the ids of its tags.
    assert_eq!(as_json(&s, "cases", &["--machine", "pump"])[0]["machine"], json!("pump"));
}

#[test]
fn unfinished_cases_as_json_and_as_markdown() {
    let s = copy_of("books");
    assert_eq!(as_json(&s, "cases", &["--status", "context"]), json!([{"id": "2026-01-20-oven-ramp", "status": "context"}]));
    assert_eq!(
        list(&s, "cases", &["--status", "context", "--md"]),
        well("| Case | Status |\n|---|---|\n| 2026-01-20-oven-ramp | context |\n")
    );
    assert_eq!(as_json(&s, "cases", &["--status", "testing"]), json!([]));
}

#[test]
fn a_value_on_no_list_is_a_wrong_command_line() {
    let s = copy_of("books");
    const NONE: &str = ", and no id or title there has these words";
    let wrong = [
        ("--machine", "pmup", "equipment", NONE),
        ("--machine", "pum", "equipment", "; it may be one of: pump (pump)"),
        ("--group", "x", "equipment", NONE),
        ("--fails", "laek", "goes-wrong", NONE),
        ("--method", "x", "methods", NONE),
        ("--method", "peer", "methods", "; it may be one of: peer-compare (the machine against its peers)"),
        ("--hold-back", "x", "hold-back", NONE),
        ("--faults-from", "x", "faults-from", NONE),
        ("--tick", "x", "data-shape", NONE),
        ("--kind", "x", "hypothesis-kinds", NONE),
    ];
    for what in LISTINGS {
        for (option, value, on, suffix) in wrong {
            let said = format!("ea: {option}: {value:?} is not on lists/{on}.json{suffix}\n");
            assert_eq!(list(&s, what, &[option, value]), (2, String::new(), said), "{what} {option} {value}");
        }
        for number in ["0", "6", "two"] {
            let (code, out, err) = list(&s, what, &["--question", number]);
            assert_eq!((code, out.as_str()), (2, ""), "{what} --question {number}: {err}");
        }
    }
    // A group is not a machine kind, and a machine kind is not a group.
    assert_eq!(list(&s, "cases", &["--machine", "fluid-machines"]).0, 2);
    assert_eq!(list(&s, "cases", &["--group", "pump"]).0, 2);
}

#[test]
fn no_words_are_a_wrong_command_line() {
    let s = copy_of("books");
    for what in LISTINGS {
        assert_eq!(list(&s, what, &["--text", "  "]), (2, String::new(), "ea: --text: no words given\n".to_string()), "{what}");
    }
}

#[test]
fn nothing_listed_is_said_in_a_line() {
    let s = copy_of("books");
    let none = ["--machine", "compressor"];
    assert_eq!(list(&s, "cases", &none), well("no closed case\n"));
    assert_eq!(list(&s, "hypotheses", &none), well("no hypothesis\n"));
    assert_eq!(list(&s, "records", &none), well(&left("no record\n")));
    for what in LISTINGS {
        // Beside JSON and beside a table, the line about the records left out goes to standard error.
        let noted = if what == "records" { LEFT_OUT_ERR } else { "" };
        let (code, out, err) = list(&s, what, &["--json", "--machine", "compressor"]);
        assert_eq!((code, err.as_str(), out.as_str()), (0, noted, "[]\n"), "{what}");
        let (code, out, err) = list(&s, what, &["--md", "--machine", "compressor"]);
        assert_eq!((code, err.as_str(), out.lines().count()), (0, noted, 2), "{what}: {out}");
    }
}

#[test]
fn a_kind_or_a_verdict_narrows_the_cases_and_the_records_too() {
    let s = copy_of("books");
    // A case passes when one of its hypotheses is of the kind and ended in the verdict.
    assert_eq!(list(&s, "cases", &["--kind", "changed"]), well(PRESS_ALONE));
    assert_eq!(list(&s, "cases", &["--verdict", "cannot-tell"]), well(PUMP_ALONE));
    assert_eq!(list(&s, "cases", &["--verdict", "supported"]), well(CASES));
    assert_eq!(list(&s, "cases", &["--kind", "beats", "--verdict", "rejected"]), well(PRESS_ALONE));
    // The press has a hypothesis of the kind and a rejected one, and they are not the same one.
    assert_eq!(list(&s, "cases", &["--kind", "changed", "--verdict", "rejected"]), well("no closed case\n"));
    assert_eq!(list(&s, "records", &["--kind", "changed"]), well(&left(PRESS_RECORDS)));
}

#[test]
fn a_hypothesis_without_a_verdict_is_counted_apart() {
    // The check says that a verdict is missing; a listing goes on, and says what it has.
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v["verdicts"].as_array_mut().unwrap().pop();
    });
    let (code, out, err) = list(&s, "hypotheses", &[]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("2026-01-05-pump-seal    H2  beats    no verdict\n    The rise gives more notice"), "{out}");
    assert!(out.ends_with("\n5 hypotheses: 2 supported, 2 rejected, 0 cannot tell, 1 without a verdict\n"), "{out}");
    // Under its case the same is said; there it passes the width and goes on to a second line.
    let (_, out, _) = list(&s, "cases", &["--machine", "pump"]);
    let on_one_line = out.split_whitespace().collect::<Vec<&str>>().join(" ");
    assert!(on_one_line.contains("; 2 hypotheses: 1 supported, 0 rejected, 0 cannot tell, 1 without a verdict 1 closed case"), "{out}");
    assert_eq!(list(&s, "hypotheses", &["--verdict", "cannot-tell"]), well("no hypothesis\n"));
    let listed = as_json(&s, "hypotheses", &["--kind", "beats"]);
    assert_eq!(keys(&listed[0]), ["case", "id", "kind", "statement"]);
    let (_, out, _) = list(&s, "hypotheses", &["--md", "--kind", "beats"]);
    assert!(out.contains("| 2026-01-05-pump-seal | H2 | beats | no verdict | The rise gives"), "{out}");
}

#[test]
fn a_count_stays_with_its_word_when_a_line_breaks() {
    let s = copy_of("books");
    // The line under the pump's case grows a character at a time, so that its end falls at every
    // place in the counts in turn. Each count is whole on a line every time.
    for more in 0..60 {
        edit(&s.root, "lists/equipment.json", |v| v[0]["machines"][0]["title"] = format!("pump{}", "x".repeat(more)).into());
        let (code, out, err) = list(&s, "cases", &["--machine", "pump"]);
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        for count in ["2 hypotheses:", "1 supported,", "0 rejected,", "1 cannot tell"] {
            assert!(out.lines().any(|line| line.contains(count)), "{count:?} is broken with {more} more:\n{out}");
        }
        assert!(out.lines().all(|line| line.chars().count() <= 100 && !line.ends_with(' ') && !line.contains('\u{a0}')), "{out}");
    }
}

#[test]
fn cases_as_json_and_as_markdown() {
    let s = copy_of("books");
    let listed = as_json(&s, "cases", &[]);
    assert_eq!(listed.as_array().unwrap().len(), 2);
    let pump = json!({
        "id": "2026-01-05-pump-seal", "short": "Pump seal", "title": "Pump 7: does a seal leak show in the motor current?",
        "status": "done", "questions": [2], "machine": "pump", "group": "fluid-machines", "part": "shaft seal", "parts": [],
        "goes_wrong": ["leak"], "faults_from": ["in-service"], "hold_back": ["by-time"], "methods": ["own-baseline"],
        "records": ["pump-a"], "hypotheses": 2, "supported": 1, "rejected": 0, "cannot_tell": 1
    });
    assert_eq!(listed[0], pump);
    assert_eq!(keys(&listed[0]), keys(&pump));
    assert_eq!(listed[1]["questions"], json!([3, 5]));
    assert_eq!(listed[1]["records"], json!(["press-a", "press-b"]));
    assert_eq!(listed[1]["title"], json!("Press 3: drift at 40 °C – \"slow\" strokes"));
    let (_, out, _) = list(&s, "cases", &["--json", "--machine", "press"]);
    assert!(
        out.starts_with("[\n  {\n    \"id\": \"2026-01-12-press-drift\",\n    \"short\": \"Press drift\",\n")
            && out.ends_with("\n  }\n]\n"),
        "{out}"
    );

    assert_eq!(list(&s, "cases", &["--md"]), well(CASES_MD));
    // A cell is one line, and a `|` in it is escaped.
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |v| v["short"] = "Press | drift\nover two years".into());
    let (_, out, _) = list(&s, "cases", &["--md", "--machine", "press"]);
    assert!(
        out.ends_with("| 2026-01-12-press-drift | Press \\| drift over two years | 3, 5 | press | change-points | 3 | 1 | 2 | 0 |\n"),
        "{out}"
    );
    // As text a cell is one line too.
    let (_, out, _) = list(&s, "cases", &["--machine", "press"]);
    assert!(out.starts_with("2026-01-12-press-drift  Press | drift over two years\n    questions 3, 5; press; "), "{out}");
}

#[test]
fn hypotheses_as_json_and_as_markdown() {
    let s = copy_of("books");
    let listed = as_json(&s, "hypotheses", &[]);
    assert_eq!(listed.as_array().unwrap().len(), 5);
    let first = json!({
        "case": "2026-01-05-pump-seal", "id": "H1", "kind": "shows", "verdict": "supported",
        "statement": "The current rises before a seal change.", "deciding_text": "a rise of 0.9 A"
    });
    assert_eq!(listed[0], first);
    assert_eq!(keys(&listed[0]), keys(&first));
    // A verdict is written as the case files write it.
    assert_eq!(listed[1]["verdict"], json!("cannot_tell"));

    assert_eq!(list(&s, "hypotheses", &["--md"]), well(HYPOTHESES_MD));
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| v["hypotheses"][0]["statement"] = "The current | rises\nbefore a change.".into());
    let (_, out, _) = list(&s, "hypotheses", &["--md", "--kind", "shows", "--machine", "pump"]);
    assert!(out.ends_with("| 2026-01-05-pump-seal | H1 | shows | supported | The current \\| rises before a change. |\n"), "{out}");
}

#[test]
fn records_as_json_and_as_markdown() {
    let s = copy_of("books");
    let listed = as_json(&s, "records", &[]);
    assert_eq!(listed.as_array().unwrap().len(), 5);
    let pump_a = json!({
        "name": "pump-a", "read_by": ["2026-01-05-pump-seal"], "shape": ["one-unit", "normal-period"],
        "access": "open", "licence": "CC-BY-4.0", "publish": "yes"
    });
    assert_eq!(listed[3], pump_a);
    assert_eq!(keys(&listed[3]), keys(&pump_a));
    assert_eq!(listed[0], json!({"name": "oven-a", "read_by": []}));
    assert_eq!(
        listed[1],
        json!({"name": "press-a", "read_by": [PRESS_ID], "shape": ["one-unit", "slow"], "access": "by-hand", "publish": "undecided"})
    );
    assert_eq!(listed[2], json!({"name": "press-b", "read_by": [PRESS_ID]}));
    assert_eq!(listed[4], json!({"name": "spare", "read_by": []}));
    // A title stands after the name, when the record has one.
    edit(&s.root, "datasets/press-a.json", |v| v["title"] = "The first press".into());
    let listed = records_as_json(&s, &["--tick", "slow"]);
    assert_eq!(keys(&listed[0]), ["name", "title", "read_by", "shape", "access", "publish"]);
    assert_eq!(listed[0]["title"], json!("The first press"));

    assert_eq!(list(&s, "records", &["--md"]), well(RECORDS_MD));
}

#[test]
fn a_long_statement_wraps_under_its_row() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| v["hypotheses"][0]["statement"] = words(300).into());
    let (code, out, _) = list(&s, "hypotheses", &["--machine", "pump"]);
    assert_eq!(code, 0);
    let under: Vec<&str> = out.lines().skip(1).take_while(|line| line.starts_with("    word")).collect();
    assert!(under.len() >= 3, "{out}");
    assert!(out.lines().all(|line| line.chars().count() <= 100 && !line.ends_with(' ')), "{out}");
    // What stands under a case is wrapped the same way.
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| {
        v["methods"] =
            json!(["own-baseline", "change-points", "peer-compare", "own-baseline", "change-points", "peer-compare", "own-baseline"]);
    });
    let (_, out, _) = list(&s, "cases", &["--question", "2"]);
    assert!(out.lines().all(|line| line.chars().count() <= 100 && !line.ends_with(' ')), "{out}");
    assert!(out.lines().nth(2).is_some_and(|line| line.starts_with("    ") && !line.starts_with("     ")), "{out}");
}

#[test]
fn a_done_case_without_tags_is_named() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP_CASE}/tags.json"));
    let named = "1 closed case has no tags: 2026-01-05-pump-seal\n";
    let (code, out, err) = list(&s, "cases", &[]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.starts_with("2026-01-05-pump-seal    -\n    question 2; no tags; 2 hypotheses: 1 supported, 0 rejected, 1 cannot tell\n"),
        "{out}"
    );
    assert!(out.ends_with(&format!("2 closed cases\n\n{named}")), "{out}");
    // It passes what reads no tags, and nothing that does.
    for filter in [["--question", "2"], ["--tick", "normal-period"], ["--limit-kind", "control"], ["--text", "motor current"]] {
        let (_, out, _) = list(&s, "cases", &filter);
        assert!(out.starts_with("2026-01-05-pump-seal  -\n") && out.ends_with(&format!("1 closed case\n\n{named}")), "{filter:?}: {out}");
    }
    assert_eq!(list(&s, "cases", &["--machine", "pump"]), well(&format!("no closed case\n\n{named}")));
    // Its hypotheses have no kind.
    let (_, out, _) = list(&s, "hypotheses", &[]);
    assert!(out.starts_with("2026-01-05-pump-seal    H1  -        supported\n"), "{out}");
    assert!(out.ends_with(&format!("5 hypotheses: 2 supported, 2 rejected, 1 cannot tell\n\n{named}")), "{out}");
    assert_eq!(list(&s, "hypotheses", &["--kind", "beats", "--question", "2"]), well(&format!("no hypothesis\n\n{named}")));
    // As JSON and as a table it has no tags to give, and the line goes to standard error.
    let (code, out, err) = list(&s, "cases", &["--json"]);
    assert_eq!((code, err.as_str()), (0, format!("ea: {named}").as_str()), "{out}");
    let listed: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(keys(&listed[0]), ["id", "title", "status", "questions", "records", "hypotheses", "supported", "rejected", "cannot_tell"]);
    let (code, out, err) = list(&s, "cases", &["--md", "--question", "2"]);
    assert_eq!((code, err.as_str()), (0, format!("ea: {named}").as_str()), "{out}");
    assert!(out.ends_with("| 2026-01-05-pump-seal | - | 2 | no tags | - | 2 | 1 | 0 | 1 |\n"), "{out}");
    let (_, out, _) = list(&s, "hypotheses", &["--md", "--question", "2"]);
    assert!(out.contains("| 2026-01-05-pump-seal | H1 | - | supported | The current rises"), "{out}");
}

#[test]
fn tags_that_are_not_filled_are_left_out_of_a_row() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| {
        v["short"] = " ".into();
        v["methods"] = json!([]);
    });
    let (code, out, _) = list(&s, "cases", &["--machine", "pump"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "2026-01-05-pump-seal  -\n    question 2; pump; 2 hypotheses: 1 supported, 0 rejected, 1 cannot tell\n\n1 closed case\n"
    );
}

#[test]
fn the_listings_run_without_lists() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    // With tags and without lists, an id stands as written, and no group is known.
    let (code, out, err) = list(&s, "cases", &[]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.starts_with("2026-01-05-pump-seal    Pump seal\n    question 2; pump; own-baseline; 2 hypotheses"), "{out}");
    assert!(!keys(&as_json(&s, "cases", &[])[0]).contains(&"group"));
    assert_eq!(list(&s, "hypotheses", &["--verdict", "rejected", "--question", "5", "--text", "notice"]).0, 0);
    assert_eq!(list(&s, "records", &[]), well(RECORDS));
    for (what, option, value) in [
        ("cases", "--machine", "pump"),
        ("cases", "--group", "fluid-machines"),
        ("cases", "--fails", "leak"),
        ("cases", "--method", "own-baseline"),
        ("cases", "--hold-back", "none"),
        ("cases", "--faults-from", "none"),
        ("hypotheses", "--kind", "beats"),
        ("records", "--tick", "slow"),
    ] {
        assert_eq!(list(&s, what, &[option, value]), (1, String::new(), NO_LISTS.to_string()), "{what} {option}");
    }

    remove(&s.root, &format!("{PUMP_CASE}/tags.json"));
    remove(&s.root, &format!("{PRESS_CASE}/tags.json"));
    let bare = "\
2026-01-05-pump-seal    -
    question 2; no tags; 2 hypotheses: 1 supported, 0 rejected, 1 cannot tell
2026-01-12-press-drift  -
    question 5; no tags; 3 hypotheses: 1 supported, 2 rejected, 0 cannot tell

2 closed cases

2 closed cases have no tags: 2026-01-05-pump-seal, 2026-01-12-press-drift
";
    assert_eq!(list(&s, "cases", &[]), well(bare));
    assert_eq!(list(&s, "cases", &["--machine", "pump"]), (1, String::new(), NO_LISTS.to_string()));
}

#[test]
fn json_and_md_together_are_refused() {
    let s = copy_of("books");
    for what in LISTINGS {
        let (code, out, err) = list(&s, what, &["--json", "--md"]);
        assert_eq!((code, out.as_str()), (2, ""), "{what}: {err}");
        // The refusal is about the two forms, not about the command.
        assert!(err.contains("--json") && err.contains("--md") && err.contains("cannot be used with"), "{what}: {err}");
    }
}

#[test]
fn a_filter_given_twice_is_refused() {
    let s = copy_of("books");
    let (code, out, err) = list(&s, "cases", &["--machine", "pump", "--machine", "press"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("--machine") && err.contains("cannot be used multiple times"), "{err}");
}

#[test]
fn a_file_that_does_not_read_stops_a_listing() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS_CASE}/case.json"), "{\"id\": ");
    for what in LISTINGS {
        let (code, out, err) = list(&s, what, &[]);
        assert_eq!((code, err.as_str()), (1, ""), "{what}: {out}");
        assert!(out.contains(&format!("{PRESS_CASE}/case.json: file: not valid JSON")), "{what}: {out}");
        assert!(!out.contains("pump"), "{what}: {out}");
    }
}

#[test]
fn a_title_is_taken_by_every_listing() {
    let s = copy_of("books");
    for what in LISTINGS {
        let by_id = list(&s, what, &["--method", "own-baseline"]);
        assert_eq!(by_id.0, 0, "{what}");
        let (code, out, err) = list(&s, what, &["--method", " The Machine  against its OWN baseline"]);
        assert_eq!((code, out), (0, by_id.1), "{what}");
        assert_eq!(err, "ea: --method: \" The Machine  against its OWN baseline\" taken as own-baseline\n", "{what}");
    }
}

// Two faults on one command line are refused as the base of the signal-dictionary work refused
// them: the listing's own rule first, then the lists.
#[test]
fn a_listings_own_rule_is_refused_before_a_value_off_a_list() {
    let s = copy_of("books");
    let status = "ea: --status: a case that is not done is listed by its status alone, so no other filter may stand beside it\n";
    assert_eq!(ea(&s.root, &["cases", "--text", "", "--machine", "pmup"]), (2, String::new(), "ea: --text: no words given\n".to_string()));
    assert_eq!(ea(&s.root, &["cases", "--status", "context", "--machine", "pmup"]), (2, String::new(), status.to_string()));
    assert_eq!(ea(&s.root, &["cases", "--status", "context", "--machine", "Pump"]), (2, String::new(), status.to_string()));
    remove(&s.root, "lists");
    remove(&s.root, "ontology.json");
    assert_eq!(ea(&s.root, &["cases", "--status", "context", "--machine", "pump"]), (2, String::new(), status.to_string()));
}

/// A parts list for the fixture's two machine kinds: one part of each, and one they share.
const PARTS: &str = r#"[
  {"id": "shaft-seal", "title": "shaft seal", "machines": ["pump"]},
  {"id": "ram", "title": "ram", "machines": ["press"]},
  {"id": "main-bearing", "title": "main bearing", "machines": ["pump", "press"]}
]"#;

#[test]
fn the_part_filter_narrows_the_listings_by_the_parts_a_case_names() {
    let s = copy_of("books");
    put(&s.root, "lists/parts.json", PARTS);
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["parts"] = json!(["shaft-seal", "main-bearing"]));
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |v| v["parts"] = json!(["main-bearing"]));
    assert_eq!(list(&s, "cases", &["--part", "shaft-seal"]), well(PUMP_ALONE));
    assert_eq!(list(&s, "cases", &["--part", "main-bearing"]), well(CASES));
    // A title is taken for its id, as the other filters take it.
    assert_eq!(
        list(&s, "cases", &["--part", "shaft seal"]),
        (0, PUMP_ALONE.to_string(), "ea: --part: \"shaft seal\" taken as shaft-seal\n".to_string())
    );
    let (code, out, _) = list(&s, "lessons", &["--part", "shaft-seal"]);
    assert!(code == 0 && out.starts_with("2026-01-05-pump-seal  Pump seal\n"), "{out}");
    let (code, out, _) = list(&s, "cases", &["--part", "ram"]);
    assert_eq!((code, out.as_str()), (0, "no closed case\n"));
}

#[test]
fn a_part_on_no_list_is_refused() {
    let s = copy_of("books");
    put(&s.root, "lists/parts.json", PARTS);
    let (code, out, err) = list(&s, "cases", &["--part", "gearbox"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert_eq!(err, "ea: --part: \"gearbox\" is not on lists/parts.json, and no id or title there has these words\n");
    // Without a parts list, no part can be asked for.
    remove(&s.root, "lists/parts.json");
    let (code, _, err) = list(&s, "cases", &["--part", "ram"]);
    assert_eq!((code, err.as_str()), (2, "ea: --part: \"ram\" is not on lists/parts.json, and no id or title there has these words\n"));
}

#[test]
fn cases_as_json_give_their_parts() {
    let s = copy_of("books");
    put(&s.root, "lists/parts.json", PARTS);
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["parts"] = json!(["shaft-seal", "main-bearing"]));
    let listed = as_json(&s, "cases", &[]);
    assert_eq!(listed[0]["parts"], json!(["shaft-seal", "main-bearing"]));
    assert_eq!(listed[1]["parts"], json!([]));
}
