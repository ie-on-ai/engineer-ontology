//! `ea show`: one case in full, from its case file and its tags. The free part of a case file
//! is shown as it comes, whatever its shape. An unfinished case shows its status and no more.

mod common;
use common::*;
use serde_json::json;

const PUMP_CASE: &str = "cases/2026-01-05-pump-seal";
const PRESS_CASE: &str = "cases/2026-01-12-press-drift";

const PUMP: &str = "\
2026-01-05-pump-seal    Pump seal    done
Pump 7: does a seal leak show in the motor current?

  question      2. Is it running right?
  data          one pump, 30 days
  records       pump-a
  machine       pump (Fluid machines): shaft seal
  goes wrong    leak
  faults        in service
  held back     by time
  methods       own-baseline (against the first week)

Context
  equipment     A made-up centrifugal pump with a mechanical shaft seal.
  process       It moves water around a loop. One cycle is a day of steady running.
  data_reach
    collected   Motor current and flow, one value a minute, for 30 days.
    how         Made up for the tests of the ea tool.
    misses      Nothing is measured at the seal itself.
  limits
    - signal: current; kind: control; low: 2; high: 9
  events
    - when: day 12; what: seal changed

Hypotheses
  H1 shows      supported: a rise of 0.9 A
      The current rises before a seal change.
  H2 beats      cannot tell: 3 seal changes, too few to compare
      The rise gives more notice than the fixed alarm limit.

Findings
  F1  The current rose by 0.9 A in the week before the seal change.
  F2  Three seal changes are too few to compare two warnings.

Review
  - The first rule counted the day of the change itself.

Rules added
  count-first
";

/// The press case writes its context another way: text where an object is usual, an object where
/// a list is usual. It answers two questions, reads two records, and has no review notes.
const PRESS: &str = "\
2026-01-12-press-drift    Press drift    done
Press 3: drift at 40 °C – \"slow\" strokes

  questions     3. Same as its peers? 5. Keep it running
  data          one press, 2 years | 3 shifts
  records       press-a, press-b
  machine       press (Forming machines): ram
  goes wrong    drift
  faults        none
  held back     none
  methods       change-points

Context
  equipment     A made-up hydraulic press with one ram.
  process       It forms one part a stroke. A shift is about 2,000 strokes.
  data_reach    Stroke time and oil temperature for every stroke over two years, made up for the
                tests of the ea tool.
  limits
    stroke_time above 1.2 s is called slow (a spec limit)
  events        none logged

Inferred
  - The oil warms through a shift.

Hypotheses
  H1 changed    supported: 12 ms later per stroke
      Stroke time drifted upward over the two years.
  H2 shows      rejected: a share of 0.25, \"slow\" strokes did not rise
      The drift shows as more \"slow\" strokes.
  H3 beats      rejected: 0 days of extra notice
      A change-point watch gives more notice than the fixed limit.

Findings
  F1  Stroke time rose by 12 ms over two years, at 40 °C oil.

Actions
  - Watch the level, not the limit.
";

fn show(s: &Scratch, what: &str) -> (i32, String, String) {
    ea(&s.root, &["show", what])
}

/// Runs `ea show`, expects it to go well, and returns what it printed.
fn shown(s: &Scratch, what: &str) -> String {
    let (code, out, err) = show(s, what);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    out
}

fn words(n: usize) -> String {
    "word ".repeat(n / 5).trim_end().to_string()
}

#[test]
fn a_case_is_shown_in_full() {
    let s = copy_of("books");
    assert_eq!(show(&s, "2026-01-05-pump-seal"), (0, PUMP.to_string(), String::new()));
}

#[test]
fn a_part_of_the_id_is_enough() {
    let s = copy_of("books");
    assert_eq!(shown(&s, "pump"), PUMP);
    assert_eq!(shown(&s, "01-05"), PUMP);
}

#[test]
fn the_whole_name_wins_over_a_part() {
    let s = copy_of("books");
    put(&s.root, "cases/2026-01-05-pump-seal-again/case.json", "{\"status\": \"context\"}");
    assert_eq!(shown(&s, "2026-01-05-pump-seal"), PUMP);
    assert_eq!(
        show(&s, "pump"),
        (2, String::new(), "ea: \"pump\" matches 2 cases: 2026-01-05-pump-seal, 2026-01-05-pump-seal-again\n".to_string())
    );
}

#[test]
fn context_written_another_way_is_shown_as_it_comes() {
    let s = copy_of("books");
    assert_eq!(show(&s, "press"), (0, PRESS.to_string(), String::new()));
}

#[test]
fn text_that_is_not_plain_ascii_is_kept() {
    let s = copy_of("books");
    assert_eq!(shown(&s, "press").lines().nth(1).unwrap(), "Press 3: drift at 40 °C – \"slow\" strokes");
}

#[test]
fn empty_parts_are_left_out() {
    let s = copy_of("books");
    let out = shown(&s, "press");
    for part in ["Review", "Rules added", "Open items"] {
        assert!(!out.contains(part), "{part}: {out}");
    }
    // Nothing at all in the free lists, no findings and no context: the parts go, the rest stays.
    edit(&s.root, &format!("{PRESS_CASE}/case.json"), |v| {
        v["inferred"] = json!([]);
        v["actions"] = json!({});
        v["findings"] = json!([]);
        v.as_object_mut().unwrap().remove("context");
    });
    let out = shown(&s, "press");
    let heads: Vec<&str> = out.lines().filter(|line| !line.is_empty() && !line.starts_with(' ')).collect();
    assert_eq!(heads, ["2026-01-12-press-drift    Press drift    done", "Press 3: drift at 40 °C – \"slow\" strokes", "Hypotheses"]);
}

#[test]
fn every_free_list_is_shown_in_the_order_of_a_case_file() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v["inferred"] = json!([{"item": "the seal runs warm", "basis": "a note in the log"}]);
        v["actions"] = json!(["Change the seal at the first rise."]);
        v["open_items"] = json!([{"item": "why the flow dips", "why_data_cannot_answer": "no flow meter"}]);
    });
    let out = shown(&s, "pump");
    let heads: Vec<&str> = out.lines().filter(|line| !line.is_empty() && !line.starts_with(' ')).skip(2).collect();
    assert_eq!(heads, ["Context", "Inferred", "Hypotheses", "Findings", "Actions", "Open items", "Review", "Rules added"]);
    assert!(out.contains("Inferred\n  - item: the seal runs warm; basis: a note in the log\n\nHypotheses\n"), "{out}");
    assert!(out.contains("Actions\n  - Change the seal at the first rise.\n\nOpen items\n  - item: why the flow dips; why_data_cannot_answer: no flow meter\n\nReview\n"), "{out}");
}

#[test]
fn an_object_in_a_list_that_is_too_long_for_a_line_goes_one_pair_to_a_line() {
    let s = copy_of("books");
    let advice = words(150);
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| v["actions"] = json!([{"id": "A1", "advice": advice, "finding": "F1"}]));
    let out = shown(&s, "pump");
    assert!(out.lines().all(|line| line.chars().count() <= 100), "{out}");
    let actions: Vec<&str> = out.lines().skip_while(|line| *line != "Actions").take_while(|line| !line.is_empty()).collect();
    assert_eq!(actions.len(), 5, "{out}");
    assert_eq!(actions[1], "  - id: A1");
    assert!(actions[2].starts_with("    advice: word word"), "{out}");
    assert!(actions[3].starts_with("      word word"), "{out}");
    assert_eq!(actions[4], "    finding: F1");
}

#[test]
fn a_deep_or_odd_context_value_does_not_break_it() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v["context"]["limits"] = json!([[1, {"a": null}], 3.5, true, "plain text", {}]);
        v["context"]["events"] = json!([]);
        v["context"]["data_reach"]["deeper"] = json!({"still": {"deeper": "down here"}});
        v["context"]["count"] = json!(7);
    });
    let out = shown(&s, "pump");
    assert!(
        out.contains("  limits\n    - [1,{\"a\":null}]\n    - 3.5\n    - true\n    - plain text\n    - {}\n  events        []\n"),
        "{out}"
    );
    assert!(
        out.contains("    misses      Nothing is measured at the seal itself.\n    deeper\n      still\n        deeper  down here\n"),
        "{out}"
    );
    assert!(out.contains("  count         7\n\nHypotheses\n"), "{out}");
}

#[test]
fn context_that_is_not_an_object_is_shown_as_it_comes() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| v["context"] = "It is all in the report.".into());
    assert!(shown(&s, "pump").contains("\n\nContext\n  It is all in the report.\n\nHypotheses\n"));
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| v["context"] = json!(["first", "second"]));
    assert!(shown(&s, "pump").contains("\n\nContext\n  - first\n  - second\n\nHypotheses\n"));
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| v["context"] = json!(3));
    assert!(shown(&s, "pump").contains("\n\nContext\n  3\n\nHypotheses\n"));
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| v["context"] = json!(null));
    assert!(!shown(&s, "pump").contains("Context"));
}

#[test]
fn long_text_wraps_at_100_characters() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v["title"] = words(150).into();
        v["findings"][0]["statement"] = words(150).into();
        v["verdicts"][0]["deciding_text"] = words(150).into();
        v["context"]["data_reach"]["how"] = words(150).into();
        v["context"]["events"][0]["what"] = words(150).into();
    });
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["review"][0] = words(150).into());
    let out = shown(&s, "pump");
    assert!(out.lines().all(|line| line.chars().count() <= 100 && !line.ends_with(' ')), "{out}");
    // The title goes on at the margin, and each of the others under its own text.
    let title: Vec<&str> = out.lines().skip(1).take_while(|line| !line.is_empty()).collect();
    assert_eq!(title.len(), 2, "{out}");
    assert!(title.iter().all(|line| line.starts_with("word word")), "{out}");
    assert!(out.contains("\n  F1  word word"), "{out}");
    assert!(out.contains("\n      word word"), "{out}");
    assert!(out.contains("\n  H1 shows      supported: word word"), "{out}");
    assert!(out.contains("\n                word word"), "{out}");
    assert!(out.contains("\n    how         word word"), "{out}");
    assert!(out.contains("\n    - when: day 12\n      what: word word"), "{out}");
    assert!(out.contains("\nReview\n  - word word"), "{out}");
    assert!(out.contains("\n    word word"), "{out}");
}

#[test]
fn white_space_in_a_key_or_a_value_does_not_break_a_line() {
    let s = copy_of("books");
    let apart = format!("x{}y", " ".repeat(120));
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v["context"] = json!({
            "two\nlines": "first\nsecond\tthird",
            "a list\nof things": ["one\ntwo"],
            "events": [{"wh\nat": "x\ny", "n": 1}, {"a": apart, "b": "z"}]
        });
    });
    let out = shown(&s, "pump");
    assert!(
        out.contains("\n\nContext\n  two lines     first second third\n  a list of things\n    - one two\n  events\n    - wh at: x y; n: 1\n    - a: x y; b: z\n\nHypotheses\n"),
        "{out}"
    );
}

#[test]
fn blank_text_is_not_shown() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v["context"] = "  ".into();
        v["verdicts"][0]["deciding_text"] = " ".into();
    });
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| {
        v["short"] = " ".into();
        v["review"] = json!(["", "The one note that says something.", "  "]);
        v["rules_added"] = json!([" "]);
    });
    edit(&s.root, "lists/equipment.json", |v| v[0]["title"] = " ".into());
    let out = shown(&s, "pump");
    assert!(out.starts_with("2026-01-05-pump-seal    done\nPump 7: does a seal leak show in the motor current?\n\n  question "), "{out}");
    assert!(out.contains("\n  machine       pump: shaft seal\n"), "{out}");
    assert!(!out.contains("Context"), "{out}");
    assert!(out.contains("\n  H1 shows      supported\n      The current rises"), "{out}");
    assert!(out.ends_with("\n\nReview\n  - The one note that says something.\n"), "{out}");
}

#[test]
fn a_key_longer_than_its_column_and_a_value_far_down() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v["context"] = json!({
            "a_key_that_is_longer": words(150),
            "l1": {"l2": {"l3": {"l4": {"l5": {"l6": {"l7": {"l8": {"l9": "far down", "a list": ["in it"]}}}}}}}}
        });
    });
    let out = shown(&s, "pump");
    assert!(out.lines().all(|line| line.chars().count() <= 100 && !line.ends_with(' ')), "{out}");
    // The value follows its key after one space, and goes on under itself.
    assert!(out.contains("\n  a_key_that_is_longer word word"), "{out}");
    assert!(out.contains(&format!("\n{}word word", " ".repeat(23))), "{out}");
    // Past the column of the values there is no label column left: a key, a space, the value.
    assert!(out.contains(&format!("\n{0}l8\n{0}  l9 far down\n{0}  a list\n{0}    - in it\n\nHypotheses\n", " ".repeat(16))), "{out}");
}

#[test]
fn an_unfinished_case_shows_its_status_only() {
    let s = copy_of("books");
    assert_eq!(
        show(&s, "oven"),
        (
            0,
            "2026-01-20-oven-ramp    context\nnot in the books yet: a case enters them when its status becomes done\n".to_string(),
            String::new()
        )
    );
}

#[test]
fn a_done_case_without_tags_says_so() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP_CASE}/tags.json"));
    let out = shown(&s, "pump");
    assert!(
        out.starts_with(
            "2026-01-05-pump-seal    done\nPump 7: does a seal leak show in the motor current?\n\n  question      2. Is it running right?\n  records       pump-a\n  tags          none yet (bin/ea check says what a closed case owes)\n\nContext\n"
        ),
        "{out}"
    );
    assert!(out.contains("  H1            supported: a rise of 0.9 A\n      The current rises before a seal change.\n"), "{out}");
    assert!(out.ends_with("  F2  Three seal changes are too few to compare two warnings.\n"), "{out}");
}

#[test]
fn a_case_is_shown_in_a_repo_without_lists() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    let out = shown(&s, "pump");
    assert!(
        out.contains("  machine       pump: shaft seal\n  goes wrong    leak\n  faults        in-service\n  held back     by-time\n"),
        "{out}"
    );
}

#[test]
fn ids_on_no_list_are_shown_as_written() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| {
        v["machine"] = "lathe".into();
        v["goes_wrong"] = json!(["squeal"]);
    });
    let out = shown(&s, "pump");
    assert!(out.contains("  machine       lathe: shaft seal\n  goes wrong    squeal\n"), "{out}");
}

#[test]
fn a_verdict_without_its_deciding_text_stands_alone() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/case.json"), |v| {
        v["verdicts"][0].as_object_mut().unwrap().remove("deciding_text");
        v["verdicts"][1]["deciding_text"] = json!(3);
    });
    let out = shown(&s, "pump");
    assert!(out.contains("  H1 shows      supported\n      The current rises"), "{out}");
    assert!(out.contains("  H2 beats      cannot tell\n      The rise gives"), "{out}");
}

#[test]
fn no_case_and_two_cases_are_wrong_command_lines() {
    let s = copy_of("books");
    assert_eq!(show(&s, "kiln"), (2, String::new(), "ea: no case matches \"kiln\"\n".to_string()));
    assert_eq!(
        show(&s, "2026-01"),
        (
            2,
            String::new(),
            "ea: \"2026-01\" matches 3 cases: 2026-01-05-pump-seal, 2026-01-12-press-drift, 2026-01-20-oven-ramp\n".to_string()
        )
    );
    assert_eq!(ea(&s.root, &["show"]).0, 2);
    // No name at all holds every case's name, and names none.
    assert_eq!(show(&s, " "), (2, String::new(), "ea: no case matches \" \"\n".to_string()));
}

#[test]
fn the_path_of_a_cases_folder_names_it() {
    // The repository's other tools take `cases/<id>`, so a path is taken by its last part.
    let s = copy_of("books");
    assert_eq!(shown(&s, "cases/2026-01-05-pump-seal"), PUMP);
    assert_eq!(shown(&s, "cases/2026-01-05-pump-seal/"), PUMP);
}

#[test]
fn a_file_that_does_not_read_stops_it() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS_CASE}/case.json"), "{\"id\": ");
    let (code, out, err) = show(&s, "pump");
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert!(out.contains(&format!("{PRESS_CASE}/case.json: file: not valid JSON")), "{out}");
    assert!(!out.contains("Pump seal"), "{out}");
}

#[test]
fn the_rules_a_case_extended_come_after_the_rules_it_added() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["rules_extended"] = json!(["name-the-unit", " ", "ask-before-test"]));
    let out = shown(&s, "pump");
    assert!(out.ends_with("\n\nRules added\n  count-first\n\nRules extended\n  name-the-unit, ask-before-test\n"), "{out}");
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["rules_extended"] = json!([" "]));
    assert!(!shown(&s, "pump").contains("Rules extended"));
}

#[test]
fn the_parts_a_case_names_are_shown_by_their_titles_under_its_machine() {
    let s = copy_of("books");
    put(&s.root, "lists/parts.json", r#"[{"id": "shaft-seal", "title": "Shaft seal", "machines": ["pump"]}]"#);
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["parts"] = json!(["shaft-seal", "not-listed"]));
    let out = shown(&s, "pump");
    assert!(
        out.contains("\n  machine       pump (Fluid machines): shaft seal\n  parts         Shaft seal, not-listed\n  goes wrong "),
        "{out}"
    );
    edit(&s.root, &format!("{PUMP_CASE}/tags.json"), |v| v["parts"] = json!([]));
    assert!(!shown(&s, "pump").contains("\n  parts "));
}
