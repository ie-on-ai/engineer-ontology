//! `ea like`: the closed cases on the same machine kind, in the same group or with the same
//! failure, nearest first; those whose data shares the most ticks with a named record; and the
//! look-up by a dataset's own words. Only done cases with tags are shown.

mod common;
use common::*;
use serde_json::json;

const PUMP_CASE: &str = "cases/2026-01-05-pump-seal";
const PRESS_CASE: &str = "cases/2026-01-12-press-drift";
const OVEN_CASE: &str = "cases/2026-01-20-oven-ramp";

const PUMP: &str = "\
2026-01-05-pump-seal    Pump seal
  data          one pump, 30 days
  machine       pump: shaft seal
  goes wrong    leak
  question 2    faults in service    held back by time
  methods       own-baseline (against the first week)
  H1 shows      supported
      The current rises before a seal change.
  H2 beats      cannot tell
      The rise gives more notice than the fixed alarm limit.
  review        - The first rule counted the day of the change itself.
  rules         count-first
";

const PRESS: &str = "\
2026-01-12-press-drift    Press drift
  data          one press, 2 years | 3 shifts
  machine       press: ram
  goes wrong    drift
  questions 3, 5 faults none    held back none
  methods       change-points
  H1 changed    supported
      Stroke time drifted upward over the two years.
  H2 shows      rejected
      The drift shows as more \"slow\" strokes.
  H3 beats      rejected
      A change-point watch gives more notice than the fixed limit.
";

const NO_PUMP: &str = "Same machine kind: compressor (no closed case)\n";
const PUMP_BANDS: &str = "Same machine kind: pump (1 closed case)\n\n{PUMP}\nSame group: Fluid machines (no other closed case)\n";
const OVEN_A: &str = "datasets/oven-a.json";

const LIKE_OVEN_A: &str = "\
Like data: oven-a has one-unit, normal-period, slow

  2 shared  2026-01-05-pump-seal    Pump seal
      one-unit, normal-period
  2 shared  2026-01-12-press-drift  Press drift
      one-unit, slow
  (ea show CASE gives a case's verdicts, what review caught and the rules it added)
";
/// The last line of the band of like data, which gives a case a row and no more.
const IN_FULL: &str = "  (ea show CASE gives a case's verdicts, what review caught and the rules it added)\n";
const NO_LISTS: &str = "ea: this repository has no lists/, so there is nothing to sort by\n";

/// Runs `ea like` with more arguments and returns all three: code, output, error.
fn like(s: &Scratch, more: &[&str]) -> (i32, String, String) {
    let mut args = vec!["like"];
    args.extend_from_slice(more);
    ea(&s.root, &args)
}

/// What a run that went well looks like.
fn well(out: String) -> (i32, String, String) {
    (0, out, String::new())
}

fn words(n: usize) -> String {
    "word ".repeat(n / 5).trim_end().to_string()
}

#[test]
fn the_same_machine_kind_comes_first_and_in_full() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--machine", "pump"]),
        well(format!("Same machine kind: pump (1 closed case)\n\n{PUMP}\nSame group: Fluid machines (no other closed case)\n"))
    );
}

#[test]
fn a_kind_without_a_case_falls_back_on_its_group() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--machine", "compressor"]),
        well(format!(
            "{NO_PUMP}\nSame group: Fluid machines (1 closed case)\n  2026-01-05-pump-seal  pump  Pump seal\n  (--all opens them)\n"
        ))
    );
}

#[test]
fn all_opens_the_folded_band() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--machine", "compressor", "--all"]),
        well(format!("{NO_PUMP}\nSame group: Fluid machines (1 closed case)\n\n{PUMP}"))
    );
}

#[test]
fn a_folded_band_lists_a_line_a_case_in_columns() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |v| v["machine"] = "pump".into());
    assert_eq!(
        like(&s, &["--machine", "compressor"]),
        well(format!(
            "{NO_PUMP}\nSame group: Fluid machines (2 closed cases)\n  2026-01-05-pump-seal    pump  Pump seal\n  2026-01-12-press-drift  pump  Press drift\n  (--all opens them)\n"
        ))
    );
}

#[test]
fn a_group_asked_for_is_shown_in_full() {
    let s = copy_of("books");
    assert_eq!(like(&s, &["--group", "fluid-machines"]), well(format!("Same group: Fluid machines (1 closed case)\n\n{PUMP}")));
    // Beside one of its kinds it is still one band, and it is not folded.
    assert_eq!(
        like(&s, &["--machine", "compressor", "--group", "fluid-machines"]),
        well(format!("{NO_PUMP}\nSame group: Fluid machines (1 closed case)\n\n{PUMP}"))
    );
}

#[test]
fn the_same_failure_is_a_band() {
    let s = copy_of("books");
    assert_eq!(like(&s, &["--fails", "drift"]), well(format!("Same failure: drift (1 closed case)\n\n{PRESS}")));
}

#[test]
fn a_case_is_printed_once() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--machine", "pump", "--fails", "leak"]),
        well(format!(
            "Same machine kind: pump (1 closed case)\n\n{PUMP}\nSame group: Fluid machines (no other closed case)\n\nSame failure: leak (no other closed case)\n"
        ))
    );
}

/// The pump case is in the compressor's group, and it is the case with the leak. What was asked
/// for is shown in full: the folded band does not keep the case to itself.
#[test]
fn a_failure_asked_for_is_never_folded_away() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--machine", "compressor", "--fails", "leak"]),
        well(format!("{NO_PUMP}\nSame group: Fluid machines (no other closed case)\n\nSame failure: leak (1 closed case)\n\n{PUMP}"))
    );
}

#[test]
fn several_cases_in_a_band_stand_a_blank_line_apart() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS_CASE}/tags.json"), |v| v["machine"] = "pump".into());
    let press = PRESS.replace("  machine       press: ram\n", "  machine       pump: ram\n");
    assert_eq!(
        like(&s, &["--machine", "pump"]),
        well(format!("Same machine kind: pump (2 closed cases)\n\n{PUMP}\n{press}\nSame group: Fluid machines (no other closed case)\n"))
    );
}

#[test]
fn two_kinds_of_one_group_share_its_band() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--machine", "pump", "--machine", "compressor", "--machine", "pump"]),
        well(format!("Same machine kind: pump (1 closed case)\n\n{PUMP}\n{NO_PUMP}\nSame group: Fluid machines (no other closed case)\n"))
    );
}

#[test]
fn two_failures_are_two_bands_in_the_order_asked() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--fails", "drift", "--fails", "leak"]),
        well(format!("Same failure: drift (1 closed case)\n\n{PRESS}\nSame failure: leak (1 closed case)\n\n{PUMP}"))
    );
}

#[test]
fn a_long_statement_wraps_under_its_hypothesis() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| v["hypotheses"][0]["statement"] = words(300).into());
    let (code, out, _) = like(&s, &["--machine", "pump"]);
    assert_eq!(code, 0);
    assert!(out.lines().all(|line| line.chars().count() <= 100 && !line.ends_with(' ')), "{out}");
    let statement: Vec<&str> =
        out.lines().skip_while(|line| *line != "  H1 shows      supported").skip(1).take_while(|line| !line.starts_with("  H2")).collect();
    assert_eq!(statement.len(), 4, "{out}");
    assert!(statement.iter().all(|line| line.starts_with("      word")), "{out}");
}

#[test]
fn long_data_wraps_under_itself() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["data"] = words(150).into());
    let (_, out, _) = like(&s, &["--machine", "pump"]);
    assert!(out.lines().all(|line| line.chars().count() <= 100), "{out}");
    assert!(out.contains("\n  data          word word"), "{out}");
    assert!(out.contains("\n                word word"), "{out}");
}

#[test]
fn review_lines_are_told_apart() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["review"].as_array_mut().unwrap().push(words(150).into()));
    let (code, out, _) = like(&s, &["--machine", "pump"]);
    assert_eq!(code, 0);
    assert!(out.lines().all(|line| line.chars().count() <= 100), "{out}");
    // The second line has its own dash, and goes on under its own text.
    assert!(out.contains("  review        - The first rule counted the day of the change itself.\n                - word word"), "{out}");
    assert!(out.contains("\n                  word word"), "{out}");
    assert!(out.contains(" word\n  rules         count-first\n"), "{out}");
}

#[test]
fn an_id_on_no_list_is_shown_as_written() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| {
        v["goes_wrong"] = json!(["squeal", "leak"]);
        v["faults_from"] = json!(["elsewhere"]);
        v["hold_back"] = json!(["by-luck"]);
        v["hypotheses"]["H1"] = "guess".into();
    });
    let (code, out, err) = like(&s, &["--machine", "pump"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("  goes wrong    squeal, leak\n  question 2    faults elsewhere    held back by-luck\n"), "{out}");
    assert!(out.contains("  H1 guess      supported\n"), "{out}");
}

#[test]
fn a_machine_kind_on_no_list_in_a_case_is_shown_as_written() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["machine"] = "lathe".into());
    let (code, out, _) = like(&s, &["--fails", "leak"]);
    assert_eq!(code, 0);
    assert!(out.contains("  machine       lathe: shaft seal\n"), "{out}");
    // It is a case of no kind on the list, so no band of a kind or a group holds it.
    assert_eq!(
        like(&s, &["--machine", "pump"]).1,
        "Same machine kind: pump (no closed case)\n\nSame group: Fluid machines (no closed case)\n"
    );
}

/// The books disagree: a hypothesis has no verdict, and the tags give it no kind. The look-up
/// goes on and shows what there is.
#[test]
fn a_hypothesis_without_a_verdict_or_a_kind_is_shown_as_it_is() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v["verdicts"].as_array_mut().unwrap().retain(|entry| entry["hypothesis"] != "H2");
    });
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| {
        v["hypotheses"].as_object_mut().unwrap().remove("H2");
    });
    let (code, out, err) = like(&s, &["--machine", "pump"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("  H2            no verdict\n      The rise gives more notice than the fixed alarm limit.\n"), "{out}");
}

#[test]
fn parts_that_are_empty_are_left_out() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| {
        v["part"] = "".into();
        v["data"] = " ".into();
        v["faults_from"] = json!([]);
        v["methods"] = json!([]);
        v["method_notes"] = json!({});
    });
    let (code, out, _) = like(&s, &["--machine", "pump"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(
            "2026-01-05-pump-seal    Pump seal\n  machine       pump\n  goes wrong    leak\n  question 2    held back by time\n  H1 shows"
        ),
        "{out}"
    );
}

#[test]
fn a_done_case_without_tags_is_named() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP_CASE}/tags.json"));
    assert_eq!(
        like(&s, &["--machine", "pump"]),
        well(
            "Same machine kind: pump (no closed case)\n\nSame group: Fluid machines (no closed case)\n\n1 closed case has no tags and is left out: 2026-01-05-pump-seal\n"
                .to_string()
        )
    );
}

#[test]
fn a_value_on_no_list_is_a_wrong_command_line() {
    let s = copy_of("books");
    let wrong = |more: &[&str], said: &str| assert_eq!(like(&s, more), (2, String::new(), format!("ea: {said}\n")), "{more:?}");
    wrong(&["--machine", "pmup"], "--machine: \"pmup\" is not on lists/equipment.json, and no id or title there has these words");
    wrong(&["--group", "fluids"], "--group: \"fluids\" is not on lists/equipment.json, and no id or title there has these words");
    wrong(&["--fails", "laek"], "--fails: \"laek\" is not on lists/goes-wrong.json, and no id or title there has these words");
    // A group is no machine kind, and a machine kind is no group.
    wrong(
        &["--machine", "fluid-machines"],
        "--machine: \"fluid-machines\" is not on lists/equipment.json, and no id or title there has these words",
    );
    wrong(&["--group", "pump"], "--group: \"pump\" is not on lists/equipment.json, and no id or title there has these words");
    // One wrong value beside a right one: nothing is shown.
    wrong(
        &["--machine", "pump", "--fails", "laek"],
        "--fails: \"laek\" is not on lists/goes-wrong.json, and no id or title there has these words",
    );
}

#[test]
fn like_needs_something_to_be_like() {
    let s = copy_of("books");
    for more in [&[][..], &["--all"][..]] {
        let (code, out, err) = like(&s, more);
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
        assert!(err.contains("--machine"), "{err}");
    }
}

#[test]
fn an_unfinished_case_is_never_shown() {
    let s = copy_of("books");
    let tags = std::fs::read_to_string(s.root.join(PUMP_CASE).join("tags.json")).unwrap();
    put(&s.root, &format!("{OVEN_CASE}/tags.json"), &tags);
    assert_eq!(
        like(&s, &["--machine", "pump"]),
        well(format!("Same machine kind: pump (1 closed case)\n\n{PUMP}\nSame group: Fluid machines (no other closed case)\n"))
    );
}

#[test]
fn a_repo_without_lists_says_so() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    assert_eq!(like(&s, &["--machine", "pump"]), (1, String::new(), NO_LISTS.to_string()));
}

#[test]
fn a_file_that_does_not_read_stops_it() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS_CASE}/case.json"), "{\"id\": ");
    let (code, out, err) = like(&s, &["--machine", "pump"]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert!(out.contains(&format!("{PRESS_CASE}/case.json: file: not valid JSON")), "{out}");
    assert!(!out.contains("Same machine kind"), "{out}");
}

// ---- like data: a record's ticks ----

/// The bands of `--machine pump` on the fresh fixture.
fn pump_bands() -> String {
    PUMP_BANDS.replace("{PUMP}", PUMP)
}

/// Adds a made-up done case of a machine kind, which reads a record of its own with these ticks.
fn add_case(s: &Scratch, day: u8, letter: &str, machine: &str, shape: &[&str]) {
    let id = format!("2026-02-{day:02}-{letter}");
    let record = format!("data-{letter}");
    put(&s.root, &format!("datasets/{record}.json"), &json!({"name": record, "shape": shape}).to_string());
    let case = json!({
        "id": id, "title": format!("Case {letter}, made up"), "question": 2, "status": "done", "dataset": record,
        "hypotheses": [], "tests": [], "verdicts": [], "findings": []
    });
    put(&s.root, &format!("cases/{id}/case.json"), &case.to_string());
    let tags = json!({
        "short": format!("Case {letter}"), "data": "made up", "questions": [2], "machine": machine, "part": "seal",
        "goes_wrong": ["leak"], "faults_from": ["in-service"], "hold_back": ["by-time"], "methods": [], "method_notes": {},
        "hypotheses": {}, "review": [], "rules_added": []
    });
    put(&s.root, &format!("cases/{id}/tags.json"), &tags.to_string());
}

#[test]
fn like_data_names_the_shared_ticks() {
    let s = copy_of("books");
    assert_eq!(like(&s, &["--record", "oven-a"]), well(LIKE_OVEN_A.to_string()));
}

#[test]
fn the_ticks_of_all_a_cases_records_count() {
    let s = copy_of("books");
    edit(&s.root, "datasets/press-b.json", |v| v["shape"] = json!(["normal-period"]));
    assert_eq!(
        like(&s, &["--record", "oven-a"]),
        well(
            "Like data: oven-a has one-unit, normal-period, slow\n\n  3 shared  2026-01-12-press-drift  Press drift\n      one-unit, normal-period, slow\n  2 shared  2026-01-05-pump-seal    Pump seal\n      one-unit, normal-period\n  (ea show CASE gives a case's verdicts, what review caught and the rules it added)\n"
                .to_string()
        )
    );
}

#[test]
fn the_record_of_a_case_itself_shares_every_tick() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--record", "pump-a"]),
        well(
            "Like data: pump-a has one-unit, normal-period\n\n  2 shared  2026-01-05-pump-seal    Pump seal\n      one-unit, normal-period\n  1 shared  2026-01-12-press-drift  Press drift\n      one-unit\n  (ea show CASE gives a case's verdicts, what review caught and the rules it added)\n"
                .to_string()
        )
    );
}

#[test]
fn a_record_that_shares_nothing() {
    let s = copy_of("books");
    edit(&s.root, OVEN_A, |v| v["shape"] = json!(["several-units"]));
    assert_eq!(
        like(&s, &["--record", "oven-a"]),
        well("Like data: oven-a has several-units\n\n  no closed case shares a tick\n".to_string())
    );
}

#[test]
fn only_the_five_nearest_and_their_ties() {
    let s = copy_of("books");
    add_case(&s, 1, "a", "pump", &["one-unit", "normal-period", "slow"]);
    add_case(&s, 2, "b", "pump", &["set-states", "slow", "normal-period", "one-unit"]);
    add_case(&s, 3, "c", "pump", &["one-unit", "slow"]);
    add_case(&s, 4, "d", "pump", &["normal-period", "slow"]);
    add_case(&s, 5, "e", "pump", &["slow"]);
    add_case(&s, 6, "f", "pump", &["one-unit", "several-units"]);
    let nearest = "\
Like data: oven-a has one-unit, normal-period, slow

  3 shared  2026-02-01-a            Case a
      one-unit, normal-period, slow
  3 shared  2026-02-02-b            Case b
      one-unit, normal-period, slow
  2 shared  2026-01-05-pump-seal    Pump seal
      one-unit, normal-period
  2 shared  2026-01-12-press-drift  Press drift
      one-unit, slow
  2 shared  2026-02-03-c            Case c
      one-unit, slow
  2 shared  2026-02-04-d            Case d
      normal-period, slow
";
    let fewer = "  1 shared  2026-02-05-e            Case e\n      slow\n  1 shared  2026-02-06-f            Case f\n      one-unit\n";
    assert_eq!(like(&s, &["--record", "oven-a"]), well(format!("{nearest}  (2 more share fewer ticks; --all lists them)\n{IN_FULL}")));
    assert_eq!(like(&s, &["--record", "oven-a", "--all"]), well(format!("{nearest}{fewer}{IN_FULL}")));
}

#[test]
fn one_more_is_said_in_the_singular() {
    let s = copy_of("books");
    add_case(&s, 1, "a", "pump", &["one-unit", "normal-period", "slow"]);
    add_case(&s, 2, "b", "pump", &["one-unit", "normal-period", "slow"]);
    add_case(&s, 3, "c", "pump", &["one-unit", "slow"]);
    add_case(&s, 5, "e", "pump", &["slow"]);
    let (code, out, _) = like(&s, &["--record", "oven-a"]);
    assert_eq!(code, 0);
    assert_eq!(out.lines().filter(|line| line.contains(" shared  ")).count(), 5, "{out}");
    assert!(out.ends_with(&format!("      one-unit, slow\n  (1 more shares fewer ticks; --all lists it)\n{IN_FULL}")), "{out}");
}

#[test]
fn five_cases_or_fewer_are_all_listed() {
    let s = copy_of("books");
    add_case(&s, 1, "a", "pump", &["one-unit", "normal-period", "slow"]);
    add_case(&s, 5, "e", "pump", &["slow"]);
    add_case(&s, 6, "f", "pump", &["one-unit", "several-units"]);
    let (code, out, _) = like(&s, &["--record", "oven-a"]);
    assert_eq!(code, 0);
    assert_eq!(out.lines().filter(|line| line.contains(" shared  ")).count(), 5, "{out}");
    assert!(!out.contains("--all"), "{out}");
}

#[test]
fn machine_and_record_together() {
    let s = copy_of("books");
    // The band of like data is a view of its own: it lists the pump case again, by its line.
    assert_eq!(like(&s, &["--machine", "pump", "--record", "oven-a"]), well(format!("{}\n{LIKE_OVEN_A}", pump_bands())));
}

#[test]
fn a_named_record_must_be_there_and_ticked() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--record", "nothing"]),
        (2, String::new(), "ea: --record: no record named \"nothing\" in datasets/\n".to_string())
    );
    assert_eq!(
        like(&s, &["--record", "spare"]),
        (1, "datasets/spare.json: shape: not ticked yet, tick it from lists/data-shape.json\n".to_string(), String::new())
    );
}

#[test]
fn a_case_without_tags_is_left_out_of_like_data_and_named() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP_CASE}/tags.json"));
    assert_eq!(
        like(&s, &["--record", "oven-a"]),
        well(
            "Like data: oven-a has one-unit, normal-period, slow\n  no closed case has: normal-period\n\n  2 shared  2026-01-12-press-drift  Press drift\n      one-unit, slow\n  (ea show CASE gives a case's verdicts, what review caught and the rules it added)\n\n1 closed case has no tags and is left out: 2026-01-05-pump-seal\n"
                .to_string()
        )
    );
}

#[test]
fn a_tick_written_twice_counts_once() {
    let s = copy_of("books");
    edit(&s.root, OVEN_A, |v| v["shape"] = json!(["slow", "one-unit", "slow"]));
    let (code, out, _) = like(&s, &["--record", "oven-a"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("Like data: oven-a has slow, one-unit\n\n  2 shared  2026-01-12-press-drift  Press drift\n      slow, one-unit\n"),
        "{out}"
    );
}

// ---- the look-up by a dataset's own words ----

#[test]
fn words_found_in_a_case_lead_to_its_machine_kind() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--text", "shaft seal"]),
        well(format!("\"shaft seal\" is in 1 closed case of the machine kind pump: Pump seal\n\n{}", pump_bands()))
    );
}

#[test]
fn words_find_a_list_item_by_its_id() {
    let s = copy_of("books");
    // No item of the fixture has a word in its id that is not in its title or meaning, so one is added.
    edit(&s.root, "lists/goes-wrong.json", |v| {
        v.as_array_mut().unwrap().push(json!({"id": "wear-out", "title": "worn part", "means": "a part gives way"}));
    });
    let (code, out, err) = like(&s, &["--text", "wear"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.starts_with("\"wear\" names what goes wrong: worn part\n"), "{out}");
}

#[test]
fn words_are_found_whatever_their_case_and_order() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--text", "SEAL shaft"]),
        well(format!("\"SEAL shaft\" is in 1 closed case of the machine kind pump: Pump seal\n\n{}", pump_bands()))
    );
}

#[test]
fn words_in_the_equipment_text_count() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--text", "centrifugal"]),
        well(format!("\"centrifugal\" is in 1 closed case of the machine kind pump: Pump seal\n\n{}", pump_bands()))
    );
}

#[test]
fn words_that_name_a_machine_kind() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--text", "compressor"]),
        well(format!(
            "\"compressor\" names the machine kind compressor\n\n{NO_PUMP}\nSame group: Fluid machines (1 closed case)\n  2026-01-05-pump-seal  pump  Pump seal\n  (--all opens them)\n"
        ))
    );
    // A kind that its title names is not named a second time through its cases.
    assert_eq!(like(&s, &["--text", "pump"]), well(format!("\"pump\" names the machine kind pump\n\n{}", pump_bands())));
}

#[test]
fn words_in_a_list_items_meaning_count() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--text", "fluid gets out"]),
        well(format!("\"fluid gets out\" names what goes wrong: leak\n\nSame failure: leak (1 closed case)\n\n{PUMP}"))
    );
}

#[test]
fn words_in_a_group_count() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--text", "press a part"]),
        well(format!("\"press a part\" names the group Forming machines\n\nSame group: Forming machines (1 closed case)\n\n{PRESS}"))
    );
}

#[test]
fn a_kind_found_in_more_cases_comes_first() {
    let s = copy_of("books");
    add_case(&s, 1, "a", "press", &["slow"]);
    add_case(&s, 2, "b", "press", &["slow"]);
    let (code, out, err) = like(&s, &["--text", "made"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.starts_with(
            "\"made\" is in 3 closed cases of the machine kind press: Press drift, Case a, Case b\n\"made\" is in 1 closed case of the machine kind pump: Pump seal\n\nSame machine kind: press (3 closed cases)\n"
        ),
        "{out}"
    );
    let heads: Vec<&str> = out.lines().filter(|line| line.starts_with("Same ")).collect();
    assert_eq!(
        heads,
        [
            "Same machine kind: press (3 closed cases)",
            "Same machine kind: pump (1 closed case)",
            "Same group: Forming machines (no other closed case)",
            "Same group: Fluid machines (no other closed case)"
        ]
    );
}

#[test]
fn words_found_nowhere() {
    let s = copy_of("books");
    assert_eq!(like(&s, &["--text", "turbine"]), well("nothing found for \"turbine\"\n".to_string()));
    // Beside another option, that option is still answered.
    assert_eq!(like(&s, &["--machine", "pump", "--text", "turbine"]), well(format!("nothing found for \"turbine\"\n\n{}", pump_bands())));
}

#[test]
fn words_beside_other_options_add_to_them() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--fails", "drift", "--text", "shaft seal"]),
        well(format!(
            "\"shaft seal\" is in 1 closed case of the machine kind pump: Pump seal\n\n{}\nSame failure: drift (1 closed case)\n\n{PRESS}",
            pump_bands()
        ))
    );
}

#[test]
fn equipment_that_is_not_text_is_no_trouble() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| v["context"]["equipment"] = json!({"kind": "pump"}));
    assert_eq!(like(&s, &["--text", "centrifugal"]), well("nothing found for \"centrifugal\"\n".to_string()));
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v.as_object_mut().unwrap().remove("context");
    });
    assert_eq!(like(&s, &["--text", "centrifugal"]), well("nothing found for \"centrifugal\"\n".to_string()));
}

#[test]
fn no_words_are_a_wrong_command_line() {
    let s = copy_of("books");
    assert_eq!(like(&s, &["--text", "  "]), (2, String::new(), "ea: --text: no words given\n".to_string()));
}

#[test]
fn a_case_without_tags_is_not_found_by_words() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP_CASE}/tags.json"));
    assert_eq!(
        like(&s, &["--text", "centrifugal"]),
        well("nothing found for \"centrifugal\"\n\n1 closed case has no tags and is left out: 2026-01-05-pump-seal\n".to_string())
    );
}

#[test]
fn the_ticks_no_closed_case_has_are_named() {
    let s = copy_of("books");
    edit(&s.root, OVEN_A, |v| v["shape"] = json!(["one-unit", "set-states", "several-units", "set-states"]));
    assert_eq!(
        like(&s, &["--record", "oven-a"]),
        well(format!(
            "Like data: oven-a has one-unit, set-states, several-units\n  no closed case has: set-states, several-units\n\n  1 shared  2026-01-05-pump-seal    Pump seal\n      one-unit\n  1 shared  2026-01-12-press-drift  Press drift\n      one-unit\n{IN_FULL}"
        ))
    );
}

#[test]
fn a_tick_only_a_case_without_tags_has_is_named() {
    let s = copy_of("books");
    remove(&s.root, "cases/2026-01-12-press-drift/tags.json");
    let (code, out, _) = like(&s, &["--record", "oven-a"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("Like data: oven-a has one-unit, normal-period, slow\n  no closed case has: slow\n\n"), "{out}");
}

#[test]
fn a_title_typed_for_an_id_is_taken() {
    let s = copy_of("books");
    let by_id = like(&s, &["--machine", "pump"]);
    assert_eq!(by_id.0, 0);
    let (code, out, err) = like(&s, &["--machine", "  pUMP "]);
    assert_eq!((code, out), (0, by_id.1));
    assert_eq!(err, "ea: --machine: \"  pUMP \" taken as pump\n");
}

#[test]
fn a_near_miss_is_refused_with_the_ids_it_may_be() {
    let s = copy_of("books");
    assert_eq!(
        like(&s, &["--machine", "pum"]),
        (2, String::new(), "ea: --machine: \"pum\" is not on lists/equipment.json; it may be one of: pump (pump)\n".to_string())
    );
    let (code, out, err) = like(&s, &["--fails", "laek"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert_eq!(err, "ea: --fails: \"laek\" is not on lists/goes-wrong.json, and no id or title there has these words\n");
}

#[test]
fn an_id_wins_over_a_title_and_two_titles_are_refused() {
    let s = copy_of("books");
    let by_id = like(&s, &["--machine", "press"]);
    assert_eq!(by_id.0, 0);
    // Two kinds with one title: neither is taken, and both are named.
    edit(&s.root, "lists/equipment.json", |v| {
        v[0]["machines"][1]["title"] = json!("heavy");
        v[1]["machines"][0]["title"] = json!("heavy");
    });
    assert_eq!(
        like(&s, &["--machine", "heavy"]),
        (
            2,
            String::new(),
            "ea: --machine: \"heavy\" is not on lists/equipment.json; it may be one of: compressor (heavy), press (heavy)\n".to_string()
        )
    );
    // A kind whose title is another kind's id: the id is taken, with no line to say otherwise.
    edit(&s.root, "lists/equipment.json", |v| {
        v[0]["machines"][1]["title"] = json!("press");
        v[1]["machines"][0]["title"] = json!("press");
    });
    let (code, out, err) = like(&s, &["--machine", "press"]);
    assert_eq!((code, out, err.as_str()), (0, by_id.1, ""));
}

#[test]
fn a_record_is_named_by_name_file_or_path() {
    let s = copy_of("books");
    let by_name = like(&s, &["--record", "oven-a"]);
    assert_eq!(by_name.0, 0);
    for typed in ["oven-a.json", "datasets/oven-a.json"] {
        assert_eq!(like(&s, &["--record", typed]), by_name, "{typed}");
    }
    assert_eq!(
        like(&s, &["--record", "../cases/index"]),
        (2, String::new(), "ea: --record: no record named \"../cases/index\" in datasets/\n".to_string())
    );
    assert_eq!(like(&s, &["--record", ""]), (2, String::new(), "ea: --record: no record named \"\" in datasets/\n".to_string()));
}
