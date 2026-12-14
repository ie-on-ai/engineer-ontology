//! `onto export --format turtle` on copies of the fixture `track`: the books as Turtle, on
//! standard output or written whole into one file, and nothing written when a file does not read.

mod common;
use common::{copy_of, edit, empty, onto, put, remove};
use serde_json::json;
use std::fs;
use std::path::Path;

/// The names in a folder, sorted.
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// Fails unless `text` holds `part`.
fn holds(text: &str, part: &str) {
    assert!(text.contains(part), "no {part:?} in\n{text}");
}

#[test]
fn the_track_as_turtle_on_standard_output() {
    let t = copy_of("track");
    let (code, out, err) = onto(&t.root, &["export", "--format", "turtle"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.starts_with("# Derived by onto export from the books; the JSON files stay the source.\n"), "{out}");
    holds(&out, "@prefix local: <urn:onto:or:> .\n");
    holds(&out, "@prefix skos: <http://www.w3.org/2004/02/skos/core#> .\n");
    holds(&out, "<urn:onto:or:list/tools> a skos:ConceptScheme ;\n    rdfs:label \"tools\" .\n");
    holds(
        &out,
        "<urn:onto:or:item/tools/solver-a> a skos:Concept ;\n    skos:inScheme <urn:onto:or:list/tools> ;\n    skos:notation \"solver-a\" ;\n    rdfs:label \"Solver A\" .\n",
    );
    // A step sits under a stage that has no id, so it has nothing broader.
    holds(
        &out,
        "<urn:onto:or:item/steps/state> a skos:Concept ;\n    skos:inScheme <urn:onto:or:list/steps> ;\n    skos:notation \"state\" ;\n    rdfs:label \"State the model\" .\n",
    );
    holds(
        &out,
        "<urn:onto:or:record/cards/01.json> a <urn:onto:or:kind/card> ;\n    rdfs:label \"01\" ;\n    <urn:onto:or:field/number> 1 ;\n",
    );
    holds(&out, "<urn:onto:or:record/cards/02.json> <urn:onto:or:use/cards%2F%2A.json%20follows%5B%5D> <urn:onto:or:item/cards/01> .\n");
    holds(
        &out,
        "<urn:onto:or:record/cards/01.json> <urn:onto:or:use/cards%2F%2A.json%20tools%5B%5D> <urn:onto:or:item/tools/solver-b> .\n",
    );
    // The draft's step is off its list's condition: its value stays a literal.
    holds(&out, "<urn:onto:or:field/step> \"sketch\"");
    // The same books give the same text.
    assert_eq!(onto(&t.root, &["export", "--format", "turtle"]).1, out);
}

#[test]
fn a_base_of_one_s_own() {
    let t = copy_of("track");
    let (code, out, err) = onto(&t.root, &["export", "--format", "turtle", "--base", "https://example.org/track/a/../"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    holds(&out, "@prefix local: <https://example.org/track/> .\n");
    holds(&out, "<https://example.org/track/item/tools/solver-a> a skos:Concept ;\n");
    assert!(!out.contains("urn:onto:or:"), "{out}");
}

#[test]
fn a_base_that_is_not_an_iri_writes_nothing() {
    let t = copy_of("track");
    let o = empty("export-bad-base");
    let target = o.root.join("track.ttl");
    for bad in ["https://example.org/a b/", "<https://example.org/>", "no-scheme"] {
        let (code, out, err) = onto(&t.root, &["export", "--format", "turtle", "--base", bad, "--out", target.to_str().unwrap()]);
        assert_eq!((code, out.as_str()), (1, ""), "{bad}: {err}");
        assert!(err.starts_with("onto: --base: "), "{bad}: {err}");
    }
    assert!(names_in(&o.root).is_empty());
}

#[test]
fn out_writes_the_same_text_into_one_file() {
    let t = copy_of("track");
    let o = empty("export-out");
    let target = o.root.join("track.ttl");
    let (_, want, _) = onto(&t.root, &["export", "--format", "turtle"]);
    let (code, out, err) = onto(&t.root, &["export", "--format", "turtle", "--out", target.to_str().unwrap()]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(out, format!("wrote {}\n", target.display()));
    assert_eq!(fs::read_to_string(&target).unwrap(), want);
    // Written again over the old text, and no temporary file is left beside it.
    fs::write(&target, "old\n").unwrap();
    assert_eq!(onto(&t.root, &["export", "--format", "turtle", "--out", target.to_str().unwrap()]).0, 0);
    assert_eq!(fs::read_to_string(&target).unwrap(), want);
    assert_eq!(names_in(&o.root), ["track.ttl"]);
}

#[test]
fn out_into_a_folder_that_is_not_there() {
    let t = copy_of("track");
    let o = empty("export-no-folder");
    let target = o.root.join("missing/track.ttl");
    let (code, out, err) = onto(&t.root, &["export", "--format", "turtle", "--out", target.to_str().unwrap()]);
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    assert!(err.starts_with(&format!("onto: {}: cannot be written (", target.display())), "{err}");
    assert!(names_in(&o.root).is_empty());
}

#[test]
fn same_as_on_a_list_item() {
    let t = copy_of("track");
    edit(&t.root, "lists/tools.json", |v| v[0]["same_as"] = json!(["wikidata:Q1", "https://example.org/solver", "urn:isbn:1"]));
    let (code, out, err) = onto(&t.root, &["export", "--format", "turtle"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    holds(
        &out,
        "    rdfs:label \"Solver A\" ;\n    owl:sameAs <urn:onto-alias:wikidata:Q1> ;\n    owl:sameAs <https://example.org/solver> ;\n    owl:sameAs <urn:isbn:1> .\n",
    );
}

#[test]
fn a_declared_prefix_expands_same_as() {
    let t = copy_of("track");
    edit(&t.root, "ontology.json", |v| v["prefixes"] = json!({"wikidata": "https://www.wikidata.org/entity/"}));
    edit(&t.root, "lists/tools.json", |v| v[0]["same_as"] = json!(["wikidata:Q1", "ko:풀이기"]));
    let (code, out, err) = onto(&t.root, &["export", "--format", "turtle"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    holds(&out, "@prefix wikidata: <https://www.wikidata.org/entity/> .\n");
    holds(&out, "    owl:sameAs <https://www.wikidata.org/entity/Q1> ;\n    owl:sameAs <urn:onto-alias:ko:풀이기> .\n");
}

#[test]
fn a_file_that_does_not_read_writes_nothing() {
    let o = empty("export-unread");
    let target = o.root.join("track.ttl");
    let out_arg = target.to_str().unwrap();

    let t = copy_of("track");
    remove(&t.root, "lists/tools.json");
    assert_eq!(
        onto(&t.root, &["export", "--format", "turtle", "--out", out_arg]),
        (1, "lists/tools.json: list: missing\n".into(), String::new())
    );

    let t = copy_of("track");
    put(&t.root, "cards/02.json", "{");
    let (code, out, _) = onto(&t.root, &["export", "--format", "turtle", "--out", out_arg]);
    assert_eq!(code, 1);
    assert!(out.starts_with("cards/02.json: file: not valid JSON ("), "{out}");

    let t = copy_of("track");
    edit(&t.root, "ontology.json", |v| v["version"] = json!(2));
    assert_eq!(
        onto(&t.root, &["export", "--format", "turtle", "--out", out_arg]),
        (1, "ontology.json: version: onto reads version 1\n".into(), String::new())
    );

    assert!(names_in(&o.root).is_empty());
}

#[test]
fn the_format_is_asked_for() {
    let t = copy_of("track");
    let (code, out, err) = onto(&t.root, &["export"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("--format <FORMAT>"), "{err}");
    let (code, _, err) = onto(&t.root, &["export", "--format", "owl"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("turtle"), "{err}");
}

#[test]
fn the_help_names_the_export() {
    let t = copy_of("track");
    let (code, out, _) = onto(&t.root, &["--help"]);
    assert_eq!(code, 0);
    holds(&out, "export --format turtle");
}
