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

// ---- `--first-checks`: three more files, for the First checks page -------------------------

/// The six files of the catalog.
const SIX: [&str; 6] =
    ["export/cases.json", "export/records.json", "export/methods.json", "export/hypotheses.json", "export/lists.json", "export/rules.json"];

/// The three files that `--first-checks` adds.
const THREE: [&str; 3] = ["export/data-shape.json", "export/like.json", "export/lessons.json"];

/// Runs `ea export --first-checks` with any further arguments, and expects it to go well.
fn export_first_checks(s: &Scratch, more: &[&str]) -> String {
    let mut args = vec!["export", "--first-checks"];
    args.extend(more);
    let (code, out, err) = ea(&s.root, &args);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    out
}

/// Both press records are published, so nothing is left out.
fn publish_everything(s: &Scratch) {
    edit(&s.root, "datasets/press-a.json", |v| v["publish"] = json!({"decision": "yes", "date": "2026-01-13"}));
    edit(&s.root, "datasets/press-b.json", |v| v["publish"] = json!({"decision": "yes", "date": "2026-01-13"}));
}

/// The press case gets lessons of its own: a review line, a rule only it adds, and a rule it extends.
fn press_lessons(s: &Scratch) {
    edit(&s.root, &format!("{PRESS}/tags.json"), |v| {
        v["review"] = json!(["The quokkaword stroke was counted twice."]);
        v["rules_added"] = json!(["name-the-unit"]);
        v["rules_extended"] = json!(["count-first"]);
    });
}

/// The text of every file under `export/`, joined.
fn all_exported(s: &Scratch) -> String {
    SIX.iter().chain(THREE.iter()).map(|rel| std::fs::read_to_string(s.root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))).collect()
}

/// The ids of the cases that a look-up lists under the band whose head begins with `head`: the
/// lines from that head to the next one that begin with an id at the first column.
fn listed_under(out: &str, head: &str) -> Vec<String> {
    let is_head = |line: &str| line.starts_with("Same ") || line.starts_with("Like data");
    out.lines()
        .skip_while(|line| !line.starts_with(head))
        .skip(1)
        .take_while(|line| !is_head(line))
        .filter(|line| line.chars().next().is_some_and(|first| !first.is_whitespace()))
        .map(|line| line.split_whitespace().next().unwrap().to_string())
        .collect()
}

#[test]
fn without_the_flag_the_export_is_what_it_was() {
    let plain = copy_of("books");
    let (code, out, err) = export(&plain);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(out, DEFAULT_OUT);
    for rel in THREE {
        assert!(!plain.root.join(rel).exists(), "{rel} was written without the flag");
    }

    let flagged = copy_of("books");
    let out = export_first_checks(&flagged, &[]);
    for rel in SIX {
        let read = |s: &Scratch| std::fs::read(s.root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        assert_eq!(read(&plain), read(&flagged), "{rel} differs with the flag");
    }
    for rel in THREE {
        assert!(flagged.root.join(rel).exists(), "{rel} was not written");
    }
    assert_eq!(
        out,
        "\
wrote export/cases.json
wrote export/records.json
wrote export/methods.json
wrote export/hypotheses.json
wrote export/lists.json
wrote export/rules.json
wrote export/data-shape.json
wrote export/like.json
wrote export/lessons.json
exported 1 case (1 left out), 1 record, 3 methods, 2 hypotheses, 1 rule, 2 lessons
"
    );
}

#[test]
fn first_checks_writes_the_data_shape_as_the_list_has_it() {
    let s = copy_of("books");
    export_first_checks(&s, &[]);
    assert_eq!(read_json(&s.root, "export/data-shape.json"), read_json(&s.root, "lists/data-shape.json"));
}

#[test]
fn the_like_table_is_what_ea_like_names() {
    let s = copy_of("books");
    publish_everything(&s);
    export_first_checks(&s, &[]);
    let table = read_json(&s.root, "export/like.json");
    let equipment = read_json(&s.root, "lists/equipment.json");
    let failures = read_json(&s.root, "lists/goes-wrong.json");
    let ids = |values: &Value| -> Vec<String> { values.as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()).collect() };
    let looked_up = |option: &str, id: &str, head: &str| {
        let (code, out, err) = ea(&s.root, &["like", option, id, "--all"]);
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        listed_under(&out, head)
    };

    let mut kinds = 0;
    for group in equipment.as_array().unwrap() {
        let id = group["id"].as_str().unwrap();
        assert_eq!(ids(&table["groups"][id]), looked_up("--group", id, "Same group:"), "group {id}");
        for kind in group["machines"].as_array().unwrap() {
            let id = kind["id"].as_str().unwrap();
            assert_eq!(ids(&table["machines"][id]), looked_up("--machine", id, "Same machine kind:"), "kind {id}");
            kinds += 1;
        }
    }
    for failure in failures.as_array().unwrap() {
        let id = failure["id"].as_str().unwrap();
        assert_eq!(ids(&table["fails"][id]), looked_up("--fails", id, "Same failure:"), "failure {id}");
    }
    // Every id of the lists is a key, with an empty list for a kind no case is on.
    assert_eq!(table["machines"].as_object().unwrap().len(), kinds);
    assert_eq!(table["groups"].as_object().unwrap().len(), equipment.as_array().unwrap().len());
    assert_eq!(table["fails"].as_object().unwrap().len(), failures.as_array().unwrap().len());
    assert_eq!(table["machines"]["compressor"], json!([]));
    assert_eq!(table["machines"]["pump"], json!([PUMP_ID]));
    assert_eq!(table["groups"]["forming-machines"], json!([PRESS_ID]));
    assert_eq!(table["fails"]["drift"], json!([PRESS_ID]));
}

#[test]
fn the_like_table_names_only_exported_cases() {
    let s = copy_of("books");
    export_first_checks(&s, &[]);
    let table = read_json(&s.root, "export/like.json");
    assert_eq!(
        table,
        json!({
            "machines": {"pump": [PUMP_ID], "compressor": [], "press": []},
            "groups": {"fluid-machines": [PUMP_ID], "forming-machines": []},
            "fails": {"leak": [PUMP_ID], "drift": []}
        })
    );
    assert!(!std::fs::read_to_string(s.root.join("export/like.json")).unwrap().contains(PRESS_ID));
}

#[test]
fn first_checks_lessons_match_the_listing() {
    let s = copy_of("books");
    publish_everything(&s);
    press_lessons(&s);
    let out = export_first_checks(&s, &[]);
    assert!(out.ends_with("exported 2 cases, 3 records, 3 methods, 5 hypotheses, 2 rules, 5 lessons\n"), "{out}");
    let lessons = read_json(&s.root, "export/lessons.json");
    assert_eq!(lessons, as_json(&s, &["lessons", "--json"]));
    assert_eq!(lessons.as_array().unwrap().len(), 5);
}

#[test]
fn a_left_out_case_keeps_its_lessons_with_the_flag() {
    let s = copy_of("books");
    press_lessons(&s);
    let out = export_first_checks(&s, &[]);
    assert!(out.ends_with("exported 1 case (1 left out), 1 record, 3 methods, 2 hypotheses, 1 rule, 2 lessons\n"), "{out}");
    let lessons = read_json(&s.root, "export/lessons.json");
    assert_eq!(lessons.as_array().unwrap().len(), 2, "{lessons}");
    assert!(lessons.as_array().unwrap().iter().all(|lesson| lesson["case"] == PUMP_ID), "{lessons}");
    let all = all_exported(&s);
    // Its review line, the rule only it added, that rule's heading, and its own id.
    for hidden in ["quokkaword", "name-the-unit", "Say what one row is", PRESS_ID, "Press drift"] {
        assert!(!all.contains(hidden), "{hidden} is in the export");
    }
}

#[test]
fn a_rule_goes_out_as_its_heading_and_no_more() {
    let s = copy_of("books");
    let rules = std::fs::read_to_string(s.root.join("rules/measuring.md")).unwrap();
    put(
        &s.root,
        "rules/measuring.md",
        &rules.replace("How many machines, how many events", "How many numbatword machines, how many events"),
    );
    export_first_checks(&s, &[]);
    let lessons = read_json(&s.root, "export/lessons.json");
    assert_eq!(lessons[1]["rule"], json!("count-first"));
    assert_eq!(lessons[1]["text"], json!("Count the units and the events before any statistics."));
    let all = all_exported(&s);
    for hidden in ["numbatword", "how many events", "Last used", "three seal changes"] {
        assert!(!all.contains(hidden), "{hidden} is in the export");
    }
}

#[test]
fn without_lists_the_data_shape_and_the_like_table_are_empty_and_valid() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    export_first_checks(&s, &[]);
    assert_eq!(std::fs::read_to_string(s.root.join("export/data-shape.json")).unwrap(), "[]\n");
    assert_eq!(read_json(&s.root, "export/like.json"), json!({"machines": {}, "groups": {}, "fails": {}}));
    // The lessons come from the cases and the rules, which need no list.
    assert_eq!(read_json(&s.root, "export/lessons.json").as_array().unwrap().len(), 2);
}

#[test]
fn a_book_left_out_gives_none_of_its_rules() {
    let s = copy_of("books");
    publish_everything(&s);
    press_lessons(&s);
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["rules_extended"] = json!(["ask-before-test"]));
    export_first_checks(&s, &[]);
    let with = read_json(&s.root, "export/lessons.json");
    let rules_before = std::fs::read_to_string(s.root.join("export/rules.json")).unwrap();
    assert!(with.as_array().unwrap().iter().any(|lesson| lesson["rule"] == "ask-before-test"), "{with}");

    let out = export_first_checks(&s, &["--without-book", "working"]);
    assert!(out.ends_with("5 lessons\n"), "{out}");
    let without = read_json(&s.root, "export/lessons.json");
    let kept: Vec<&Value> = with.as_array().unwrap().iter().filter(|lesson| lesson["rule"] != "ask-before-test").collect();
    assert_eq!(without.as_array().unwrap().iter().collect::<Vec<_>>(), kept);
    assert!(!std::fs::read_to_string(s.root.join("export/lessons.json")).unwrap().contains("Write the decision rule"));
    assert_eq!(std::fs::read_to_string(s.root.join("export/rules.json")).unwrap(), rules_before);

    // Both books left out: only the review lines are left.
    export_first_checks(&s, &["--without-book", "working", "--without-book", "measuring"]);
    let reviews = read_json(&s.root, "export/lessons.json");
    assert!(reviews.as_array().unwrap().iter().all(|lesson| lesson["from"] == "review"), "{reviews}");
    assert_eq!(reviews.as_array().unwrap().len(), 2);
}

#[test]
fn a_book_that_is_not_there_is_refused_by_name() {
    let s = copy_of("books");
    let (code, out, err) = ea(&s.root, &["export", "--first-checks", "--without-book", "nope"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert_eq!(err, "ea: --without-book: there is no rules/nope.md\n");
    assert!(!s.root.join("export").exists());
    // The flag belongs to --first-checks.
    let (code, _, err) = ea(&s.root, &["export", "--without-book", "working"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("--first-checks"), "{err}");
}

#[test]
fn an_export_without_the_flag_takes_away_the_three_files_of_an_earlier_one() {
    let s = copy_of("books");
    publish_everything(&s);
    press_lessons(&s);
    export_first_checks(&s, &[]);
    assert!(all_exported(&s).contains(PRESS_ID));

    // The press case is left out again, and the next export is asked for without the flag: the
    // three files of the earlier run would still name it.
    edit(&s.root, "datasets/press-a.json", |v| v["publish"] = json!({"decision": "undecided"}));
    let (code, out, err) = export(&s);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(
        out,
        "\
wrote export/cases.json
wrote export/records.json
wrote export/methods.json
wrote export/hypotheses.json
wrote export/lists.json
wrote export/rules.json
removed export/data-shape.json
removed export/like.json
removed export/lessons.json
exported 1 case (1 left out), 1 record, 3 methods, 2 hypotheses, 1 rule
"
    );
    for rel in THREE {
        assert!(!s.root.join(rel).exists(), "{rel} is still there");
    }
    for entry in std::fs::read_dir(s.root.join("export")).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for hidden in [PRESS_ID, "quokkaword", "name-the-unit"] {
            assert!(!text.contains(hidden), "{hidden} is in {}", path.display());
        }
    }
    // With nothing to take away, the export says what it always said.
    let (_, out, _) = export(&s);
    assert_eq!(out, DEFAULT_OUT);
}

#[test]
fn a_book_named_in_another_letter_case_is_refused() {
    // On a file system that takes MEASURING.md for measuring.md, the book would be found and
    // none of its rules left out.
    let s = copy_of("books");
    let (code, out, err) = ea(&s.root, &["export", "--first-checks", "--without-book", "MEASURING"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert_eq!(err, "ea: --without-book: there is no rules/MEASURING.md\n");
    assert!(!s.root.join("export").exists());
}
