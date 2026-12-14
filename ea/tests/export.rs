//! `ea export`: the publishable catalog, written into `export/` as six JSON files. A case is
//! exported only when every record it reads is in the books and its `publish` decision is `yes`;
//! a record is exported only when an exported case reads it, and its `read_by` names only
//! exported cases. A case in progress is never exported. Lists are exported for coverage and
//! navigation, and rules carry only ids touched by exported cases.

mod common;
use common::*;
use serde_json::{Value, json};

const PUMP_ID: &str = "2026-01-05-pump-seal";
const PRESS_ID: &str = "2026-01-12-press-drift";
const PUMP: &str = "cases/2026-01-05-pump-seal";
const PRESS: &str = "cases/2026-01-12-press-drift";

/// Runs `ea export` on the copy and returns all three: exit code, standard output, standard error.
fn export(s: &Scratch) -> (i32, String, String) {
    ea(&s.root, &["export"])
}

/// Runs `ea` with the arguments given, expects it to go well, and returns its output read as JSON.
fn as_json(s: &Scratch, args: &[&str]) -> Value {
    let (code, out, err) = ea(&s.root, args);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// Reads a JSON file under the copy and returns it parsed.
fn read_json(root: &std::path::Path, rel: &str) -> Value {
    let text = std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// What a run of `ea export` on the default fixture prints.
const DEFAULT_OUT: &str = "\
wrote export/cases.json
wrote export/records.json
wrote export/methods.json
wrote export/hypotheses.json
wrote export/lists.json
wrote export/rules.json
exported 1 case (1 left out), 1 record, 3 methods, 2 hypotheses, 1 rule
";

#[test]
fn the_default_books_export_the_pump_case_alone() {
    let s = copy_of("books");
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(out, DEFAULT_OUT);
    no_path_in(&(out.clone() + &err), &[&s.root]);

    assert_eq!(
        read_json(&s.root, "export/cases.json"),
        json!([{
            "id": PUMP_ID,
            "short": "Pump seal",
            "title": "Pump 7: does a seal leak show in the motor current?",
            "status": "done",
            "questions": [2],
            "machine": "pump",
            "group": "fluid-machines",
            "part": "shaft seal",
            "parts": [],
            "goes_wrong": ["leak"],
            "faults_from": ["in-service"],
            "hold_back": ["by-time"],
            "methods": ["own-baseline"],
            "records": ["pump-a"],
            "hypotheses": 2,
            "supported": 1,
            "rejected": 0,
            "cannot_tell": 1
        }])
    );

    assert_eq!(
        read_json(&s.root, "export/records.json"),
        json!([{
            "name": "pump-a",
            "read_by": [PUMP_ID],
            "shape": ["one-unit", "normal-period"],
            "access": "open",
            "licence": "CC-BY-4.0",
            "publish": "yes"
        }])
    );

    let methods = read_json(&s.root, "export/methods.json");
    assert_eq!(methods.as_array().unwrap().len(), 3);
    assert_eq!(
        methods[0],
        json!({
            "id": "own-baseline",
            "title": "the machine against its own baseline",
            "when": "there is a period known to be normal, or states that are set",
            "questions": [2, 5],
            "needs": [["normal-period", "set-states"]],
            "cases": [{"id": PUMP_ID, "short": "Pump seal", "note": "against the first week"}]
        })
    );
    // The press case is left out, so its method has no cases, and never names the press.
    assert_eq!(methods[1]["id"], json!("change-points"));
    assert_eq!(methods[1]["cases"], json!([]));
    assert_eq!(methods[2]["id"], json!("peer-compare"));
    assert_eq!(methods[2]["cases"], json!([]));

    assert_eq!(
        read_json(&s.root, "export/hypotheses.json"),
        json!([
            {
                "case": PUMP_ID, "id": "H1", "kind": "shows", "verdict": "supported",
                "statement": "The current rises before a seal change.", "deciding_text": "a rise of 0.9 A"
            },
            {
                "case": PUMP_ID, "id": "H2", "kind": "beats", "verdict": "cannot_tell",
                "statement": "The rise gives more notice than the fixed alarm limit.",
                "deciding_text": "3 seal changes, too few to compare"
            }
        ])
    );

    assert_eq!(
        read_json(&s.root, "export/lists.json"),
        json!({
            "equipment": [
                {
                    "id": "fluid-machines",
                    "title": "Fluid machines",
                    "does": "move a liquid or a gas",
                    "machines": [
                        {"id": "pump", "title": "pump"},
                        {"id": "compressor", "title": "compressor"}
                    ]
                },
                {
                    "id": "forming-machines",
                    "title": "Forming machines",
                    "does": "press a part into shape",
                    "machines": [{"id": "press", "title": "press"}]
                }
            ],
            "hypothesis_kinds": [
                {"id": "shows", "title": "it shows", "means": "a thing can be seen in the data"},
                {"id": "beats", "title": "A beats B", "means": "one way does better than another"},
                {"id": "changed", "title": "it changed", "means": "a level or a rate is not what it was"}
            ],
            "parts": [],
            "goes_wrong": [
                {"id": "leak", "title": "leak", "means": "the fluid gets out where it should not"},
                {"id": "drift", "title": "drift", "means": "a level moves slowly away from where it was"}
            ],
            "faults_from": [
                {"id": "in-service", "title": "in service", "means": "the faults happened while the machine did its work"},
                {"id": "none", "title": "none", "means": "the data holds no fault"}
            ],
            "hold_back": [
                {"id": "by-time", "title": "by time", "means": "the later part was set aside"},
                {"id": "none", "title": "none", "means": "nothing could be set aside"}
            ]
        })
    );

    assert_eq!(
        read_json(&s.root, "export/rules.json"),
        json!([
            {
                "id": "count-first",
                "added_by": [PUMP_ID],
                "extended_by": []
            }
        ])
    );
}

#[test]
fn a_case_reading_one_undecided_record_is_never_exported() {
    let s = copy_of("books");
    put(&s.root, &format!("{PUMP}/reads.json"), "{\"datasets\": [\"pump-a\", \"press-a\"]}");
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.ends_with("exported no case (2 left out), no record, 3 methods, no hypothesis, no rule\n"), "{out}");
    assert_eq!(read_json(&s.root, "export/cases.json"), json!([]));
    assert_eq!(read_json(&s.root, "export/records.json"), json!([]));
    assert_eq!(read_json(&s.root, "export/hypotheses.json"), json!([]));
    assert_eq!(read_json(&s.root, "export/rules.json"), json!([]));
    let methods = read_json(&s.root, "export/methods.json");
    for method in methods.as_array().unwrap() {
        assert_eq!(method["cases"], json!([]), "{method}");
    }
}

#[test]
fn a_shared_record_names_only_the_exported_cases() {
    let s = copy_of("books");
    // The press now also reads pump-a, but stays out because it still reads the undecided press-a.
    put(&s.root, &format!("{PRESS}/reads.json"), "{\"datasets\": [\"pump-a\", \"press-a\"]}");
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.ends_with("exported 1 case (1 left out), 1 record, 3 methods, 2 hypotheses, 1 rule\n"), "{out}");
    let cases = read_json(&s.root, "export/cases.json");
    let ids: Vec<&str> = cases.as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [PUMP_ID]);
    // pump-a is read by both, but `read_by` leaks nothing of the press case.
    let records = read_json(&s.root, "export/records.json");
    assert_eq!(records[0]["name"], json!("pump-a"));
    assert_eq!(records[0]["read_by"], json!([PUMP_ID]));
    assert!(!records[0]["read_by"].as_array().unwrap().iter().any(|id| id == PRESS_ID), "{records}");
}

#[test]
fn when_everything_is_publishable_nothing_is_left_out() {
    let s = copy_of("books");
    edit(&s.root, "datasets/press-a.json", |v| v["publish"] = json!({"decision": "yes", "date": "2026-01-13"}));
    edit(&s.root, "datasets/press-b.json", |v| v["publish"] = json!({"decision": "yes", "date": "2026-01-13"}));
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.ends_with("exported 2 cases, 3 records, 3 methods, 5 hypotheses, 1 rule\n"), "{out}");
    assert!(!out.contains("left out"), "{out}");
    let cases = read_json(&s.root, "export/cases.json");
    let ids: Vec<&str> = cases.as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [PUMP_ID, PRESS_ID]);
    let records = read_json(&s.root, "export/records.json");
    let names: Vec<&str> = records.as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["press-a", "press-b", "pump-a"]);
}

#[test]
fn parts_list_is_exported_when_present() {
    let s = copy_of("books");
    put(
        &s.root,
        "lists/parts.json",
        r#"[
  {"id": "shaft-seal", "title": "shaft seal", "machines": ["pump"]},
  {"id": "ram", "title": "ram", "machines": ["press"]}
]
"#,
    );
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let lists = read_json(&s.root, "export/lists.json");
    assert_eq!(
        lists["parts"],
        json!([
            {"id": "shaft-seal", "title": "shaft seal", "machines": ["pump"]},
            {"id": "ram", "title": "ram", "machines": ["press"]}
        ])
    );
}

#[test]
fn rules_leak_nothing_from_left_out_cases() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS}/tags.json"), |v| {
        v["rules_added"] = json!([" press-only-rule ", " ", "press-only-rule"]);
        v["rules_extended"] = json!(["count-first", "count-first"]);
    });

    // While the press case is left out, its own rule is hidden and count-first.extended_by stays empty.
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.ends_with("exported 1 case (1 left out), 1 record, 3 methods, 2 hypotheses, 1 rule\n"), "{out}");
    assert_eq!(
        read_json(&s.root, "export/rules.json"),
        json!([
            {"id": "count-first", "added_by": [PUMP_ID], "extended_by": []}
        ])
    );

    // Once press-a and press-b are publish: yes, both rules export cleanly and deduplicated, sorted by id.
    edit(&s.root, "datasets/press-a.json", |v| v["publish"] = json!({"decision": "yes", "date": "2026-01-13"}));
    edit(&s.root, "datasets/press-b.json", |v| v["publish"] = json!({"decision": "yes", "date": "2026-01-13"}));
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.ends_with("exported 2 cases, 3 records, 3 methods, 5 hypotheses, 2 rules\n"), "{out}");
    assert_eq!(
        read_json(&s.root, "export/rules.json"),
        json!([
            {"id": "count-first", "added_by": [PUMP_ID], "extended_by": [PRESS_ID]},
            {"id": "press-only-rule", "added_by": [PRESS_ID], "extended_by": []}
        ])
    );
}

#[test]
fn a_repository_without_lists_writes_an_empty_methods_file() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.ends_with("exported 1 case (1 left out), 1 record, no method, 2 hypotheses, 1 rule\n"), "{out}");
    assert_eq!(std::fs::read_to_string(s.root.join("export/methods.json")).unwrap(), "[]\n");
    assert_eq!(
        read_json(&s.root, "export/lists.json"),
        json!({
            "equipment": [],
            "hypothesis_kinds": [],
            "parts": [],
            "goes_wrong": [],
            "faults_from": [],
            "hold_back": []
        })
    );
    assert_eq!(read_json(&s.root, "export/cases.json").as_array().unwrap().len(), 1);
    assert_eq!(read_json(&s.root, "export/records.json").as_array().unwrap().len(), 1);
    assert_eq!(read_json(&s.root, "export/hypotheses.json").as_array().unwrap().len(), 2);
    assert_eq!(read_json(&s.root, "export/rules.json").as_array().unwrap().len(), 1);
}

#[test]
fn a_malformed_book_stops_before_the_export_folder_is_made() {
    let s = copy_of("books");
    put(&s.root, &format!("{PUMP}/case.json"), "{\"id\": ");
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert!(out.contains(&format!("{PUMP}/case.json: file: not valid JSON")), "{out}");
    assert!(!s.root.join("export").exists());
}

#[test]
fn the_exported_files_match_the_listings() {
    let s = copy_of("books");
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");

    let cases = as_json(&s, &["cases", "--json"]);
    for entry in read_json(&s.root, "export/cases.json").as_array().unwrap() {
        let id = entry["id"].as_str().unwrap();
        let listed = cases.as_array().unwrap().iter().find(|e| e["id"] == id).unwrap_or_else(|| panic!("{id}: {cases}"));
        assert_eq!(entry, listed);
    }

    let hypotheses = as_json(&s, &["hypotheses", "--json"]);
    for entry in read_json(&s.root, "export/hypotheses.json").as_array().unwrap() {
        let case = entry["case"].as_str().unwrap();
        let id = entry["id"].as_str().unwrap();
        let listed = hypotheses
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["case"] == case && e["id"] == id)
            .unwrap_or_else(|| panic!("{case} {id}: {hypotheses}"));
        assert_eq!(entry, listed);
    }

    let records = as_json(&s, &["records", "--json"]);
    for entry in read_json(&s.root, "export/records.json").as_array().unwrap() {
        let name = entry["name"].as_str().unwrap();
        let listed = records.as_array().unwrap().iter().find(|e| e["name"] == name).unwrap_or_else(|| panic!("{name}: {records}"));
        assert_eq!(entry, listed);
    }

    let methods = as_json(&s, &["methods", "--json"]);
    for entry in read_json(&s.root, "export/methods.json").as_array().unwrap() {
        let id = entry["id"].as_str().unwrap();
        let listed = methods.as_array().unwrap().iter().find(|e| e["id"] == id).unwrap_or_else(|| panic!("{id}: {methods}"));
        // The method's own fields are the same; its cases are only the exported ones.
        for key in ["id", "title", "when", "questions", "needs"] {
            assert_eq!(entry[key], listed[key], "{id}.{key}");
        }
        for case in entry["cases"].as_array().unwrap() {
            let case_id = case["id"].as_str().unwrap();
            let listed_case = listed["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["id"] == case_id)
                .unwrap_or_else(|| panic!("{id}.{case_id}: {listed}"));
            assert_eq!(case, listed_case);
        }
    }
}

/// Gives some items of the default books' lists a `same_as`, and declares the parts list so
/// that its items are read through the declaration too.
fn with_same_as(s: &Scratch) {
    put(
        &s.root,
        "lists/parts.json",
        r#"[
  {"id": "shaft-seal", "title": "shaft seal", "machines": ["pump"], "same_as": ["std:SEAL"]},
  {"id": "ram", "title": "ram", "machines": ["press"]}
]
"#,
    );
    edit(&s.root, "ontology.json", |v| {
        v["lists"].as_array_mut().unwrap().push(json!({"name": "parts", "file": "lists/parts.json", "ids": "[].id"}));
    });
    edit(&s.root, "lists/equipment.json", |v| {
        v[0]["same_as"] = json!(["std:FM"]);
        v[0]["machines"][0]["same_as"] = json!(["std:PU", "https://example.org/pump"]);
        v[0]["machines"][1]["same_as"] = json!([]);
    });
    edit(&s.root, "lists/goes-wrong.json", |v| v[0]["same_as"] = json!(["urn:x:leak", "ko:누설"]));
}

#[test]
fn same_as_is_passed_through_on_the_list_items_that_have_it() {
    let s = copy_of("books");
    with_same_as(&s);
    let (code, out, err) = ea(&s.root, &["check"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let lists = read_json(&s.root, "export/lists.json");
    assert_eq!(
        lists["equipment"][0],
        json!({
            "id": "fluid-machines",
            "title": "Fluid machines",
            "does": "move a liquid or a gas",
            "same_as": ["std:FM"],
            "machines": [
                {"id": "pump", "title": "pump", "same_as": ["std:PU", "https://example.org/pump"]},
                {"id": "compressor", "title": "compressor"}
            ]
        })
    );
    assert_eq!(lists["equipment"][1]["machines"], json!([{"id": "press", "title": "press"}]));
    assert!(lists["equipment"][1].get("same_as").is_none(), "{lists}");
    assert_eq!(
        lists["goes_wrong"],
        json!([
            {"id": "leak", "title": "leak", "means": "the fluid gets out where it should not", "same_as": ["urn:x:leak", "ko:누설"]},
            {"id": "drift", "title": "drift", "means": "a level moves slowly away from where it was"}
        ])
    );
    assert_eq!(
        lists["parts"],
        json!([
            {"id": "shaft-seal", "title": "shaft seal", "machines": ["pump"], "same_as": ["std:SEAL"]},
            {"id": "ram", "title": "ram", "machines": ["press"]}
        ])
    );
    assert!(lists["hold_back"].as_array().unwrap().iter().all(|item| item.get("same_as").is_none()), "{lists}");
}

#[test]
fn lists_json_is_byte_identical_while_no_item_has_a_same_as() {
    let s = copy_of("books");
    export(&s);
    let before = std::fs::read_to_string(s.root.join("export/lists.json")).unwrap();
    assert!(!before.contains("same_as"), "{before}");
    edit(&s.root, "lists/goes-wrong.json", |v| v[0]["same_as"] = json!([]));
    edit(&s.root, "lists/equipment.json", |v| v[0]["machines"][0]["same_as"] = json!([]));
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(std::fs::read_to_string(s.root.join("export/lists.json")).unwrap(), before);
}
