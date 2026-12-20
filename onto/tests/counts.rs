//! `onto counts` on copies of the fixture `track`: the declared counts, in their exact words.

mod common;
use common::{copy_of, edit, onto, problems_of_the_books, put};
use serde_json::json;

const TRACK: [(&str, u64); 9] = [
    ("cards", 3),
    ("cards.graph", 1),
    ("cards.lp", 2),
    ("cards.queue", 0),
    ("checks", 4),
    ("checks.check", 2),
    ("checks.sketch", 1),
    ("checks.solve", 1),
    ("released", 2),
];

#[test]
fn the_track_counts() {
    let t = copy_of("track");
    let want: String = TRACK.iter().map(|(name, n)| format!("{name} {n}\n")).collect();
    assert_eq!(onto(&t.root, &["counts"]), (0, want, String::new()));
}

#[test]
fn as_json() {
    let t = copy_of("track");
    let (code, out, err) = onto(&t.root, &["counts", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.ends_with("}\n"), "{out:?}");
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    let got: Vec<(&str, u64)> = value.as_object().unwrap().iter().map(|(k, v)| (k.as_str(), v.as_u64().unwrap())).collect();
    assert_eq!(got, TRACK);
}

#[test]
fn a_split_that_is_not_a_string() {
    let t = copy_of("track");
    edit(&t.root, "cards/03.json", |v| v["family"] = json!(7));
    let lines = problems_of_the_books(&t.root);
    let line = "cards/03.json: family: not a string";
    assert_eq!(lines.iter().filter(|l| l.as_str() == line).count(), 1, "{lines:#?}");
    let (code, out, _) = onto(&t.root, &["counts"]);
    assert_eq!(code, 0);
    assert!(out.lines().any(|l| l == "cards.graph 0"), "{out}");
    assert!(out.lines().any(|l| l == "cards.lp 2"), "{out}");
}

#[test]
fn a_split_under_of_that_is_not_a_string() {
    let t = copy_of("track");
    edit(&t.root, "cards/01.json", |v| v["checks"][0]["step"] = json!(5));
    let lines = problems_of_the_books(&t.root);
    assert!(lines.iter().any(|l| l == "cards/01.json: checks[0].step: not a string"), "{lines:#?}");
    let (_, out, _) = onto(&t.root, &["counts"]);
    assert!(out.lines().any(|l| l == "checks 4"), "{out}");
    // The value that is not a string is not counted, and `solve` has no zero entry.
    assert!(!out.contains("checks.solve"), "{out}");
    assert!(out.lines().any(|l| l == "checks.check 2"), "{out}");
}

#[test]
fn two_counts_one_name() {
    let t = copy_of("track");
    edit(&t.root, "ontology.json", |v| {
        v["counts"].as_array_mut().unwrap().push(json!({"name": "cards.lp", "files": "cards/*.json"}));
    });
    let lines = problems_of_the_books(&t.root);
    let line = "ontology.json: counts: \"cards.lp\" is made by more than one count";
    assert!(lines.iter().any(|l| l == line), "{lines:#?}");
}

#[test]
fn counts_wait_for_files_that_read() {
    let t = copy_of("track");
    put(&t.root, "cards/01.json", "{");
    let (code, out, _) = onto(&t.root, &["counts"]);
    assert_eq!(code, 1);
    assert!(out.lines().any(|l| l.starts_with("cards/01.json: file: not valid JSON (")), "{out}");
    assert!(!out.contains("cards 3"), "{out}");
}

#[test]
fn a_plain_count_that_comes_to_zero_is_still_a_count() {
    let t = copy_of("track");
    for n in ["01", "02", "03"] {
        edit(&t.root, &format!("cards/{n}.json"), |v| v["status"] = json!("draft"));
    }
    let (code, out, _) = onto(&t.root, &["counts"]);
    assert_eq!(code, 0);
    assert!(out.lines().any(|l| l == "released 0"), "{out}");
    let (_, out, _) = onto(&t.root, &["check"]);
    let line = "catalog.md: line 3: or:expect released: the text was written for 2, the count is now 0";
    assert!(out.lines().any(|l| l == line), "{out}");
}
