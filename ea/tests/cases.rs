//! Case files and verdict files: what `ea check` reads strictly, what it leaves free,
//! and how a verdict file must agree with its case file.

mod common;
use common::*;

const PUMP: &str = "cases/2026-01-05-pump-seal";
const PRESS: &str = "cases/2026-01-12-press-drift";
const OVEN: &str = "cases/2026-01-20-oven-ramp";
const HEADER: &str = "hypothesis,verdict,deciding_number,deciding_text\n";

/// The lines `ea check` prints about the books; those about generated text are left out.
fn problems(s: &Scratch) -> Vec<String> {
    problems_of_the_books(&s.root)
}

fn ok(s: &Scratch) {
    assert_eq!(ea(&s.root, &["check"]), (0, "books ok (2 done, 1 in progress)\n".to_string(), String::new()));
}

/// Writes one verdict file of a case with the usual header and the rows given.
fn verdict_file(s: &Scratch, case: &str, hypothesis: &str, rows: &str) {
    put(&s.root, &format!("{case}/out/verdict-{hypothesis}.csv"), &format!("{HEADER}{rows}"));
}

#[test]
fn a_clean_repo_is_ok() {
    ok(&copy_of("books"));
}

#[test]
fn id_must_equal_the_folder() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["id"] = "pump".into());
    assert_eq!(problems(&s), [format!("{PUMP}/case.json: id: is \"pump\", the folder is \"2026-01-05-pump-seal\"")]);
}

#[test]
fn question_must_be_1_to_5() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["question"] = 7.into());
    assert_eq!(problems(&s), [format!("{PUMP}/case.json: question: must be a whole number from 1 to 5, found 7")]);
}

#[test]
fn question_must_be_a_number() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["question"] = "2".into());
    assert_eq!(problems(&s), [format!("{PUMP}/case.json: question: must be a whole number from 1 to 5, found \"2\"")]);
}

#[test]
fn status_must_be_known() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["status"] = "finished".into());
    assert_eq!(problems(&s), [format!("{PUMP}/case.json: status: must be one of context, checkpoint, testing, done; found \"finished\"")]);
}

#[test]
fn title_must_not_be_blank() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["title"] = "  ".into());
    assert_eq!(problems(&s), [format!("{PUMP}/case.json: title: is blank")]);
}

#[test]
fn a_finding_needs_an_id() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| {
        v["findings"][1].as_object_mut().unwrap().remove("id");
    });
    assert_eq!(problems(&s), [format!("{PUMP}/case.json: findings[1].id: missing")]);
}

#[test]
fn finding_ids_are_unique() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["findings"][1]["id"] = "F1".into());
    assert_eq!(problems(&s), [format!("{PUMP}/case.json: findings[1].id: \"F1\" is already used")]);
}

#[test]
fn test_ids_are_unique() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["tests"][1]["id"] = "T1".into());
    assert_eq!(problems(&s), [format!("{PUMP}/case.json: tests[1].id: \"T1\" is already used")]);
}

#[test]
fn hypothesis_ids_are_unique() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["hypotheses"][1]["id"] = "H1".into());
    assert_eq!(
        problems(&s),
        [
            format!("{PUMP}/case.json: hypotheses[1].id: \"H1\" is already used"),
            format!("{PUMP}/out/verdict-H2.csv: hypothesis: the case has no hypothesis H2"),
            format!("{PUMP}/tags.json: hypotheses: H2 is not a hypothesis of this case"),
        ]
    );
}

#[test]
fn a_verdict_word_must_be_known() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["verdicts"][0]["verdict"] = "likely".into());
    assert_eq!(
        problems(&s),
        [format!("{PUMP}/case.json: verdicts[0].verdict: must be one of supported, rejected, cannot_tell; found \"likely\"")]
    );
}

#[test]
fn every_problem_of_a_case_file_is_named_at_once() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| {
        v["question"] = 0.into();
        v["dataset"] = "".into();
        v["hypotheses"][0]["status"] = "done".into();
        v["verdicts"][1]["deciding_number"] = "three".into();
        v["findings"] = "none".into();
    });
    assert_eq!(
        problems(&s),
        [
            format!("{PUMP}/case.json: dataset: is blank"),
            format!("{PUMP}/case.json: findings: must be a list, found \"none\""),
            format!("{PUMP}/case.json: hypotheses[0].status: must be one of proposed, agreed, tested; found \"done\""),
            format!("{PUMP}/case.json: question: must be a whole number from 1 to 5, found 0"),
            format!("{PUMP}/case.json: verdicts[1].deciding_number: must be a number or null, found \"three\""),
        ]
    );
}

#[test]
fn a_done_case_needs_one_verdict_per_hypothesis() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| {
        v["verdicts"].as_array_mut().unwrap().retain(|e| e["hypothesis"] != "H2");
    });
    assert_eq!(
        problems(&s),
        [
            format!("{PUMP}/case.json: verdicts: hypothesis H2 has 0 verdicts, a done case needs exactly one"),
            format!("{PUMP}/out/verdict-H2.csv: verdict: case.json has no verdict for H2"),
        ]
    );
}

#[test]
fn a_verdict_file_must_agree_in_the_word() {
    let s = copy_of("books");
    verdict_file(&s, PUMP, "H1", "H1,rejected,0.9,a rise of 0.9 A\n");
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H1.csv: verdict: is rejected, case.json says supported")]);
}

#[test]
fn a_verdict_file_must_agree_in_the_number() {
    let s = copy_of("books");
    verdict_file(&s, PUMP, "H1", "H1,supported,0.8,a rise of 0.8 A\n");
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H1.csv: deciding_number: is 0.8, case.json says 0.9")]);
}

#[test]
fn numbers_agree_by_value() {
    let s = copy_of("books");
    verdict_file(&s, PRESS, "H1", "H1,supported,12.0,12 ms later per stroke\n");
    ok(&s);
}

#[test]
fn an_empty_number_agrees_with_null() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["verdicts"][1]["deciding_number"] = serde_json::Value::Null);
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H2.csv: deciding_number: is 3, case.json says null")]);
    verdict_file(&s, PUMP, "H2", "H2,cannot_tell,,\"3 seal changes, too few to compare\"\n");
    ok(&s);
}

#[test]
fn a_number_cell_must_hold_a_number() {
    let s = copy_of("books");
    verdict_file(&s, PUMP, "H1", "H1,supported,about one,a rise of 0.9 A\n");
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H1.csv: deciding_number: is not a number: \"about one\"")]);
}

#[test]
fn a_verdict_file_is_named_for_its_hypothesis() {
    let s = copy_of("books");
    verdict_file(&s, PUMP, "H1", "H2,supported,0.9,a rise of 0.9 A\n");
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H1.csv: hypothesis: is H2, the file is named for H1")]);
}

#[test]
fn a_verdict_file_needs_a_hypothesis() {
    let s = copy_of("books");
    verdict_file(&s, PUMP, "H9", "H9,supported,1,made up\n");
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H9.csv: hypothesis: the case has no hypothesis H9")]);
}

#[test]
fn a_missing_verdict_file_is_a_problem() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP}/out/verdict-H2.csv"));
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H2.csv: file: missing, case.json has a verdict for H2")]);
}

#[test]
fn a_verdict_file_has_the_known_header() {
    let s = copy_of("books");
    put(&s.root, &format!("{PUMP}/out/verdict-H1.csv"), "hypothesis,verdict,number,text\nH1,supported,0.9,a rise of 0.9 A\n");
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H1.csv: header: must be hypothesis,verdict,deciding_number,deciding_text")]);
}

#[test]
fn a_verdict_file_has_one_row() {
    let s = copy_of("books");
    verdict_file(&s, PUMP, "H1", "H1,supported,0.9,a rise of 0.9 A\nH1,supported,0.9,once more\n");
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H1.csv: rows: has 2 rows, a verdict file has exactly one")]);
    verdict_file(&s, PUMP, "H1", "");
    assert_eq!(problems(&s), [format!("{PUMP}/out/verdict-H1.csv: rows: has 0 rows, a verdict file has exactly one")]);
}

#[test]
fn broken_json_is_named_and_the_rest_still_read() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS}/case.json"), "{ \"id\":");
    let lines = problems(&s);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with(&format!("{PRESS}/case.json: file: not valid JSON")), "{lines:?}");
}

#[test]
fn broken_json_fails_whoever_owns_it() {
    let s = copy_of("books");
    put(&s.root, &format!("{OVEN}/case.json"), "{ \"id\":");
    let lines = problems(&s);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with(&format!("{OVEN}/case.json: file: not valid JSON")), "{lines:?}");
}

#[test]
fn an_unfinished_case_needs_a_known_status() {
    let s = copy_of("books");
    edit(&s.root, &format!("{OVEN}/case.json"), |v| v["status"] = "started".into());
    assert_eq!(problems(&s), [format!("{OVEN}/case.json: status: must be one of context, checkpoint, testing, done; found \"started\"")]);
}

#[test]
fn an_unfinished_case_is_read_for_its_status_only() {
    let s = copy_of("books");
    edit(&s.root, &format!("{OVEN}/case.json"), |v| {
        v["status"] = "testing".into();
        v["title"] = "".into();
        v["question"] = 9.into();
        v.as_object_mut().unwrap().remove("hypotheses");
        v["verdicts"] = "x".into();
    });
    put(&s.root, &format!("{OVEN}/tags.json"), "{\"oops\": 1}\n");
    put(&s.root, &format!("{OVEN}/reads.json"), "not json\n");
    put(&s.root, &format!("{OVEN}/out/verdict-H1.csv"), "junk\n");
    ok(&s);
}

#[test]
fn a_folder_without_a_case_file_is_not_a_case() {
    let s = copy_of("books");
    put(&s.root, "cases/notes/readme.md", "notes, not a case\n");
    ok(&s);
}

#[test]
fn the_free_parts_are_not_judged() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| {
        v["context"] = "anything".into();
        v["actions"] = 7.into();
        v["inferred"] = serde_json::Value::Null;
        v.as_object_mut().unwrap().remove("open_items");
    });
    ok(&s);
}

#[test]
fn quoted_text_and_other_alphabets_read_cleanly() {
    let s = copy_of("books");
    verdict_file(&s, PRESS, "H2", "H2,rejected,0.25,\"a \"\"late\"\" stroke, 40 °C – twice\"\n");
    ok(&s);
}

#[test]
fn a_reader_that_goes_away_is_not_an_error() {
    use std::process::{Command, Stdio};
    let s = copy_of("books");
    // A pipe whose reading end is gone: `true` holds that end and exits.
    let mut reader = Command::new("true").stdin(Stdio::piped()).spawn().unwrap();
    let pipe = reader.stdin.take().unwrap();
    reader.wait().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ea"))
        .arg("--root")
        .arg(&s.root)
        .arg("check")
        .env_remove("EA_ROOT")
        .stdout(Stdio::from(pipe))
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!((out.status.code(), String::from_utf8_lossy(&out.stderr).as_ref()), (Some(0), ""));
}
