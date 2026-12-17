//! Optional `cases/<id>/desk.json` and `decisions.json`: their form, their checks, and the desk
//! as it is shown.

mod common;
use common::{DESK_CASE as PUMP, Scratch, copy_of, ea, edit, problems_of_the_books, put, with_desk, with_desk_in_korean};
use serde_json::{Value, json};

const OVEN: &str = "cases/2026-01-20-oven-ramp";
const OK: &str = "books ok (2 done, 1 in progress)\n";
const FIRST_QUESTION: &str = "Six days look like the leaks, but nobody reported one. What should we do with them?";
const SECOND_QUESTION: &str = "A simple fixed alarm might do. Drag the line to where you would want to be called.";

type Edit = fn(&mut Value);

/// Each edit of the file, made on a copy of its own, gives exactly the lines beside it. A line
/// is given without the path of the file.
fn each_edit_gives(file: &str, prepare: fn(&Scratch), table: &[(&str, Edit, &[&str])]) {
    for (name, change, lines) in table {
        let s = copy_of("books");
        with_desk(&s);
        prepare(&s);
        edit(&s.root, &format!("{PUMP}/{file}"), change);
        let expected: Vec<String> = lines.iter().map(|line| format!("{PUMP}/{file}: {line}")).collect();
        assert_eq!(problems_of_the_books(&s.root), expected, "{name}");
    }
}

/// Two decisions made on the screen, then one taken back in the conversation.
fn decisions() -> Value {
    json!({"version": 1, "decisions": [
        {"at": "2026-12-17T09:30:00Z", "point": "similar-days", "choice": "ask", "say": FIRST_QUESTION,
         "title": "Ask the operator first", "via": "screen"},
        {"at": "2026-12-17T09:30:00Z", "point": "fixed-line", "choice": "test", "say": SECOND_QUESTION,
         "title": "Test this line on new data", "line": 0.33, "via": "screen"},
        {"at": "2026-12-18T01:05:00Z", "point": "fixed-line", "withdrawn": true, "via": "chat",
         "words": "drop my choice about the line for now"}
    ]})
}

fn with_decisions(s: &Scratch) {
    put(&s.root, &format!("{PUMP}/decisions.json"), &(serde_json::to_string_pretty(&decisions()).unwrap() + "\n"));
}

// ---- form ----

#[test]
fn a_case_with_a_desk_and_no_decisions_is_ok() {
    let s = copy_of("books");
    with_desk(&s);
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn a_case_with_a_desk_and_decisions_is_ok() {
    let s = copy_of("books");
    with_desk(&s);
    with_decisions(&s);
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn the_form_of_the_desk_is_checked() {
    each_edit_gives(
        "desk.json",
        |_| {},
        &[
            ("version", |v| v["version"] = json!(2), &["version: must be 1, found 2"]),
            ("unknown field", |v| v["note"] = json!("x"), &["note: unknown field"]),
            (
                "unknown field in a choice",
                |v| v["points"][0]["choices"][0]["because"] = json!("x"),
                &["points[0].choices[0].because: unknown field"],
            ),
            ("blank title", |v| v["title"] = json!(" "), &["title: is blank"]),
            ("no points", |v| v["points"] = json!([]), &["points: must hold 1 to 3 points, found 0"]),
            (
                "one choice",
                |v| v["points"][0]["choices"].as_array_mut().unwrap().truncate(1),
                &["points[0].choices: must hold 2 to 4 choices, found 1"],
            ),
            (
                "no pick",
                |v| {
                    v["points"][0]["choices"][0].as_object_mut().unwrap().remove("pick");
                    v["points"][1]["choices"][1]["pick"] = json!(true);
                },
                &["points[0].choices: needs exactly one pick, found 0", "points[1].choices: needs exactly one pick, found 2"],
            ),
            ("a point id twice", |v| v["points"][1]["id"] = json!("similar-days"), &["points[1].id: \"similar-days\" is used twice"]),
            (
                "a question twice",
                |v| v["points"][1]["say"] = v["points"][0]["say"].clone(),
                &["points[1].say: the question is asked twice"],
            ),
            (
                "a choice id twice",
                |v| v["points"][0]["choices"][1]["id"] = json!("ask"),
                &["points[0].choices[1].id: \"ask\" is used twice"],
            ),
            (
                "a choice title twice",
                |v| v["points"][0]["choices"][1]["title"] = json!("Ask the operator first"),
                &["points[0].choices[1].title: \"Ask the operator first\" is used twice"],
            ),
            (
                "a group twice",
                |v| v["chart"]["group"]["values"][1]["id"] = json!("other"),
                &["chart.group.values[2].id: \"other\" is used twice"],
            ),
            (
                "a line taken where there is none",
                |v| v["points"][0]["choices"][0]["takes_line"] = json!(true),
                &["points[0].choices[0].takes_line: the point has no line"],
            ),
            ("a line nobody takes", |v| v["points"][1]["choices"][0]["takes_line"] = json!(false), &["points[1].line: no choice takes it"]),
            (
                "a start outside the line",
                |v| v["points"][1]["line"]["start"] = json!(2),
                &["points[1].line: start must lie from min to max"],
            ),
            (
                "a line with no length",
                |v| v["points"][1]["line"] = json!({"start": 1, "min": 1, "max": 1}),
                &["points[1].line: min must be less than max"],
            ),
            (
                "five groups",
                |v| {
                    let values = v["chart"]["group"]["values"].as_array_mut().unwrap();
                    values.push(json!({"id": "d", "title": "D", "mark": "ring"}));
                    values.push(json!({"id": "e", "title": "E", "mark": "ring"}));
                },
                &["chart.group.values: must hold 1 to 4 groups, found 5", "chart.group.values[4].mark: \"ring\" is used twice"],
            ),
            (
                "a mark twice",
                |v| v["chart"]["group"]["values"][1]["mark"] = json!("dot"),
                &["chart.group.values[1].mark: \"dot\" is used twice"],
            ),
            (
                "an unknown mark",
                |v| v["chart"]["group"]["values"][0]["mark"] = json!("star"),
                &["chart.group.values[0].mark: must be one of dot, diamond, ring, faint; found \"star\""],
            ),
            (
                "a share over x",
                |v| v["chart"]["x"]["type"] = json!("share"),
                &["chart.x.type: must be one of date, number; found \"share\""],
            ),
            ("a date up y", |v| v["chart"]["y"]["type"] = json!("date"), &["chart.y.type: must be one of number, share; found \"date\""]),
            ("no source", |v| v["points"][0]["sources"] = json!([]), &["points[0].sources: is empty"]),
        ],
    );
}

#[test]
fn the_form_of_the_decisions_is_checked() {
    each_edit_gives(
        "decisions.json",
        with_decisions,
        &[
            ("version", |v| v["version"] = json!("1"), &["version: must be 1, found \"1\""]),
            ("unknown field", |v| v["decisions"][0]["by"] = json!("x"), &["decisions[0].by: unknown field"]),
            (
                "a time that is none",
                |v| v["decisions"][0]["at"] = json!("yesterday"),
                &["decisions[0].at: must be a time like 2026-12-17T09:30:00Z, found \"yesterday\""],
            ),
            (
                "times that go back",
                |v| v["decisions"][1]["at"] = json!("2026-12-17T09:29:59Z"),
                &["decisions[1].at: is earlier than the entry before it"],
            ),
            (
                "chat without words",
                |v| {
                    v["decisions"][2].as_object_mut().unwrap().remove("words");
                },
                &["decisions[2].words: missing, needed when via is chat"],
            ),
            ("withdraws and chooses", |v| v["decisions"][0]["withdrawn"] = json!(true), &["decisions[0]: withdraws and chooses at once"]),
            (
                "neither",
                |v| {
                    v["decisions"][2].as_object_mut().unwrap().remove("withdrawn");
                },
                &["decisions[2].choice: missing", "decisions[2].say: missing", "decisions[2].title: missing"],
            ),
        ],
    );
}

#[test]
fn the_desk_of_an_unfinished_case_is_not_opened() {
    let s = copy_of("books");
    put(&s.root, &format!("{OVEN}/desk.json"), "{");
    put(&s.root, &format!("{OVEN}/decisions.json"), "{");
    assert_eq!(ea(&s.root, &["check"]).1, OK);
}

// ---- the desk against its case, its chart file and its decisions ----

#[test]
fn a_desk_agrees_with_its_case() {
    each_edit_gives(
        "desk.json",
        |_| {},
        &[
            ("no such finding", |v| v["points"][0]["from"] = json!(["F9"]), &["points[0].from[0]: F9 is not a finding of this case"]),
            (
                "no such source",
                |v| v["points"][0]["sources"] = json!(["out/none.csv"]),
                &["points[0].sources[0]: no file out/none.csv in the case"],
            ),
            (
                "a source outside",
                |v| v["points"][0]["sources"] = json!(["/etc/hosts"]),
                &["points[0].sources[0]: must be a path inside the case"],
            ),
            ("a chart outside", |v| v["chart"]["file"] = json!("../x.csv"), &["chart.file: must be a path inside the case"]),
            ("no chart file", |v| v["chart"]["file"] = json!("out/none.csv"), &["chart.file: no file out/none.csv in the case"]),
            (
                "no such column",
                |v| v["chart"]["y"]["column"] = json!("load"),
                &["chart.y.column: \"load\" is not a column of out/desk-days.csv"],
            ),
            (
                "no such fact",
                |v| v["chart"]["facts"][0]["column"] = json!("memo"),
                &["chart.facts[0].column: \"memo\" is not a column of out/desk-days.csv"],
            ),
            (
                "show names no group",
                |v| v["points"][0]["choices"][1]["show"] = json!({"similar": "x"}),
                &["points[0].choices[1].show: \"x\" is not a group of the chart"],
            ),
        ],
    );
}

/// Puts `cell` in the third row under the header of the chart file, in the column at `column`.
fn with_cell(column: usize, cell: &str) -> Scratch {
    let s = copy_of("books");
    with_desk(&s);
    let rel = format!("{PUMP}/out/desk-days.csv");
    let text = std::fs::read_to_string(s.root.join(&rel)).unwrap();
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let mut cells: Vec<&str> = lines[3].split(',').collect();
    cells[column] = cell;
    lines[3] = cells.join(",");
    put(&s.root, &rel, &(lines.join("\n") + "\n"));
    s
}

#[test]
fn the_chart_file_holds_what_the_desk_says() {
    for (column, cell, line) in [
        (1, "", "row 3, under_load_share: is blank"),
        (1, "high", "row 3, under_load_share: must be a number, found \"high\""),
        (1, "NaN", "row 3, under_load_share: must be a number, found \"NaN\""),
        (1, "1.4", "row 3, under_load_share: must lie from 0 to 1, found 1.4"),
        (0, "2026-13-01", "row 3, day: must be a date YYYY-MM-DD, found \"2026-13-01\""),
        (2, "x", "row 3, kind: \"x\" is not a group of the chart"),
        (3, "a,b", "file: not valid CSV (row 3 has 5 cells, the header has 4)"),
    ] {
        let s = with_cell(column, cell);
        assert_eq!(problems_of_the_books(&s.root), [format!("{PUMP}/out/desk-days.csv: {line}")], "{cell:?}");
    }
}

#[test]
fn a_chart_file_has_1_to_2000_rows_and_at_most_200_kb() {
    let row = "2026-02-01,0.07,other,\n";
    for (body, line) in [
        (String::new(), "file: has no rows"),
        (row.repeat(2001), "file: has 2001 rows, at most 2000"),
        (format!("2026-02-01,0.07,other,{}\n", "x".repeat(205_000)), "file: is 201 KB, at most 200"),
    ] {
        let s = copy_of("books");
        with_desk(&s);
        put(&s.root, &format!("{PUMP}/out/desk-days.csv"), &format!("day,under_load_share,kind,note\n{body}"));
        assert_eq!(problems_of_the_books(&s.root), [format!("{PUMP}/out/desk-days.csv: {line}")]);
    }
    let s = copy_of("books");
    with_desk(&s);
    put(&s.root, &format!("{PUMP}/out/desk-days.csv"), &format!("day,under_load_share,kind,note\n{}", row.repeat(2000)));
    assert_eq!(ea(&s.root, &["check"]).1, OK);
}

#[test]
fn a_chart_file_may_start_with_a_byte_order_mark() {
    let s = copy_of("books");
    with_desk(&s);
    let rel = format!("{PUMP}/out/desk-days.csv");
    let text = std::fs::read_to_string(s.root.join(&rel)).unwrap();
    put(&s.root, &rel, &format!("\u{feff}{text}"));
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn a_question_decided_keeps_its_words() {
    each_edit_gives(
        "desk.json",
        with_decisions,
        &[(
            "the question changed",
            |v| v["points"][0]["say"] = json!("What about the six days?"),
            &["points[0].say: the question changed after it was decided; give the point a new id"],
        )],
    );
    // The line's decision was withdrawn, so its question may change.
    let s = copy_of("books");
    with_desk(&s);
    with_decisions(&s);
    edit(&s.root, &format!("{PUMP}/desk.json"), |v| v["points"][1]["say"] = json!("Where should the alarm sit?"));
    assert_eq!(ea(&s.root, &["check"]).1, OK);
}

#[test]
fn a_decision_stands_whatever_happens_to_the_desk() {
    let s = copy_of("books");
    with_desk(&s);
    with_decisions(&s);
    edit(&s.root, &format!("{PUMP}/decisions.json"), |v| v["decisions"].as_array_mut().unwrap().truncate(2));
    edit(&s.root, &format!("{PUMP}/desk.json"), |v| {
        v["points"][0]["choices"][0]["id"] = json!("ask-first"); // the choice is gone
        v["points"][1]["line"]["min"] = json!(0.35); // the line saved is now out of range
    });
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));

    edit(&s.root, &format!("{PUMP}/desk.json"), |v| v["points"][0]["id"] = json!("the-six-days"));
    let note = format!("note: {PUMP}/decisions.json: similar-days: decided, and no longer on the desk\n");
    assert_eq!(ea(&s.root, &["check"]), (0, note + OK, String::new()));
}

#[test]
fn decisions_without_a_desk_are_kept_and_noted() {
    let s = copy_of("books");
    with_decisions(&s);
    let note = format!("note: {PUMP}/decisions.json: similar-days: decided, and no longer on the desk\n");
    assert_eq!(ea(&s.root, &["check"]), (0, note + OK, String::new()));
}

// ---- the desk as it is shown ----

const DESK_TEXT: &str = "\
2026-01-05-pump-seal    2 open of 2    entries in decisions.json: 0
Does the pump leak before anyone reports it?

  chart         out/desk-days.csv: Each dot is one day: the share of time the pump ran under load.
  groups        Reported leak: 4; Looks similar, no report: 6; Other day: 30

similar-days    open
Six days look like the leaks, but nobody reported one. What should we do with them?
  ask    Ask the operator first (the pick)
         Nothing in the file can settle it.
  count  Count them as leaks
         Better score, but it rests on a guess.
  keep   Keep them as false alarms
         Safest score, but may hide real leaks.
  from F1; numbers from out/desk-days.csv

fixed-line    open
A simple fixed alarm might do. Drag the line to where you would want to be called.
  test  Test this line on new data (the pick; saved with the line)
        It was chosen on these days, so here it proves nothing.
  drop  Drop the idea
        The case stays as it is.
  the line goes from 10% to 100% and starts at 40%
  from F1; numbers from out/desk-days.csv
";

#[test]
fn ea_desk_shows_what_needs_a_person() {
    let s = copy_of("books");
    with_desk(&s);
    assert_eq!(ea(&s.root, &["desk", "pump-seal"]), (0, DESK_TEXT.to_string(), String::new()));
}

#[test]
fn ea_desk_shows_what_was_decided() {
    let s = copy_of("books");
    with_desk(&s);
    with_decisions(&s);
    edit(&s.root, &format!("{PUMP}/decisions.json"), |v| {
        let decisions = v["decisions"].as_array_mut().unwrap();
        decisions.pop();
        decisions.push(json!({"at": "2026-12-18T01:05:00Z", "point": "fixed-line", "choice": "drop", "say": SECOND_QUESTION,
            "title": "Drop the idea", "via": "chat", "words": "no, drop the line"}));
    });
    let (code, out, _) = ea(&s.root, &["desk", "pump"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("2026-01-05-pump-seal    0 open of 2    entries in decisions.json: 3\n"), "{out}");
    assert!(out.contains("\nsimilar-days    decided 2026-12-17: Ask the operator first\n"), "{out}");
    assert!(out.contains("\nfixed-line    decided 2026-12-18: Drop the idea; said in chat: \"no, drop the line\"\n"), "{out}");
}

#[test]
fn ea_desk_without_a_case_lists_the_cases_that_need_a_person() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["desk"]), (0, "no case needs you\n".to_string(), String::new()));
    with_desk(&s);
    let line = |open: &str| format!("2026-01-05-pump-seal  {open} open of 2  Does the pump leak before anyone reports it?\n");
    assert_eq!(ea(&s.root, &["desk"]).1, line("2"));
    with_decisions(&s);
    assert_eq!(ea(&s.root, &["desk"]).1, line("1"));
    edit(&s.root, &format!("{PUMP}/decisions.json"), |v| v["decisions"].as_array_mut().unwrap().truncate(2));
    assert_eq!(ea(&s.root, &["desk"]).1, "no case needs you\n");
}

#[test]
fn ea_desk_on_a_case_without_one_says_so() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["desk", "press-drift"]), (0, "nothing on this case needs you\n".to_string(), String::new()));
    assert_eq!(ea(&s.root, &["desk", "oven"]), ea(&s.root, &["show", "oven"]));
    assert_eq!(ea(&s.root, &["desk", "no-such"]).0, 2);
}

#[test]
fn ea_desk_stops_at_a_chart_file_that_does_not_read() {
    let s = with_cell(1, "high");
    let line = format!("{PUMP}/out/desk-days.csv: row 3, under_load_share: must be a number, found \"high\"\n");
    assert_eq!(ea(&s.root, &["desk", "pump"]), (1, line, String::new()));
}

fn json_of(s: &Scratch, args: &[&str]) -> Value {
    let (code, out, err) = ea(&s.root, args);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    serde_json::from_str(&out).unwrap()
}

#[test]
fn ea_desk_gives_the_desk_as_data() {
    let s = copy_of("books");
    with_desk(&s);
    with_decisions(&s);
    let mut data = json_of(&s, &["desk", "pump", "--json"]);
    assert!(data["read_at"].as_str().is_some_and(|at| at.len() == 20 && at.ends_with('Z')), "{data}");
    let rows = data["rows"].take();
    assert_eq!(rows.as_array().unwrap().len(), 40);
    assert_eq!(rows[0], json!(["2026-02-01", 0.07, "other", ""]));
    assert_eq!(rows[14], json!(["2026-02-15", 0.97, "leak", "seal changed, floor wet"]));
    let mut desk: Value = serde_json::from_str(&std::fs::read_to_string(s.root.join(PUMP).join("desk.json")).unwrap()).unwrap();
    desk.as_object_mut().unwrap().shift_remove("version");
    let expected = json!({
        "case": "2026-01-05-pump-seal",
        "case_title": "Pump 7: does a seal leak show in the motor current?",
        "read_at": data["read_at"],
        "seen": 3,
        "can_save": false,
        "file": format!("{PUMP}/decisions.json"),
        "desk": desk,
        "desk_ko": null,
        "columns": ["day", "under_load_share", "kind", "note"],
        "rows": null,
        "standing": [{"point": "similar-days", "choice": "ask", "say": FIRST_QUESTION, "title": "Ask the operator first",
                      "at": "2026-12-17T09:30:00Z", "via": "screen"}],
        "open": ["fixed-line"],
        "held": null,
        "root": null,
    });
    assert_eq!(data, expected);

    let list = json_of(&s, &["desk", "--json"]);
    let case = json!({"case": "2026-01-05-pump-seal", "title": "Does the pump leak before anyone reports it?", "title_ko": null, "open": 1, "points": 2});
    assert_eq!(list, json!({"read_at": list["read_at"], "can_save": false, "cases": [case], "held": null, "root": null}));

    let none = json_of(&s, &["desk", "press", "--json"]);
    assert_eq!((&none["case"], &none["desk"], &none["open"]), (&json!("2026-01-12-press-drift"), &json!(null), &json!([])));
}

#[test]
fn ea_show_prints_what_was_decided() {
    let s = copy_of("books");
    let before = ea(&s.root, &["show", "pump"]).1;
    with_desk(&s);
    assert_eq!(ea(&s.root, &["show", "pump"]).1, before, "a desk with no decision changes nothing");
    with_decisions(&s);
    edit(&s.root, &format!("{PUMP}/decisions.json"), |v| {
        v["decisions"][2] = json!({"at": "2026-12-18T01:05:00Z", "point": "fixed-line", "choice": "test", "say": SECOND_QUESTION,
            "title": "Test this line on new data", "line": 0.6, "via": "chat", "words": "put it at sixty"});
        v["decisions"][0]["point"] = json!("gone-from-the-desk");
    });
    let part = "\
Decided
  2026-12-17  Six days look like the leaks, but nobody reported one. What should we do with them?
              Ask the operator first
  2026-12-18  A simple fixed alarm might do. Drag the line to where you would want to be called.
              Test this line on new data, line 60%
              said in chat: \"put it at sixty\"
";
    let out = ea(&s.root, &["show", "pump"]).1;
    assert!(out.contains(part), "{out}");
    assert_eq!(out.replace(&format!("{part}\n"), ""), before, "nothing else changes");
}

// ---- in Korean too ----

/// The desk without its Korean.
fn without_korean(mut value: Value) -> Value {
    match &mut value {
        Value::Object(map) => {
            map.shift_remove("ko");
            map.values_mut().for_each(|inner| *inner = without_korean(inner.take()));
        }
        Value::Array(items) => items.iter_mut().for_each(|inner| *inner = without_korean(inner.take())),
        _ => {}
    }
    value
}

#[test]
fn a_desk_may_be_in_korean_too() {
    let s = copy_of("books");
    with_desk(&s);
    let (words, list) = (ea(&s.root, &["desk", "pump"]), ea(&s.root, &["desk"]));
    let english = json_of(&s, &["desk", "pump", "--json"]);
    with_desk_in_korean(&s);
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
    // The agent reads what it read before; only the page gets the Korean.
    assert_eq!((ea(&s.root, &["desk", "pump"]), ea(&s.root, &["desk"])), (words, list));
    let data = json_of(&s, &["desk", "pump", "--json"]);
    assert_eq!(data["desk"], english["desk"]);

    let (en, ko) = (&data["desk"], &data["desk_ko"]);
    assert_eq!(ko["title"], "누수 신고가 들어오기 전에 펌프가 먼저 새는가?");
    assert_eq!(ko["chart"]["y"], json!({"column": "under_load_share", "type": "share", "title": "부하 운전 시간"}));
    assert_eq!(ko["chart"]["group"]["values"][0], json!({"id": "leak", "title": "누수 신고", "mark": "dot"}));
    assert_eq!(ko["chart"]["facts"], json!([{"column": "note", "title": "작업자 메모"}]));
    assert_eq!(
        ko["points"][1]["choices"][0],
        json!({"id": "test", "title": "새 데이터로 이 선을 시험한다", "why": "이 날들을 보고 고른 선이라, 여기서는 아무것도 증명하지 못합니다.",
               "pick": true, "takes_line": true})
    );
    assert_eq!((&ko["points"][1]["line"], &ko["points"][0]["from"]), (&en["points"][1]["line"], &en["points"][0]["from"]));
    assert_eq!(json_of(&s, &["desk", "--json"])["cases"][0]["title_ko"], ko["title"]);

    let files = |name: &str| {
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
        serde_json::from_str::<Value>(&std::fs::read_to_string(at).unwrap()).unwrap()
    };
    assert_eq!(without_korean(files("desk-ko.json")), files("desk/desk.json"));
}

#[test]
fn a_desk_is_in_korean_whole_or_not_at_all() {
    const MISSING: &str = "missing: the desk has Korean elsewhere, and needs it everywhere";
    let missing = |field: &str| format!("{field}: {MISSING}");
    let one = |field: &str| vec![missing(field)];
    each_edit_gives_owned(&[
        ("title", |v| drop_ko(&mut *v), one("ko")),
        ("about", |v| drop_ko(&mut v["chart"]), one("chart.ko")),
        ("axis", |v| drop_ko(&mut v["chart"]["y"]), one("chart.y.ko")),
        ("group", |v| drop_ko(&mut v["chart"]["group"]["values"][1]), one("chart.group.values[1].ko")),
        ("fact", |v| drop_ko(&mut v["chart"]["facts"][0]), one("chart.facts[0].ko")),
        ("question", |v| drop_ko(&mut v["points"][1]), one("points[1].ko")),
        ("choice", |v| drop_ko(&mut v["points"][0]["choices"][2]), one("points[0].choices[2].ko")),
        ("blank", |v| v["points"][0]["ko"]["say"] = json!(" "), vec!["points[0].ko.say: is blank".to_string()]),
        (
            "one of two",
            |v| drop_key(&mut v["points"][0]["choices"][0]["ko"], "why"),
            vec!["points[0].choices[0].ko.why: missing".to_string()],
        ),
        ("unknown", |v| v["ko"]["about"] = json!("x"), vec!["ko.about: unknown field".to_string()]),
        (
            "no title to translate",
            |v| v["chart"]["x"]["ko"] = json!({"title": "날짜"}),
            vec!["chart.x.ko: there is no title to give in Korean".to_string()],
        ),
        ("not an object", |v| v["ko"] = json!("제목"), vec!["ko: must be an object, found \"제목\"".to_string()]),
        (
            "two answers alike",
            |v| v["points"][1]["choices"][1]["ko"]["title"] = v["points"][1]["choices"][0]["ko"]["title"].clone(),
            vec!["points[1].choices[1].ko.title: \"새 데이터로 이 선을 시험한다\" is used twice".to_string()],
        ),
        (
            "two questions alike",
            |v| v["points"][1]["ko"]["say"] = v["points"][0]["ko"]["say"].clone(),
            vec!["points[1].ko.say: the question is asked twice".to_string()],
        ),
        (
            "left in English",
            |v| v["points"][0]["ko"]["say"] = v["points"][0]["say"].clone(),
            vec!["points[0].ko.say: reads as a question in English does".to_string()],
        ),
        (
            "another question's English",
            |v| v["points"][0]["ko"]["say"] = v["points"][1]["say"].clone(),
            vec!["points[0].ko.say: reads as a question in English does".to_string()],
        ),
    ]);
}

fn drop_key(value: &mut Value, key: &str) {
    value.as_object_mut().unwrap().shift_remove(key).unwrap();
}

fn drop_ko(value: &mut Value) {
    drop_key(value, "ko");
}

/// As `each_edit_gives`, on the desk that is in Korean too.
fn each_edit_gives_owned(table: &[(&str, Edit, Vec<String>)]) {
    for (name, change, lines) in table {
        let s = copy_of("books");
        with_desk_in_korean(&s);
        edit(&s.root, &format!("{PUMP}/desk.json"), change);
        let expected: Vec<String> = lines.iter().map(|line| format!("{PUMP}/desk.json: {line}")).collect();
        assert_eq!(problems_of_the_books(&s.root), expected, "{name}");
    }
}

#[test]
fn a_question_decided_in_korean_keeps_its_words() {
    let s = copy_of("books");
    with_desk_in_korean(&s);
    let ko = |v: &Value| (v["points"][0]["ko"]["say"].clone(), v["points"][0]["choices"][0]["ko"]["title"].clone());
    let desk: Value = serde_json::from_str(&std::fs::read_to_string(s.root.join(PUMP).join("desk.json")).unwrap()).unwrap();
    let (say, title) = ko(&desk);
    let decided = json!({"version": 1, "decisions": [
        {"at": "2026-12-17T09:30:00Z", "point": "similar-days", "choice": "ask", "say": say, "title": title, "via": "screen"}]});
    put(&s.root, &format!("{PUMP}/decisions.json"), &decided.to_string());
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
    edit(&s.root, &format!("{PUMP}/desk.json"), |v| v["points"][0]["ko"]["say"] = json!("이 날들은?"));
    let line = format!("{PUMP}/desk.json: points[0].say: the question changed after it was decided; give the point a new id");
    assert_eq!(problems_of_the_books(&s.root), [line]);
}
