//! The signal dictionaries `datasets/NAME.signals.json`: read, and checked in form.

mod common;
use common::{Scratch, copy_of, ea, edit, problems_of_the_books, put, remove};
use serde_json::json;

const KINDS: [(&str, &str); 4] =
    [("pressure", "Pressure"), ("vibration", "Vibration"), ("current", "Current"), ("temperature", "Temperature")];

fn entry(column: &str, kind: &str) -> serde_json::Value {
    json!({"column": column, "means": "made up meaning", "kind": kind, "unit": "none", "rate": "1 Hz", "source": "made up guide"})
}

fn dictionary(s: &Scratch, name: &str, body: serde_json::Value) {
    put(&s.root, &format!("datasets/{name}.signals.json"), &(serde_json::to_string_pretty(&body).unwrap() + "\n"));
}

/// Gives the copy the list of signals, its declaration and three dictionaries.
fn with_signals(s: &Scratch) {
    let items: Vec<_> =
        KINDS.iter().map(|(id, title)| json!({"id": id, "title": title, "means": format!("made-up meaning of {id}")})).collect();
    put(&s.root, "lists/signals.json", &(serde_json::to_string_pretty(&items).unwrap() + "\n"));
    edit(&s.root, "ontology.json", |v| {
        v["lists"].as_array_mut().unwrap().push(json!({"name": "signals", "file": "lists/signals.json", "ids": "[].id"}));
        v["uses"].as_array_mut().unwrap().push(json!({"files": "datasets/*.signals.json", "field": "signals[].kind", "list": "signals"}));
    });
    dictionary(s, "pump-a", json!({"status": "draft", "signals": [entry("p_out", "pressure"), entry("v_x", "vibration")]}));
    dictionary(
        s,
        "press-a",
        json!({"status": "read", "read_on": "2026-01-20", "signals": [entry("p_in", "pressure"), entry("i_m", "current")]}),
    );
    dictionary(s, "oven-a", json!({"status": "draft", "signals": [entry("t_1", "temperature"), entry("p_1", "pressure")]}));
}

const OK: &str = "books ok (2 done, 1 in progress)\n";

#[test]
fn dictionaries_in_good_form_leave_the_books_ok() {
    let s = copy_of("books");
    with_signals(&s);
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn a_dictionary_is_not_a_record() {
    let s = copy_of("books");
    let before: Vec<_> = [&["counts"][..], &["counts", "--json"], &["records"]].iter().map(|a| ea(&s.root, a)).collect();
    with_signals(&s);
    let after: Vec<_> = [&["counts"][..], &["counts", "--json"], &["records"]].iter().map(|a| ea(&s.root, a)).collect();
    assert_eq!(before, after);
}

fn bad(name: &str, body: serde_json::Value) -> Vec<String> {
    let s = copy_of("books");
    with_signals(&s);
    dictionary(&s, name, body);
    problems_of_the_books(&s.root)
}

#[test]
fn each_rule_of_form_is_a_problem() {
    let f = "datasets/pump-a.signals.json";
    let e = || entry("c", "pressure");
    let with = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut v = entry("c", "pressure");
        change(&mut v);
        json!({"status": "draft", "signals": [v]})
    };
    let top = |status: serde_json::Value, extra: Option<(&str, &str)>| {
        let mut v = json!({"status": status, "signals": [e()]});
        if let Some((k, x)) = extra {
            v[k] = json!(x);
        }
        v
    };
    let cases: Vec<(serde_json::Value, String)> = vec![
        (top(json!("x"), None), format!("{f}: status: must be one of draft, read; found \"x\"")),
        (top(json!("read"), None), format!("{f}: read_on: missing")),
        (top(json!("draft"), Some(("read_on", "2026-01-20"))), format!("{f}: read_on: only with status read")),
        (top(json!("read"), Some(("read_on", "x"))), format!("{f}: read_on: must be a date YYYY-MM-DD, found \"x\"")),
        (top(json!("read"), Some(("read_on", "2026-13-01"))), format!("{f}: read_on: must be a date YYYY-MM-DD, found \"2026-13-01\"")),
        (json!({"status": "draft", "signals": []}), format!("{f}: signals: is empty")),
        (with(&|v| v["means"] = json!("  ")), format!("{f}: signals[0].means: is blank")),
        (with(&|v| v["unit"] = json!(3)), format!("{f}: signals[0].unit: must be text, found 3")),
        (
            with(&|v| {
                v.as_object_mut().unwrap().remove("rate");
            }),
            format!("{f}: signals[0].rate: missing"),
        ),
        (with(&|v| v["extra"] = json!(1)), format!("{f}: signals[0].extra: unknown field")),
        (with(&|v| v["count"] = json!(1)), format!("{f}: signals[0].count: must be a whole number of 2 or more, found 1")),
        (json!({"status": "draft", "signals": [e(), e()]}), format!("{f}: signals[1].column: \"c\" is already used")),
        (
            json!({"status": "draft", "signals": [{"file": "f", "column": "c", "means": "m", "kind": "pressure", "unit": "u", "rate": "r", "source": "s"},
                {"file": "f", "column": "c", "means": "m", "kind": "pressure", "unit": "u", "rate": "r", "source": "s"}]}),
            format!("{f}: signals[1].column: \"c\" in \"f\" is already used"),
        ),
    ];
    for (body, line) in cases {
        assert_eq!(bad("pump-a", body.clone()), vec![line], "{body}");
    }
}

#[test]
fn the_same_column_in_two_files_is_not_a_repeat() {
    let s = copy_of("books");
    with_signals(&s);
    let mut a = entry("c", "pressure");
    a["file"] = json!("f1");
    let mut b = entry("c", "pressure");
    b["file"] = json!("f2");
    dictionary(&s, "pump-a", json!({"status": "draft", "signals": [a, b, entry("c", "current")]}));
    assert_eq!(ea(&s.root, &["check"]).0, 0);
}

#[test]
fn a_dictionary_of_an_unread_record_is_checked() {
    let s = copy_of("books");
    with_signals(&s);
    dictionary(&s, "spare", json!({"status": "draft", "signals": []}));
    assert_eq!(problems_of_the_books(&s.root), vec!["datasets/spare.signals.json: signals: is empty".to_string()]);
}

#[test]
fn a_dictionary_without_its_record_is_a_problem() {
    let s = copy_of("books");
    with_signals(&s);
    dictionary(&s, "ghost", json!({"status": "draft", "signals": [entry("c", "pressure")]}));
    assert_eq!(problems_of_the_books(&s.root), vec!["datasets/ghost.signals.json: file: no record datasets/ghost.json".to_string()]);
}

#[test]
fn dictionaries_need_the_list_of_signals() {
    let s = copy_of("books");
    with_signals(&s);
    remove(&s.root, "lists/signals.json");
    let lines = problems_of_the_books(&s.root);
    assert!(lines.contains(&"lists/signals.json: file: missing".to_string()), "{lines:?}");
    assert_eq!(lines.iter().filter(|l| l.contains("signals.json: file: missing")).count(), 1, "{lines:?}");

    let s = copy_of("books");
    with_signals(&s);
    remove(&s.root, "lists");
    remove(&s.root, "ontology.json");
    let lines = problems_of_the_books(&s.root);
    assert!(lines.contains(&"lists/signals.json: file: missing".to_string()), "{lines:?}");
}

#[test]
fn the_list_of_signals_is_read_when_it_is_there() {
    let s = copy_of("books");
    with_signals(&s);
    for name in ["pump-a", "press-a", "oven-a"] {
        remove(&s.root, &format!("datasets/{name}.signals.json"));
    }
    edit(&s.root, "lists/signals.json", |v| v[0]["colour"] = json!("red"));
    assert_eq!(problems_of_the_books(&s.root), vec!["lists/signals.json: [0].colour: unknown field".to_string()]);
}

#[test]
fn a_faulty_dictionary_stops_the_look_ups() {
    let s = copy_of("books");
    with_signals(&s);
    dictionary(&s, "pump-a", json!({"status": "x", "signals": [entry("c", "pressure")]}));
    let (code, out, err) = ea(&s.root, &["like", "--machine", "pump"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(format!("{out}{err}").contains("datasets/pump-a.signals.json: status: must be one of draft, read; found \"x\""), "{out}{err}");
}

const W3: &str = "ontology.json: uses: none checks the kinds of datasets/*.signals.json against lists/signals.json";

#[test]
fn a_kind_off_the_list_is_found_through_the_declaration() {
    let s = copy_of("books");
    with_signals(&s);
    dictionary(&s, "pump-a", json!({"status": "draft", "signals": [entry("c", "pressure"), entry("d", "zz")]}));
    assert_eq!(
        problems_of_the_books(&s.root),
        vec!["datasets/pump-a.signals.json: signals[1].kind: \"zz\" is not on lists/signals.json".to_string()]
    );
}

#[test]
fn a_faulty_dictionary_is_not_judged_for_kinds() {
    let s = copy_of("books");
    with_signals(&s);
    dictionary(&s, "pump-a", json!({"status": "draft", "signals": []}));
    assert_eq!(problems_of_the_books(&s.root), vec!["datasets/pump-a.signals.json: signals: is empty".to_string()]);
    dictionary(&s, "pump-a", json!({"status": "draft", "signals": [entry("c", "zz"), entry("c", "pressure")]}));
    let lines = problems_of_the_books(&s.root);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("is already used"), "{lines:?}");
}

#[test]
fn without_the_declared_use_the_kinds_are_not_lost() {
    let s = copy_of("books");
    with_signals(&s);
    edit(&s.root, "ontology.json", |v| {
        v["uses"].as_array_mut().unwrap().retain(|u| u["files"] != "datasets/*.signals.json");
    });
    assert_eq!(problems_of_the_books(&s.root), vec![W3.to_string()]);

    let s = copy_of("books");
    with_signals(&s);
    edit(&s.root, "ontology.json", |v| {
        for u in v["uses"].as_array_mut().unwrap() {
            if u["files"] == "datasets/*.signals.json" {
                u["field"] = json!("signal[].kind");
            }
        }
    });
    assert!(problems_of_the_books(&s.root).contains(&W3.to_string()));
}

#[test]
fn the_guard_is_silent_without_dictionaries() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
    edit(&s.root, "ontology.json", |v| {
        v["uses"].as_array_mut().unwrap().retain(|u| u["files"] != "datasets/*.signals.json");
    });
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

// The band of like signals in `ea like --record`.

const LIKE_OVEN_A: &str = "\
Like data: oven-a has one-unit, normal-period, slow

  2 shared  2026-01-05-pump-seal    Pump seal
      one-unit, normal-period
  2 shared  2026-01-12-press-drift  Press drift
      one-unit, slow
  (ea show CASE gives a case's verdicts, what review caught and the rules it added)
";

fn like(s: &Scratch, more: &[&str]) -> (i32, String, String) {
    let mut args = vec!["like"];
    args.extend_from_slice(more);
    ea(&s.root, &args)
}

fn well(out: String) -> (i32, String, String) {
    (0, out, String::new())
}

#[test]
fn like_signals_name_the_shared_kinds() {
    let s = copy_of("books");
    with_signals(&s);
    let band = "\
Like signals: oven-a carries Temperature, Pressure

  1 shared  2026-01-05-pump-seal    Pump seal
      Pressure; methods: own-baseline (against the first week)
  1 shared  2026-01-12-press-drift  Press drift
      Pressure; methods: change-points
  (2 of the 3 dictionaries read here are drafts)
";
    assert_eq!(like(&s, &["--record", "oven-a"]), well(format!("{LIKE_OVEN_A}\n{band}")));
}

#[test]
fn a_record_without_a_dictionary_says_so() {
    let s = copy_of("books");
    with_signals(&s);
    remove(&s.root, "datasets/oven-a.signals.json");
    let band = "Like signals: no datasets/oven-a.signals.json yet\n";
    assert_eq!(like(&s, &["--record", "oven-a"]), well(format!("{LIKE_OVEN_A}\n{band}")));
}

#[test]
fn no_dictionaries_no_band() {
    let s = copy_of("books");
    assert_eq!(like(&s, &["--record", "oven-a"]), well(LIKE_OVEN_A.to_string()));
}

#[test]
fn no_closed_case_has_a_dictionary() {
    let s = copy_of("books");
    with_signals(&s);
    remove(&s.root, "datasets/pump-a.signals.json");
    remove(&s.root, "datasets/press-a.signals.json");
    let band = "Like signals: oven-a carries Temperature, Pressure\n\n  no closed case's record has a signal dictionary yet\n";
    assert_eq!(like(&s, &["--record", "oven-a"]), well(format!("{LIKE_OVEN_A}\n{band}")));
}

#[test]
fn no_case_shares_a_kind() {
    let s = copy_of("books");
    with_signals(&s);
    dictionary(&s, "pump-a", json!({"status": "draft", "signals": [entry("v_x", "vibration")]}));
    dictionary(&s, "press-a", json!({"status": "draft", "signals": [entry("i_m", "current")]}));
    let band = "Like signals: oven-a carries Temperature, Pressure\n\n  no closed case shares a kind of signal\n";
    assert_eq!(like(&s, &["--record", "oven-a"]), well(format!("{LIKE_OVEN_A}\n{band}")));
}

/// Five closed cases that carry Pressure and Temperature, each with a dictionary of its own;
/// the first two are drafts.
fn five_near(s: &Scratch) {
    for (day, letter) in [(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e")] {
        let id = format!("2026-02-{day:02}-{letter}");
        let record = format!("data-{letter}");
        put(&s.root, &format!("datasets/{record}.json"), &json!({"name": record, "shape": ["one-unit"]}).to_string());
        let case = json!({
            "id": id, "title": format!("Case {letter}, made up"), "question": 2, "status": "done", "dataset": record,
            "hypotheses": [], "tests": [], "verdicts": [], "findings": []
        });
        put(&s.root, &format!("cases/{id}/case.json"), &case.to_string());
        let tags = json!({
            "short": format!("Case {letter}"), "data": "made up", "questions": [2], "machine": "pump", "part": "seal",
            "goes_wrong": ["leak"], "faults_from": ["in-service"], "hold_back": ["by-time"], "methods": [], "method_notes": {},
            "hypotheses": {}, "review": [], "rules_added": []
        });
        put(&s.root, &format!("cases/{id}/tags.json"), &tags.to_string());
        let signals = json!([entry("p", "pressure"), entry("t", "temperature")]);
        let body = if day <= 2 {
            json!({"status": "draft", "signals": signals})
        } else {
            json!({"status": "read", "read_on": "2026-02-10", "signals": signals})
        };
        dictionary(s, &record, body);
    }
}

const FIVE_ROWS: &str = "  2 shared  2026-02-01-a  Case a
      Temperature, Pressure
  2 shared  2026-02-02-b  Case b
      Temperature, Pressure
  2 shared  2026-02-03-c  Case c
      Temperature, Pressure
  2 shared  2026-02-04-d  Case d
      Temperature, Pressure
  2 shared  2026-02-05-e  Case e
      Temperature, Pressure
";

#[test]
fn only_the_five_nearest_kinds_and_their_ties() {
    let s = copy_of("books");
    with_signals(&s);
    five_near(&s);
    let out = like(&s, &["--record", "oven-a"]);
    let band = format!(
        "Like signals: oven-a carries Temperature, Pressure\n\n{FIVE_ROWS}  (2 more share fewer kinds; --all lists them)\n  (3 of the 6 dictionaries read here are drafts)\n"
    );
    assert!(out.1.ends_with(&format!("\n{band}")), "{}", out.1);
}

#[test]
fn all_lists_every_case_that_shares_a_kind() {
    let s = copy_of("books");
    with_signals(&s);
    five_near(&s);
    let out = like(&s, &["--record", "oven-a", "--all"]);
    let band = "\
Like signals: oven-a carries Temperature, Pressure

  2 shared  2026-02-01-a            Case a
      Temperature, Pressure
  2 shared  2026-02-02-b            Case b
      Temperature, Pressure
  2 shared  2026-02-03-c            Case c
      Temperature, Pressure
  2 shared  2026-02-04-d            Case d
      Temperature, Pressure
  2 shared  2026-02-05-e            Case e
      Temperature, Pressure
  1 shared  2026-01-05-pump-seal    Pump seal
      Pressure; methods: own-baseline (against the first week)
  1 shared  2026-01-12-press-drift  Press drift
      Pressure; methods: change-points
  (4 of the 8 dictionaries read here are drafts)
";
    assert!(out.1.ends_with(&format!("\n{band}")), "{}", out.1);
}

#[test]
fn one_more_shares_fewer_kinds() {
    let s = copy_of("books");
    with_signals(&s);
    five_near(&s);
    remove(&s.root, "datasets/press-a.signals.json");
    let out = like(&s, &["--record", "oven-a"]);
    assert!(out.1.contains("  (1 more shares fewer kinds; --all lists it)\n"), "{}", out.1);
}

// The fix wave after the whole-branch review.

#[test]
fn a_use_with_a_condition_does_not_cover_the_kinds() {
    let s = copy_of("books");
    with_signals(&s);
    edit(&s.root, "ontology.json", |v| {
        for u in v["uses"].as_array_mut().unwrap() {
            if u["files"] == "datasets/*.signals.json" {
                u["when"] = json!({"field": "status", "equals": "read"});
            }
        }
    });
    dictionary(&s, "pump-a", json!({"status": "draft", "signals": [entry("c", "zz")]}));
    assert_eq!(problems_of_the_books(&s.root), vec![W3.to_string()]);
}

#[test]
fn a_use_pointed_at_another_list_does_not_cover_the_kinds() {
    let s = copy_of("books");
    with_signals(&s);
    edit(&s.root, "ontology.json", |v| {
        for u in v["uses"].as_array_mut().unwrap() {
            if u["files"] == "datasets/*.signals.json" {
                u["list"] = json!("goes-wrong");
            }
        }
    });
    assert!(problems_of_the_books(&s.root).contains(&W3.to_string()));
}

#[test]
fn a_blank_title_does_not_take_a_blank_value() {
    let s = copy_of("books");
    edit(&s.root, "lists/equipment.json", |v| v[1]["machines"][0]["title"] = json!(""));
    let w14 = "ea: --machine: \"VALUE\" is not on lists/equipment.json, and no id or title there has these words\n";
    for value in ["", "  "] {
        let line = w14.replace("VALUE", value);
        assert_eq!(like(&s, &["--machine", value]), (2, String::new(), line.clone()));
        assert_eq!(ea(&s.root, &["cases", "--machine", value]), (2, String::new(), line));
    }
}

#[test]
fn an_id_typed_in_other_capitals_or_spaces_is_taken() {
    let s = copy_of("books");
    let exact = ea(&s.root, &["cases", "--method", "own-baseline"]);
    assert_eq!(exact.2, "");
    for value in ["Own-Baseline", "own-baseline "] {
        let (code, out, err) = ea(&s.root, &["cases", "--method", value]);
        assert_eq!((code, out), (exact.0, exact.1.clone()));
        assert_eq!(err, format!("ea: --method: {value:?} taken as own-baseline\n"));
    }
}

#[test]
fn a_refusal_names_the_first_five_items_in_list_order() {
    let s = copy_of("books");
    let items: Vec<_> = (1..=7).map(|n| json!({"id": format!("item-{n}"), "title": format!("Item {n}"), "means": "made up"})).collect();
    put(&s.root, "lists/goes-wrong.json", &serde_json::to_string(&items).unwrap());
    assert_eq!(
        like(&s, &["--fails", "item"]),
        (
            2,
            String::new(),
            "ea: --fails: \"item\" is not on lists/goes-wrong.json; it may be one of: item-1 (Item 1), item-2 (Item 2), item-3 (Item 3), item-4 (Item 4), item-5 (Item 5)\n"
                .to_string()
        )
    );
}

#[test]
fn a_blank_file_is_one_mistake_not_two() {
    let mut a = entry("c", "pressure");
    a["file"] = json!("");
    let lines = bad("pump-a", json!({"status": "draft", "signals": [a, entry("c", "current")]}));
    assert_eq!(lines, vec!["datasets/pump-a.signals.json: signals[0].file: is blank".to_string()]);
}

#[test]
fn a_single_draft_dictionary_read_says_so_in_the_singular() {
    let s = copy_of("books");
    with_signals(&s);
    remove(&s.root, "datasets/press-a.signals.json");
    let (code, out, _) = like(&s, &["--record", "pump-a"]);
    assert_eq!(code, 0);
    assert!(out.ends_with("  (the dictionary read here is a draft)\n"), "{out}");
}

#[test]
fn a_case_carries_the_union_of_its_records_kinds_each_once() {
    let s = copy_of("books");
    with_signals(&s);
    put(&s.root, "cases/2026-01-12-press-drift/reads.json", r#"{"datasets": ["press-a", "press-b"]}"#);
    dictionary(
        &s,
        "press-b",
        json!({"status": "read", "read_on": "2026-01-20", "signals": [entry("p2", "pressure"), entry("v2", "vibration")]}),
    );
    dictionary(
        &s,
        "oven-a",
        json!({"status": "draft", "signals": [entry("t_1", "temperature"), entry("p_1", "pressure"), entry("v_1", "vibration"), entry("i_1", "current")]}),
    );
    let (code, out, err) = like(&s, &["--record", "oven-a"]);
    assert_eq!((code, err.as_str()), (0, ""));
    let row = "  3 shared  2026-01-12-press-drift  Press drift\n      Pressure, Vibration, Current; methods: change-points\n";
    assert!(out.contains(row), "{out}");
}
