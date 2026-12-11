//! `onto write` and the documents' part of `onto check`, on copies of the fixture `track`: the
//! generated text, the pins, and the markers, in their exact words.

mod common;
use common::{copy_of, edit, onto, put};
use serde_json::json;
use std::fs;
use std::path::Path;

const NOT_JUDGED: &str = "onto: the generated text and the pinned numbers were not judged, because a file does not read\n";

/// The fixture's `catalog.md`, as the plan gives it.
fn the_fixture_s_catalog() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/track/catalog.md");
    fs::read_to_string(path).unwrap()
}

fn catalog(root: &Path) -> String {
    fs::read_to_string(root.join("catalog.md")).unwrap()
}

/// Line `n` of the copy's `catalog.md`, counted from 1, without its line end.
fn catalog_line(root: &Path, n: usize) -> String {
    catalog(root).lines().nth(n - 1).unwrap_or_else(|| panic!("no line {n}")).to_string()
}

/// The copy's `catalog.md` with each line changed by `f`; a line `f` maps to `None` is dropped.
fn edit_catalog(root: &Path, f: impl Fn(&str) -> Option<String>) {
    let text: String = catalog(root).split_inclusive('\n').filter_map(f).collect();
    put(root, "catalog.md", &text);
}

#[test]
fn the_track_is_up_to_date() {
    let t = copy_of("track");
    assert_eq!(onto(&t.root, &["write", "--check"]), (0, "generated text is up to date\n".into(), String::new()));
    assert_eq!(onto(&t.root, &["write"]), (0, "nothing to write\n".into(), String::new()));
    assert_eq!(catalog(&t.root), the_fixture_s_catalog());
}

#[test]
fn each_block_is_written_as_the_fixture_has_it() {
    let t = copy_of("track");
    let mut inside = false;
    let mut text = String::new();
    for line in the_fixture_s_catalog().split_inclusive('\n') {
        if line.starts_with("<!-- or:end ") {
            inside = false;
        }
        if !inside {
            text.push_str(line);
        }
        if line.starts_with("<!-- or:begin ") {
            inside = true;
            text.push_str("x\n");
        }
    }
    put(&t.root, "catalog.md", &text);
    assert_eq!(text.matches("\nx\n").count(), 3, "{text}");

    let stale = [
        "catalog.md: or:begin counts: stale, run onto write\n",
        "catalog.md: or:begin list:families: stale, run onto write\n",
        "catalog.md: or:begin table:lp: stale, run onto write\n",
    ];
    assert_eq!(onto(&t.root, &["check"]), (1, stale.concat(), String::new()));
    assert_eq!(onto(&t.root, &["write", "--check"]), (1, "would change: catalog.md\n".into(), String::new()));
    assert_eq!(catalog(&t.root), text, "--check writes nothing");
    assert_eq!(onto(&t.root, &["write"]), (0, "wrote catalog.md\n".into(), String::new()));
    assert_eq!(catalog(&t.root), the_fixture_s_catalog());
    assert_eq!(onto(&t.root, &["check"]), (0, "books ok (3 records, 5 lists, 6 uses)\n".into(), String::new()));
}

#[test]
fn a_table_follows_its_records() {
    let t = copy_of("track");
    edit(&t.root, "cards/02.json", |v| v["title"] = json!("How far a dual price holds"));
    assert_eq!(onto(&t.root, &["check"]), (1, "catalog.md: or:begin table:lp: stale, run onto write\n".into(), String::new()));
    assert_eq!(onto(&t.root, &["write"]), (0, "wrote catalog.md\n".into(), String::new()));
    assert_eq!(catalog_line(&t.root, 12), "| 2 | How far a dual price holds | Solver A | `examples/02-range` |");
    assert_eq!(onto(&t.root, &["write"]), (0, "nothing to write\n".into(), String::new()));
}

#[test]
fn a_cell_escapes_and_keeps_korean() {
    let t = copy_of("track");
    edit(&t.root, "cards/02.json", |v| v["title"] = json!("쌍대 | 범위 \\ 끝"));
    assert_eq!(onto(&t.root, &["write"]), (0, "wrote catalog.md\n".into(), String::new()));
    assert_eq!(catalog_line(&t.root, 12), "| 2 | 쌍대 \\| 범위 \\\\ 끝 | Solver A | `examples/02-range` |");
    assert_eq!(onto(&t.root, &["check"]).0, 0);
}

#[test]
fn a_pin_that_moved() {
    let t = copy_of("track");
    let third = fs::read_to_string(t.root.join("cards/03.json")).unwrap();
    put(&t.root, "cards/04.json", &third);
    edit(&t.root, "cards/04.json", |v| v["number"] = json!(4));
    let pin = "catalog.md: line 3: or:expect cards: the text was written for 3, the count is now 4\n";
    let stale = "catalog.md: or:begin counts: stale, run onto write\n";
    assert_eq!(onto(&t.root, &["check"]), (1, format!("{pin}{stale}"), String::new()));
    // A pin that moved stops no write: its sentence is mended by hand.
    assert_eq!(onto(&t.root, &["write"]), (0, "wrote catalog.md\n".into(), String::new()));
    assert_eq!(onto(&t.root, &["check"]), (1, pin.into(), String::new()));
}

#[test]
fn pin_faults() {
    let t = copy_of("track");
    edit_catalog(&t.root, |line| {
        Some(if line.starts_with("<!-- or:expect ") { "<!-- or:expect cards=x nothing=1 cards -->\n".into() } else { line.into() })
    });
    assert_eq!(catalog_line(&t.root, 3), "<!-- or:expect cards=x nothing=1 cards -->");
    let want = [
        "catalog.md: line 3: or:expect cards: \"x\" is not a whole number\n",
        "catalog.md: line 3: or:expect nothing: no such count\n",
        "catalog.md: line 3: or:expect: \"cards\" is not written as name=number\n",
    ];
    assert_eq!(onto(&t.root, &["check"]), (1, want.concat(), String::new()));
}

#[test]
fn an_unknown_block() {
    let t = copy_of("track");
    let text = the_fixture_s_catalog() + "<!-- or:begin table:nope -->\n<!-- or:end table:nope -->\n";
    put(&t.root, "catalog.md", &text);
    let want = "catalog.md: or:begin table:nope: unknown block, the known ones are counts, list:families, list:tools, list:concepts, \
                list:steps, list:cards and table:lp\n";
    assert_eq!(onto(&t.root, &["check"]), (1, want.into(), String::new()));
    assert_eq!(onto(&t.root, &["write"]), (1, want.into(), String::new()));
    assert_eq!(onto(&t.root, &["write", "--check"]), (1, want.into(), String::new()));
    assert_eq!(catalog(&t.root), text);
}

#[test]
fn a_broken_marker_stops_the_write() {
    let t = copy_of("track");
    // The books move too, so that `onto write` would have a change to make.
    edit(&t.root, "cards/02.json", |v| v["title"] = json!("How far a dual price holds"));
    edit_catalog(&t.root, |line| (line != "<!-- or:end counts -->\n").then(|| line.to_string()));
    let text = catalog(&t.root);
    let n = text.lines().position(|line| line == "<!-- or:begin counts -->").unwrap() + 1;
    assert_eq!(n, 27);
    let want = format!("catalog.md: line {n}: or:begin counts is never closed\n");
    assert_eq!(onto(&t.root, &["check"]), (1, want.clone(), String::new()));
    assert_eq!(onto(&t.root, &["write"]), (1, want.clone(), String::new()));
    assert_eq!(onto(&t.root, &["write", "--check"]), (1, want, String::new()));
    assert_eq!(catalog(&t.root), text);
}

#[test]
fn a_list_of_records_has_one_column() {
    let t = copy_of("track");
    put(&t.root, "catalog.md", &(the_fixture_s_catalog() + "\n<!-- or:begin list:cards -->\n<!-- or:end list:cards -->\n"));
    assert_eq!(onto(&t.root, &["check"]), (1, "catalog.md: or:begin list:cards: stale, run onto write\n".into(), String::new()));
    assert_eq!(onto(&t.root, &["write"]), (0, "wrote catalog.md\n".into(), String::new()));
    let block = "<!-- or:begin list:cards -->\n| id |\n|---|\n| 01 |\n| 02 |\n| 03 |\n<!-- or:end list:cards -->\n";
    assert_eq!(catalog(&t.root), the_fixture_s_catalog() + "\n" + block);
}

#[test]
fn a_nested_list_shows_its_items_fields() {
    let t = copy_of("track");
    put(&t.root, "catalog.md", &(the_fixture_s_catalog() + "\n<!-- or:begin list:steps -->\n<!-- or:end list:steps -->\n"));
    assert_eq!(onto(&t.root, &["write"]), (0, "wrote catalog.md\n".into(), String::new()));
    let block = "<!-- or:begin list:steps -->\n| id | title |\n|---|---|\n| state | State the model |\n| solve | Solve it |\n\
                 | check | Check another way |\n<!-- or:end list:steps -->\n";
    assert!(catalog(&t.root).ends_with(block), "{}", catalog(&t.root));
}

#[test]
fn nothing_is_judged_while_a_file_does_not_read() {
    let t = copy_of("track");
    put(&t.root, "cards/01.json", "{");
    let (code, out, err) = onto(&t.root, &["check"]);
    assert_eq!((code, err.as_str()), (1, NOT_JUDGED));
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with("cards/01.json: file: not valid JSON ("), "{out}");
    assert!(out.lines().all(|line| !line.starts_with("catalog.md")), "{out}");
    assert_eq!(onto(&t.root, &["write"]), (1, out.clone(), String::new()));
    assert_eq!(onto(&t.root, &["write", "--check"]), (1, out, String::new()));
    assert_eq!(catalog(&t.root), the_fixture_s_catalog());
}

#[test]
fn a_broken_declaration_stops_the_write() {
    let t = copy_of("track");
    put(&t.root, "ontology.json", "{\"version\": 1}\n");
    assert_eq!(onto(&t.root, &["write"]), (1, "ontology.json: prefix: missing\n".into(), String::new()));
}

#[cfg(unix)]
#[test]
fn a_failed_write_is_said() {
    use std::os::unix::fs::PermissionsExt;
    let t = copy_of("track");
    edit(&t.root, "cards/02.json", |v| v["title"] = json!("How far a dual price holds"));
    // A folder that cannot be written to takes no temporary file, so the write fails.
    fs::set_permissions(&t.root, fs::Permissions::from_mode(0o555)).unwrap();
    let (code, out, err) = onto(&t.root, &["write"]);
    fs::set_permissions(&t.root, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.starts_with("onto: catalog.md: cannot be written (") && err.ends_with(")\n"), "{err}");
    assert_eq!(catalog(&t.root), the_fixture_s_catalog());
}

#[test]
fn a_document_outside_the_declaration_is_left_alone() {
    let t = copy_of("track");
    let text = "<!-- or:begin counts -->\nx\n<!-- or:end counts -->\n";
    put(&t.root, "notes/other.md", text);
    assert_eq!(onto(&t.root, &["check"]).0, 0);
    assert_eq!(onto(&t.root, &["write"]), (0, "nothing to write\n".into(), String::new()));
    assert_eq!(fs::read_to_string(t.root.join("notes/other.md")).unwrap(), text);
}

#[test]
fn a_declared_document_that_does_not_exist() {
    let t = copy_of("track");
    edit(&t.root, "ontology.json", |v| v["documents"]["include"] = json!(["catalogue.md"]));
    let before = catalog(&t.root);
    for args in [&["check"][..], &["write", "--check"][..], &["write"][..]] {
        let (code, out, _) = onto(&t.root, args);
        assert_eq!((code, out.as_str()), (1, "catalogue.md: document: missing\n"), "{args:?}");
    }
    assert_eq!(catalog(&t.root), before);
}
