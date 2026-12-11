//! `ea rehearse`: each closed case with tags is hidden in turn and the look-up is asked as a new
//! case would ask. The numbers below were worked by hand from the fixture `rehearse`.

mod common;
use common::*;

/// Each line as its words joined by one space.
fn squeezed(out: &str) -> Vec<String> {
    out.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

const HEADER: [&str; 3] = [
    "Rehearsal of the look-up: each closed case with tags is hidden in turn, and the look-up is asked",
    "what a new case would ask, by its record and its machine kind. The lists and the tags were written",
    "with every case in view, so this is a rehearsal, not a proof.",
];

#[test]
fn the_fixture_reads() {
    let books = copy_of("rehearse");
    let (code, out, err) = ea(&books.root, &["cases"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn rehearse_counts_every_case_by_hand() {
    let books = copy_of("rehearse");
    let (code, out, err) = ea(&books.root, &["rehearse"]);
    assert_eq!(code, 0, "{out}{err}");
    let mut want: Vec<&str> = HEADER.to_vec();
    want.extend([
        "",
        "1. The tick filter: ea methods --for RECORD",
        "case record allowed used kept by chance than chance",
        "2026-02-01-pump-a pump-one 3 of 5 2 2 1.20 better",
        "2026-02-02-pump-b pump-two 2 of 5 1 1 0.40 better",
        "2026-02-03-pump-c pump-one 3 of 5 1 0 0.60 worse",
        "2026-02-04-compressor compressor-one 3 of 5 1 1 0.60 better",
        "2026-02-05-press press-one 2 of 5 1 1 0.40 better",
        "2026-02-06-mill mill-one 3 of 5 2 2 1.20 better",
        "better 5, worse 1, even 0, not scored 1: cannot tell (needs 6 of 6)",
        "",
        "2. Like cases, new data: the hidden case and every other case that reads its record are hidden",
        "case shown share a method of visible than chance share a failure of visible than chance",
        "2026-02-01-pump-a 4 2 of 4 3 of 5 worse 1 of 4 1 of 5 better",
        "2026-02-02-pump-b 5 1 of 5 1 of 6 better 1 of 5 1 of 6 better",
        "2026-02-03-pump-c 4 0 of 4 0 of 5 even 1 of 4 1 of 5 better",
        "2026-02-04-compressor 3 0 of 3 0 of 6 even 1 of 3 1 of 6 better",
        "2026-02-05-press 4 0 of 4 0 of 5 even 1 of 4 1 of 5 better",
        "2026-02-06-mill 5 3 of 5 3 of 6 better 2 of 5 2 of 6 better",
        "methods: better 2, worse 1, even 3, not scored 1: cannot tell (too few decided to show it)",
        "failures: better 6, worse 0, even 0, not scored 1: helps (needs 6 of 6)",
        "",
        "3. Like cases, all cases: only the hidden case is hidden",
        "case shown share a method of visible than chance share a failure of visible than chance",
        "2026-02-01-pump-a 5 2 of 5 3 of 6 worse 1 of 5 1 of 6 better",
        "2026-02-02-pump-b 5 1 of 5 1 of 6 better 1 of 5 1 of 6 better",
        "2026-02-03-pump-c 5 0 of 5 0 of 6 even 1 of 5 1 of 6 better",
        "2026-02-04-compressor 3 0 of 3 0 of 6 even 1 of 3 1 of 6 better",
        "2026-02-05-press 5 1 of 5 1 of 6 better 2 of 5 2 of 6 better",
        "2026-02-06-mill 5 3 of 5 3 of 6 better 2 of 5 2 of 6 better",
        "methods: better 3, worse 1, even 2, not scored 1: cannot tell (too few decided to show it)",
        "failures: better 6, worse 0, even 0, not scored 1: helps (needs 6 of 6)",
        "",
        "Not scored",
        "2026-02-07-press-blank every count: record blank has no ticks",
    ]);
    assert_eq!(squeezed(&out), want);
}

/// Each scored case, its record, its machine kind, and the cases that read its record.
const CASES: [(&str, &str, &str, &[&str]); 6] = [
    ("2026-02-01-pump-a", "pump-one", "pump", &["2026-02-01-pump-a", "2026-02-03-pump-c"]),
    ("2026-02-02-pump-b", "pump-two", "pump", &["2026-02-02-pump-b"]),
    ("2026-02-03-pump-c", "pump-one", "pump", &["2026-02-01-pump-a", "2026-02-03-pump-c"]),
    ("2026-02-04-compressor", "compressor-one", "compressor", &["2026-02-04-compressor"]),
    ("2026-02-05-press", "press-one", "press", &["2026-02-05-press", "2026-02-06-mill"]),
    ("2026-02-06-mill", "mill-one", "mill", &["2026-02-06-mill"]),
];

/// The rows of section `n` (1 to 3) as squeezed lines, from the line after its columns head.
fn section(out: &str, n: usize) -> Vec<String> {
    let lines = squeezed(out);
    let start = lines.iter().position(|line| line.starts_with(&format!("{n}. "))).unwrap();
    lines[start + 2..].iter().take_while(|line| !line.is_empty()).cloned().collect()
}

#[test]
fn shown_is_what_ea_like_prints_on_the_books_without_the_hidden() {
    let rehearsal = ea(&copy_of("rehearse").root, &["rehearse"]).1;
    let every_id: Vec<&str> = CASES.iter().map(|c| c.0).chain(["2026-02-07-press-blank"]).collect();
    for (view, section_no) in [("new data", 2), ("all cases", 3)] {
        for (id, record, kind, readers) in CASES {
            let hidden: &[&str] = if view == "new data" { readers } else { &[id] };
            let books = copy_of("rehearse");
            for gone in hidden {
                remove(&books.root, &format!("cases/{gone}"));
            }
            let (code, out, err) = ea(&books.root, &["like", "--record", record, "--machine", kind]);
            assert_eq!(code, 0, "{err}");
            let found = every_id.iter().filter(|other| out.contains(**other)).count();
            let row = section(&rehearsal, section_no).into_iter().find(|line| line.starts_with(id)).unwrap();
            let shown: usize = row.split(' ').nth(1).unwrap().parse().unwrap();
            assert_eq!(found, shown, "{id} in {view}: {out}");
        }
    }
}

#[test]
fn a_case_without_tags_is_left_out_and_named() {
    let books = copy_of("rehearse");
    remove(&books.root, "cases/2026-02-04-compressor/tags.json");
    let (code, out, err) = ea(&books.root, &["rehearse"]);
    assert_eq!(code, 0, "{err}");
    assert!(squeezed(&out).iter().all(|line| !line.starts_with("2026-02-04-compressor")), "{out}");
    assert!(out.trim_end().ends_with("1 closed case has no tags and is left out: 2026-02-04-compressor"), "{out}");
}

#[test]
fn a_case_the_tool_would_refuse_is_not_scored() {
    const ID: &str = "2026-02-02-pump-b";
    type Change = Box<dyn Fn(&std::path::Path)>;
    let mut runs: Vec<(Change, &str)> = Vec::new();
    runs.push((Box::new(|root| remove(root, "datasets/pump-two.json")), "record pump-two is not in datasets/"));
    runs.push((
        Box::new(|root| edit(root, "datasets/pump-two.json", |v| v["shape"] = serde_json::json!(["one-unit", "hourly"]))),
        "record pump-two has a tick on no list",
    ));
    runs.push((
        Box::new(|root| edit(root, &format!("cases/{ID}/tags.json"), |v| v["machine"] = serde_json::json!("boiler"))),
        "machine kind boiler is on no list",
    ));
    for (change, reason) in runs {
        let books = copy_of("rehearse");
        change(&books.root);
        let (code, out, err) = ea(&books.root, &["rehearse"]);
        assert_eq!(code, 0, "{reason}: {out}{err}");
        let lines = squeezed(&out);
        let not_scored = lines.iter().position(|line| line == "Not scored").unwrap();
        assert!(lines[..not_scored].iter().all(|line| !line.starts_with(ID)), "{reason}: {out}");
        assert!(lines.contains(&format!("{ID} every count: {reason}")), "{reason}: {out}");
    }
}

#[test]
fn a_repeated_id_counts_once() {
    let plain = ea(&copy_of("rehearse").root, &["rehearse"]).1;
    let books = copy_of("rehearse");
    edit(&books.root, "cases/2026-02-01-pump-a/tags.json", |v| {
        v["methods"] = serde_json::json!(["own-baseline", "own-baseline", "threshold"]);
        v["goes_wrong"] = serde_json::json!(["leak", "leak"]);
    });
    let (code, out, err) = ea(&books.root, &["rehearse"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, plain);
}

#[test]
fn a_view_with_no_case_visible_says_so() {
    let books = copy_of("rehearse");
    for id in ["2026-02-02-pump-b", "2026-02-04-compressor", "2026-02-05-press", "2026-02-06-mill", "2026-02-07-press-blank"] {
        remove(&books.root, &format!("cases/{id}"));
    }
    let (code, out, err) = ea(&books.root, &["rehearse"]);
    assert_eq!(code, 0, "{err}");
    let lines = squeezed(&out);
    for id in ["2026-02-01-pump-a", "2026-02-03-pump-c"] {
        assert!(lines.contains(&format!("{id} like cases, new data: no case visible")), "{out}");
        assert!(section(&out, 3).iter().any(|line| line.starts_with(id)), "{out}");
    }
}

#[test]
fn a_case_that_does_not_read_its_own_record_is_still_scored() {
    // Derived by hand: count 1 depends only on the case's own record (mill-one: 3 of 5 allowed,
    // 2 used, 2 kept), not on what any case reads, so mill's row is as before; nothing is refused.
    let books = copy_of("rehearse");
    put(&books.root, "cases/2026-02-06-mill/reads.json", "{\"datasets\": [\"press-one\"]}\n");
    let (code, out, err) = ea(&books.root, &["rehearse"]);
    assert_eq!(code, 0, "{err}");
    let lines = squeezed(&out);
    assert!(lines.contains(&"2026-02-06-mill mill-one 3 of 5 2 2 1.20 better".to_string()), "{out}");
    assert!(lines.iter().all(|line| !line.contains("mill-one has no ticks")), "{out}");
    assert!(lines.contains(&"2026-02-07-press-blank every count: record blank has no ticks".to_string()), "{out}");
    assert_eq!(lines.iter().filter(|line| line.starts_with("2026-02-06-mill every count")).count(), 0, "{out}");
}

#[test]
fn a_record_that_does_not_read_is_not_scored() {
    // No case reads pump-two, so the books load; as a record it does not read.
    let books = copy_of("rehearse");
    put(&books.root, "cases/2026-02-02-pump-b/reads.json", "{\"datasets\": [\"pump-one\"]}\n");
    put(&books.root, "datasets/pump-two.json", "{\"name\": \"pump-two\", \"access\": \"nonsense\"}\n");
    let (code, out, err) = ea(&books.root, &["rehearse"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(squeezed(&out).contains(&"2026-02-02-pump-b every count: record pump-two does not read".to_string()), "{out}");
}

#[test]
fn the_plan_shows_what_is_asked_and_no_count() {
    // Worked by hand: a unit's hidden-with list is the other tagged cases that read its record
    // (mill reads press-one too, so press hides mill, but mill hides no one: nobody else reads
    // mill-one); the blank record has no ticks, so that case has no row.
    let books = copy_of("rehearse");
    let (code, out, err) = ea(&books.root, &["rehearse", "--plan"]);
    assert_eq!(code, 0, "{out}{err}");
    let want = [
        "Rehearsal plan: what each closed case with tags will be asked, and what is hidden with it in the",
        "new-data view. No count is made.",
        "",
        "case record machine kind hidden with it",
        "2026-02-01-pump-a pump-one pump 2026-02-03-pump-c",
        "2026-02-02-pump-b pump-two pump -",
        "2026-02-03-pump-c pump-one pump 2026-02-01-pump-a",
        "2026-02-04-compressor compressor-one compressor -",
        "2026-02-05-press press-one press 2026-02-06-mill",
        "2026-02-06-mill mill-one mill -",
        "",
        "Not scored",
        "2026-02-07-press-blank every count: record blank has no ticks",
    ];
    assert_eq!(squeezed(&out), want);
}

#[test]
fn a_method_on_no_list_leaves_count_one_unscored_and_the_other_counts_alone() {
    const ID: &str = "2026-02-01-pump-a";
    let plain = ea(&copy_of("rehearse").root, &["rehearse"]).1;
    let books = copy_of("rehearse");
    edit(&books.root, &format!("cases/{ID}/tags.json"), |v| {
        v["methods"] = serde_json::json!(["own-baseline", "ghost", "threshold", "ghost", "phantom"]);
    });
    let (code, out, err) = ea(&books.root, &["rehearse"]);
    assert_eq!(code, 0, "{err}");
    assert!(section(&plain, 1).iter().any(|line| line.starts_with(ID)));
    assert!(section(&out, 1).iter().all(|line| !line.starts_with(ID)), "{out}");
    assert_eq!(section(&out, 2), section(&plain, 2));
    assert_eq!(section(&out, 3), section(&plain, 3));
    let reason = format!("{ID} the tick filter: method ghost, phantom on no list");
    assert!(squeezed(&out).contains(&reason), "{out}");
    let (code, plan, err) = ea(&books.root, &["rehearse", "--plan"]);
    assert_eq!(code, 0, "{err}");
    assert!(squeezed(&plan).contains(&reason), "{plan}");
}

#[test]
fn tags_that_name_no_machine_kind_are_taken_as_no_tags() {
    const ID: &str = "2026-02-03-pump-c";
    let books = copy_of("rehearse");
    edit(&books.root, &format!("cases/{ID}/tags.json"), |v| v["machine"] = serde_json::json!(""));
    let (code, out, err) = ea(&books.root, &["rehearse"]);
    assert_eq!(code, 0, "{err}");
    let lines = squeezed(&out);
    assert!(lines.iter().all(|line| !line.starts_with(ID)), "{out}");
    assert!(out.trim_end().ends_with(&format!("1 closed case has no tags and is left out: {ID}")), "{out}");
}

#[test]
fn a_view_where_the_look_up_shows_no_case_says_so() {
    // A lone machine kind (its own group) whose record has a tick that no other record has: no band
    // lists a case and no case shares a tick, so the look-up shows nothing in either view.
    const ID: &str = "2026-02-08-lathe";
    let books = copy_of("rehearse");
    edit(&books.root, "lists/equipment.json", |v| {
        v.as_array_mut().unwrap().push(serde_json::json!({
            "id": "turning-machines", "title": "Turning machines", "does": "turn a part",
            "machines": [{"id": "lathe", "title": "lathe"}]
        }));
    });
    edit(&books.root, "lists/data-shape.json", |v| {
        v[2]["ticks"].as_array_mut().unwrap().push(serde_json::json!({"id": "bursty", "title": "in bursts"}));
    });
    let mut record: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(books.root.join("datasets/pump-two.json")).unwrap()).unwrap();
    record["name"] = serde_json::json!("lathe-one");
    record["shape"] = serde_json::json!(["bursty"]);
    put(&books.root, "datasets/lathe-one.json", &record.to_string());
    let mut case: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(books.root.join("cases/2026-02-01-pump-a/case.json")).unwrap()).unwrap();
    case["id"] = serde_json::json!(ID);
    case["dataset"] = serde_json::json!("lathe-one");
    put(&books.root, &format!("cases/{ID}/case.json"), &case.to_string());
    let mut tags: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(books.root.join("cases/2026-02-01-pump-a/tags.json")).unwrap()).unwrap();
    tags["machine"] = serde_json::json!("lathe");
    put(&books.root, &format!("cases/{ID}/tags.json"), &tags.to_string());
    let (code, out, err) = ea(&books.root, &["rehearse"]);
    assert_eq!(code, 0, "{out}{err}");
    let lines = squeezed(&out);
    assert!(lines.contains(&format!("{ID} like cases, new data: no case shown; like cases, all cases: no case shown")), "{out}");
    assert!(section(&out, 1).iter().any(|line| line.starts_with(ID)), "{out}");
    for n in [2, 3] {
        assert!(section(&out, n).iter().all(|line| !line.starts_with(ID)), "{out}");
    }
}
