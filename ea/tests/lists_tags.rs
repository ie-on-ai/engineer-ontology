//! Lists and tags: seven list files with unique ids, and a done case's tags that name only ids
//! on their lists. An unknown field is a problem, never ignored.

mod common;
use common::*;
use serde_json::json;

const PUMP: &str = "cases/2026-01-05-pump-seal";
const PRESS: &str = "cases/2026-01-12-press-drift";

/// The lines `ea check` prints about the books; those about generated text are left out.
fn problems(s: &Scratch) -> Vec<String> {
    problems_of_the_books(&s.root)
}

fn ok(s: &Scratch) {
    assert_eq!(ea(&s.root, &["check"]), (0, "books ok (2 done, 1 in progress)\n".to_string(), String::new()));
}

/// Changes the pump case's tags.
fn pump_tags(s: &Scratch, f: impl FnOnce(&mut serde_json::Value)) {
    edit(&s.root, &format!("{PUMP}/tags.json"), f);
}

#[test]
fn a_tag_must_be_on_its_list() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["machine"] = "lathe".into());
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: machine: \"lathe\" is not on lists/equipment.json")]);
}

#[test]
fn each_entry_of_a_tag_list_is_checked() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["goes_wrong"] = json!(["leak", "rust"]));
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: goes_wrong[1]: \"rust\" is not on lists/goes-wrong.json")]);
}

#[test]
fn every_tag_list_has_its_own_list_file() {
    let s = copy_of("books");
    pump_tags(&s, |v| {
        v["faults_from"] = json!(["leak"]);
        v["hold_back"] = json!(["leak"]);
        v["methods"] = json!(["leak"]);
        v["method_notes"] = json!({});
    });
    assert_eq!(
        problems(&s),
        [
            format!("{PUMP}/tags.json: faults_from[0]: \"leak\" is not on lists/faults-from.json"),
            format!("{PUMP}/tags.json: hold_back[0]: \"leak\" is not on lists/hold-back.json"),
            format!("{PUMP}/tags.json: methods[0]: \"leak\" is not on lists/methods.json"),
        ]
    );
}

#[test]
fn every_hypothesis_needs_a_kind() {
    let s = copy_of("books");
    pump_tags(&s, |v| {
        v["hypotheses"].as_object_mut().unwrap().remove("H2");
    });
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: hypotheses: H2 has no kind")]);
}

#[test]
fn a_kind_needs_a_hypothesis() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["hypotheses"]["H9"] = "shows".into());
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: hypotheses: H9 is not a hypothesis of this case")]);
}

#[test]
fn a_kind_must_be_on_its_list() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["hypotheses"]["H1"] = "proves".into());
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: hypotheses.H1: \"proves\" is not on lists/hypothesis-kinds.json")]);
}

#[test]
fn the_case_question_is_among_the_questions() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["questions"] = json!([3]));
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: questions: must include 2, the question in case.json")]);
}

#[test]
fn a_rule_added_must_exist() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["rules_added"] = json!(["count-twice"]));
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: rules_added[0]: no rule \"count-twice\" in rules/")]);
}

#[test]
fn a_rule_extended_must_exist() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["rules_extended"] = json!(["name-the-unit", "count-twice"]));
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: rules_extended[1]: no rule \"count-twice\" in rules/")]);
}

#[test]
fn a_case_does_not_extend_a_rule_it_adds() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["rules_extended"] = json!(["count-first"]));
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: rules_extended[0]: count-first is a rule this case adds")]);
}

#[test]
fn rules_extended_may_be_left_out_and_must_be_a_list_of_text() {
    // The fixture's tags have no rules_extended, and their books are ok.
    let s = copy_of("books");
    let (code, out, _) = ea(&s.root, &["check"]);
    assert!(code == 0 && out.ends_with("books ok (2 done, 1 in progress)\n"), "{out}");
    pump_tags(&s, |v| v["rules_extended"] = "name-the-unit".into());
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: rules_extended: must be a list, found \"name-the-unit\"")]);
}

#[test]
fn a_note_belongs_to_a_method_of_the_case() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["method_notes"] = json!({"change-points": "x"}));
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: method_notes: \"change-points\" is not among this case's methods")]);
}

#[test]
fn a_done_case_needs_tags_once_lists_exist() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP}/tags.json"));
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: file: missing, a done case needs tags once lists/ exists")]);
}

#[test]
fn a_done_case_needs_filled_tags() {
    let s = copy_of("books");
    pump_tags(&s, |v| {
        v["short"] = "".into();
        v["goes_wrong"] = json!([]);
    });
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: goes_wrong: is empty"), format!("{PUMP}/tags.json: short: is blank")]);
}

#[test]
fn the_template_tags_of_a_done_case_name_every_empty_field() {
    let s = copy_of("books");
    put(
        &s.root,
        &format!("{PUMP}/tags.json"),
        r#"{"short": "", "data": "", "questions": [], "machine": "", "part": "", "goes_wrong": [], "faults_from": [],
            "hold_back": [], "methods": [], "method_notes": {}, "hypotheses": {}, "review": [], "rules_added": []}"#,
    );
    let at = |field: &str, what: &str| format!("{PUMP}/tags.json: {field}: {what}");
    assert_eq!(
        problems(&s),
        [
            at("data", "is blank"),
            at("faults_from", "is empty"),
            at("goes_wrong", "is empty"),
            at("hold_back", "is empty"),
            at("hypotheses", "H1 has no kind"),
            at("hypotheses", "H2 has no kind"),
            at("machine", "is blank"),
            at("methods", "is empty"),
            at("part", "is blank"),
            at("questions", "is empty"),
            at("short", "is blank"),
        ]
    );
}

#[test]
fn an_unknown_field_in_tags_is_a_problem() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["goes_wrongs"] = json!([]));
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: goes_wrongs: unknown field")]);
}

#[test]
fn every_problem_of_a_tags_file_is_named_at_once() {
    let s = copy_of("books");
    pump_tags(&s, |v| {
        v.as_object_mut().unwrap().remove("part");
        v["questions"] = json!([2, 6]);
        v["methods"] = "own-baseline".into();
        v["hypotheses"]["H2"] = 4.into();
        v["review"] = json!(["fine", 1]);
    });
    assert_eq!(
        problems(&s),
        [
            format!("{PUMP}/tags.json: hypotheses.H2: must be text, found 4"),
            format!("{PUMP}/tags.json: methods: must be a list, found \"own-baseline\""),
            format!("{PUMP}/tags.json: part: missing"),
            format!("{PUMP}/tags.json: questions[1]: must be a whole number from 1 to 5, found 6"),
            format!("{PUMP}/tags.json: review[1]: must be text, found 1"),
        ]
    );
}

#[test]
fn ids_are_unique_within_a_list() {
    let s = copy_of("books");
    edit(&s.root, "lists/goes-wrong.json", |v| {
        v.as_array_mut().unwrap().push(json!({"id": "leak", "title": "Leak again", "means": "made up"}));
    });
    assert_eq!(problems(&s), ["lists/goes-wrong.json: [2].id: \"leak\" is already used"]);
}

#[test]
fn a_machine_kind_sits_in_one_group() {
    let s = copy_of("books");
    edit(&s.root, "lists/equipment.json", |v| {
        v[1]["machines"].as_array_mut().unwrap().push(json!({"id": "pump", "title": "Pump"}));
    });
    assert_eq!(problems(&s), ["lists/equipment.json: [1].machines[1].id: \"pump\" is already used"]);
}

#[test]
fn a_tick_sits_under_one_question() {
    let s = copy_of("books");
    edit(&s.root, "lists/data-shape.json", |v| {
        v[2]["ticks"].as_array_mut().unwrap().push(json!({"id": "one-unit", "title": "one machine"}));
    });
    assert_eq!(problems(&s), ["lists/data-shape.json: [2].ticks[1].id: \"one-unit\" is already used"]);
}

#[test]
fn a_method_need_names_a_real_tick() {
    let s = copy_of("books");
    edit(&s.root, "lists/methods.json", |v| v[1]["needs"] = json!(["hourly"]));
    assert_eq!(problems(&s), ["lists/methods.json: [1].needs[0]: \"hourly\" is not a tick on lists/data-shape.json"]);
}

#[test]
fn any_one_of_a_method_need_may_be_listed_and_each_is_checked() {
    let s = copy_of("books");
    edit(&s.root, "lists/methods.json", |v| v[0]["needs"] = json!([["normal-period", "hourly"], "slow"]));
    assert_eq!(problems(&s), ["lists/methods.json: [0].needs[0]: \"hourly\" is not a tick on lists/data-shape.json"]);
}

#[test]
fn every_list_file_is_needed() {
    let s = copy_of("books");
    remove(&s.root, "lists/hold-back.json");
    assert_eq!(problems(&s), ["lists/hold-back.json: file: missing"]);
}

#[test]
fn an_unknown_field_in_a_list_is_a_problem() {
    let s = copy_of("books");
    edit(&s.root, "lists/goes-wrong.json", |v| v[0]["note"] = "x".into());
    assert_eq!(problems(&s), ["lists/goes-wrong.json: [0].note: unknown field"]);
}

#[test]
fn every_problem_of_a_list_file_is_named_at_once() {
    let s = copy_of("books");
    edit(&s.root, "lists/methods.json", |v| {
        v[0]["questions"] = json!([2, 0]);
        v[0]["needs"] = json!(["slow", 3]);
        v[1].as_object_mut().unwrap().remove("when");
    });
    edit(&s.root, "lists/equipment.json", |v| {
        v[0]["machines"][0].as_object_mut().unwrap().remove("title");
        v[1]["machines"] = "press".into();
    });
    put(&s.root, "lists/faults-from.json", "{\"id\": \"in-service\"}\n");
    assert_eq!(
        problems(&s),
        [
            "lists/equipment.json: [0].machines[0].title: missing",
            "lists/equipment.json: [1].machines: must be a list, found \"press\"",
            "lists/faults-from.json: file: must be a JSON list",
            "lists/methods.json: [0].needs[1]: must be a tick id or a list of tick ids, found 3",
            "lists/methods.json: [0].questions[1]: must be a whole number from 1 to 5, found 0",
            "lists/methods.json: [1].when: missing",
        ]
    );
}

#[test]
fn a_record_shape_tick_must_be_on_the_list() {
    let s = copy_of("books");
    edit(&s.root, "datasets/pump-a.json", |v| v["shape"] = json!(["one-unit", "hourly"]));
    assert_eq!(problems(&s), ["datasets/pump-a.json: shape[1]: \"hourly\" is not a tick on lists/data-shape.json"]);
}

#[test]
fn a_repo_without_lists_or_tags_is_ok() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    remove(&s.root, &format!("{PUMP}/tags.json"));
    remove(&s.root, &format!("{PRESS}/tags.json"));
    // Without tags the table shows the cases by their ids, so the document is written anew.
    assert_eq!(ea(&s.root, &["write"]).0, 0);
    ok(&s);
}

#[test]
fn tags_without_lists_are_not_checked_against_lists() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    pump_tags(&s, |v| v["machine"] = "lathe".into());
    ok(&s);
}

#[test]
fn a_long_value_is_cut_short_in_a_problem() {
    let s = copy_of("books");
    pump_tags(&s, |v| v["short"] = json!({"a": "0123456789 0123456789 0123456789 0123456789 0123456789 0123456789"}));
    assert_eq!(
        problems(&s),
        [format!("{PUMP}/tags.json: short: must be text, found {{\"a\":\"0123456789 0123456789 0123456789 0123456789 0123456...")]
    );
}

/// A parts list for the fixture's two machine kinds: one part of each, and one they share.
const PARTS: &str = r#"[
  {"id": "shaft-seal", "title": "shaft seal", "machines": ["pump"]},
  {"id": "ram", "title": "ram", "machines": ["press"]},
  {"id": "main-bearing", "title": "main bearing", "machines": ["pump", "press"]}
]"#;

#[test]
fn a_part_must_be_a_part_of_the_cases_machine_kind() {
    let s = copy_of("books");
    put(&s.root, "lists/parts.json", PARTS);
    pump_tags(&s, |v| v["parts"] = json!(["shaft-seal", "main-bearing", "ram"]));
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: parts[2]: ram is a part of press, not of pump")]);
}

#[test]
fn a_parts_machine_kinds_are_on_the_equipment_list() {
    let s = copy_of("books");
    put(&s.root, "lists/parts.json", r#"[{"id": "spindle", "title": "spindle", "machines": ["press", "lathe"]}]"#);
    assert_eq!(problems(&s), ["lists/parts.json: [0].machines[1]: no machine kind \"lathe\" on lists/equipment.json"]);
}

#[test]
fn the_parts_list_is_read_strictly_and_only_when_it_is_there() {
    let s = copy_of("books");
    put(&s.root, "lists/parts.json", r#"[{"id": "ram", "title": "ram", "machine": "press"}]"#);
    assert_eq!(problems(&s), ["lists/parts.json: [0].machine: unknown field", "lists/parts.json: [0].machines: missing"]);
}

#[test]
fn parts_in_tags_may_be_left_out_and_must_be_a_list_of_text() {
    let s = copy_of("books");
    put(&s.root, "lists/parts.json", PARTS);
    let (code, out, _) = ea(&s.root, &["check"]);
    assert!(code == 0 && out.ends_with("books ok (2 done, 1 in progress)\n"), "{out}");
    pump_tags(&s, |v| v["parts"] = "shaft-seal".into());
    assert_eq!(problems(&s), [format!("{PUMP}/tags.json: parts: must be a list, found \"shaft-seal\"")]);
}
