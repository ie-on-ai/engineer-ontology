//! `onto index`: the books compiled into `.onto/index.sqlite`, read back with SQL.

mod common;

use common::{copy_of, edit, onto, put, remove};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

const WROTE: &str = "wrote .onto/index.sqlite: 3 records, 15 items, 17 links, 20 texts\n";

fn open(root: &Path) -> Connection {
    Connection::open_with_flags(root.join(".onto/index.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

fn strings(db: &Connection, sql: &str) -> Vec<String> {
    let mut stmt = db.prepare(sql).unwrap();
    stmt.query_map([], |row| row.get::<_, String>(0)).unwrap().map(|r| r.unwrap()).collect()
}

fn number(db: &Connection, sql: &str) -> i64 {
    db.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn the_track_indexes() {
    let copy = copy_of("track");
    let (code, out, err) = onto(&copy.root, &["index"]);
    assert_eq!((code, out.as_str()), (0, WROTE), "{err}");
    let db = open(&copy.root);
    assert_eq!(number(&db, "SELECT count(*) FROM text"), 20);
    assert_eq!(number(&db, "SELECT count(*) FROM text WHERE path = 'catalog.md'"), 4);
    assert_eq!(number(&db, "SELECT count(*) FROM text WHERE path = 'notes/dual.md'"), 2);
    assert_eq!(number(&db, "SELECT count(*) FROM text WHERE path LIKE 'cards/%'"), 14);
    let steps = strings(&db, "SELECT body FROM text WHERE heading = 'checks[0].step' AND path LIKE 'cards/%'");
    assert!(!steps.is_empty());
    assert!(!std::fs::read_dir(copy.root.join(".onto")).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("onto-")));
}

#[test]
fn meta_and_sources() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    let db = open(&copy.root);
    assert_eq!(strings(&db, "SELECT value FROM meta WHERE key = 'schema'"), ["2"]);
    assert_eq!(onto::index::SCHEMA, "2");
    let name = copy.root.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(strings(&db, "SELECT value FROM meta WHERE key = 'repository'"), [name]);
    assert_eq!(number(&db, "SELECT count(*) FROM source"), 10);
    assert_eq!(strings(&db, "SELECT path FROM source WHERE role = 'declaration'"), ["ontology.json"]);
    assert_eq!(number(&db, "SELECT count(*) FROM source WHERE role = 'list'"), 4);
    assert_eq!(number(&db, "SELECT count(*) FROM source WHERE role = 'record'"), 3);
    assert_eq!(strings(&db, "SELECT path FROM source WHERE role = 'text' ORDER BY path"), ["catalog.md", "notes/dual.md"]);
    assert_eq!(number(&db, "SELECT count(*) FROM source WHERE path = 'notes/drafts/skip.md'"), 0);
}

#[test]
fn items_and_links() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    let db = open(&copy.root);
    assert_eq!(strings(&db, "SELECT under FROM item WHERE list = 'steps' ORDER BY ord"), ["[0]", "[0]", "[1]"]);
    assert_eq!(number(&db, "SELECT count(*) FROM link WHERE on_list = 0"), 0);
    assert_eq!(strings(&db, "SELECT id FROM item_use WHERE list = 'concepts' AND records = 2"), ["dual-value"]);
}

#[test]
fn values_are_the_leaves() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    let db = open(&copy.root);
    assert_eq!(strings(&db, "SELECT value FROM value WHERE record = 'cards/02.json' AND path = '$.follows[0]'"), ["01"]);
}

#[test]
fn korean_is_found() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    let db = open(&copy.root);
    assert_eq!(strings(&db, "SELECT path FROM text WHERE text MATCH '\"가격만\"'"), ["notes/dual.md"]);
    assert_eq!(strings(&db, "SELECT heading FROM text WHERE body LIKE '%기저%'"), ["범위"]);
    assert_eq!(strings(&db, "SELECT heading FROM text WHERE heading LIKE '%범위%'"), ["범위"]);
}

#[test]
fn problems_go_into_the_index() {
    let copy = copy_of("track");
    edit(&copy.root, "cards/03.json", |v| v["family"] = "linear".into());
    let (code, out, _) = onto(&copy.root, &["index"]);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "cards/03.json: family: \"linear\" is not on lists/families.json\ncatalog.md: or:begin counts: stale, run onto write\n".to_string()
            + WROTE
    );
    let db = open(&copy.root);
    assert_eq!(number(&db, "SELECT count(*) FROM problem WHERE file = 'cards/03.json' AND field = 'family'"), 1);
    assert_eq!(number(&db, "SELECT count(*) FROM problem"), 2);
}

#[test]
fn a_broken_declaration_writes_nothing() {
    let copy = copy_of("track");
    put(&copy.root, "ontology.json", "{\"version\": 1}");
    let (code, _, _) = onto(&copy.root, &["index"]);
    assert_eq!(code, 1);
    assert!(!copy.root.join(".onto").exists());
}

#[test]
fn an_unwritable_index_says_so_and_leaves_nothing() {
    // `.onto` as a file: the folder cannot be made.
    let copy = copy_of("track");
    put(&copy.root, ".onto", "x");
    let (code, out, err) = onto(&copy.root, &["index"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.starts_with("onto: .onto/index.sqlite: cannot be written ("), "{err}");

    // `.onto/index.sqlite` as a folder: the build succeeds and the rename fails.
    let copy = copy_of("track");
    std::fs::create_dir_all(copy.root.join(".onto/index.sqlite")).unwrap();
    let (code, _, err) = onto(&copy.root, &["index"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.starts_with("onto: .onto/index.sqlite: cannot be written ("), "{err}");
    let left: Vec<String> =
        std::fs::read_dir(copy.root.join(".onto")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(!left.iter().any(|n| n.starts_with(".index.sqlite.onto-")), "{left:?}");
}

#[test]
fn the_repository_is_named_for_a_dot_root() {
    let copy = copy_of("track");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_onto"))
        .args(["--root", ".", "index"])
        .current_dir(&copy.root)
        .env_remove("ONTO_ROOT")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let db = open(&copy.root);
    let name = copy.root.canonicalize().unwrap().file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(strings(&db, "SELECT value FROM meta WHERE key = 'repository'"), [name]);
}

#[test]
fn sections_split_at_headings() {
    let got = onto::index::sections("intro\n\n# A\n\none\n\n## B\n```\n# not a heading\n```\n");
    let want: Vec<(String, String)> =
        [("", "intro"), ("A", "one"), ("B", "```\n# not a heading\n```")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(got, want);
}

const STALE: &str = "stale, run onto index\n";

#[test]
fn fresh_is_up_to_date() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    let (code, out, err) = onto(&copy.root, &["index", "--check"]);
    assert_eq!((code, out.as_str()), (0, "index is up to date\n"), "{err}");
}

#[test]
fn each_move_is_named() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    edit(&copy.root, "cards/02.json", |v| v["title"] = "Moved".into());
    let three = std::fs::read_to_string(copy.root.join("cards/03.json")).unwrap();
    put(&copy.root, "cards/04.json", &three);
    remove(&copy.root, "notes/dual.md");
    let catalog = std::fs::read_to_string(copy.root.join("catalog.md")).unwrap();
    put(&copy.root, "catalog.md", &catalog.replace("Three cards, two of them released.", "Three cards, two released."));
    let (code, out, err) = onto(&copy.root, &["index", "--check"]);
    let want = format!("added: cards/04.json\nremoved: notes/dual.md\nchanged: cards/02.json\nchanged: catalog.md\n{STALE}");
    assert_eq!((code, out), (1, want), "{err}");
}

#[test]
fn an_excluded_file_moves_nothing() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    put(&copy.root, "notes/drafts/skip.md", "# Draft\n\nchanged\n");
    let (code, out, _) = onto(&copy.root, &["index", "--check"]);
    assert_eq!((code, out.as_str()), (0, "index is up to date\n"));
}

#[test]
fn a_new_list_file_is_added() {
    let copy = copy_of("track");
    let tools = std::fs::read_to_string(copy.root.join("lists/tools.json")).unwrap();
    remove(&copy.root, "lists/tools.json");
    onto(&copy.root, &["index"]);
    put(&copy.root, "lists/tools.json", &tools);
    let (code, out, _) = onto(&copy.root, &["index", "--check"]);
    assert_eq!((code, out), (1, format!("added: lists/tools.json\n{STALE}")));
}

#[test]
fn another_schema_is_stale() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    let db = Connection::open(copy.root.join(".onto/index.sqlite")).unwrap();
    db.execute("UPDATE meta SET value = '0' WHERE key = 'schema'", []).unwrap();
    drop(db);
    let (code, out, _) = onto(&copy.root, &["index", "--check"]);
    assert_eq!((code, out), (1, format!("built by schema 0, this onto writes schema 2\n{STALE}")));
}

#[test]
fn another_onto_is_stale() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    let db = Connection::open(copy.root.join(".onto/index.sqlite")).unwrap();
    db.execute("UPDATE meta SET value = 'abc123' WHERE key = 'onto'", []).unwrap();
    drop(db);
    let (code, out, _) = onto(&copy.root, &["index", "--check"]);
    let want = format!("built by onto abc123, this is onto {}\n{STALE}", onto::index::onto_id());
    assert_eq!((code, out), (1, want));
}

#[test]
fn no_index() {
    let copy = copy_of("track");
    let (code, out, _) = onto(&copy.root, &["index", "--check"]);
    assert_eq!((code, out.as_str()), (1, "no index, run onto index\n"));
    assert!(!copy.root.join(".onto").exists());
    // A file that is no index counts as none.
    put(&copy.root, ".onto/index.sqlite", "not a database");
    let (code, out, _) = onto(&copy.root, &["index", "--check"]);
    assert_eq!((code, out.as_str()), (1, "no index, run onto index\n"));
}

#[test]
fn a_broken_declaration() {
    let copy = copy_of("track");
    onto(&copy.root, &["index"]);
    put(&copy.root, "ontology.json", "{\"version\": 1}");
    let (code, out, _) = onto(&copy.root, &["index", "--check"]);
    assert_eq!((code, out.as_str()), (1, "ontology.json does not read, run onto check\n"));
}

#[test]
fn an_index_of_unread_books_says_what_was_not_judged() {
    let copy = copy_of("track");
    put(&copy.root, "cards/03.json", "{ not json");
    let (code, _, err) = onto(&copy.root, &["index"]);
    assert_eq!(code, 1);
    assert_eq!(err, "onto: the generated text and the pinned numbers were not judged, because a file does not read\n");
}

#[test]
fn lists_uses_and_counts_have_their_rows() {
    let copy = copy_of("track");
    assert_eq!(onto(&copy.root, &["index"]).0, 0);
    let db = open(&copy.root);
    assert_eq!(number(&db, "SELECT count(*) FROM list"), 5);
    assert_eq!(
        strings(&db, "SELECT file || ' ' || id_path FROM list WHERE name = 'steps' AND records IS NULL"),
        ["lists/steps.json [].steps[].id"]
    );
    assert_eq!(number(&db, "SELECT count(*) FROM list WHERE name = 'cards' AND records = 'card' AND file IS NULL AND id_path IS NULL"), 1);
    assert_eq!(number(&db, "SELECT count(*) FROM use"), 6);
    assert_eq!(
        strings(&db, "SELECT when_field || ' ' || when_value FROM use WHERE pattern = 'cards/*.json' AND field_path = 'checks[id].step'"),
        ["status \"released\""]
    );
    assert_eq!(number(&db, "SELECT count(*) FROM use WHERE when_field IS NOT NULL"), 1);
    assert_eq!(number(&db, "SELECT count(*) FROM count WHERE name = 'cards.{}' AND split = 'queue' AND n = 0"), 1);
}

#[test]
fn same_as_has_its_rows() {
    let copy = copy_of("track");
    edit(&copy.root, "lists/families.json", |v| {
        v[0]["same_as"] = serde_json::json!(["std:LP", "https://example.org/lp"]);
        v[1]["same_as"] = serde_json::json!(["std:G"]);
    });
    edit(&copy.root, "lists/steps.json", |v| v[1]["steps"][0]["same_as"] = serde_json::json!(["urn:x:check"]));
    // The generated list table takes its columns from the first item, so it moves too.
    assert_eq!(onto(&copy.root, &["write"]).0, 0);
    let (code, out, err) = onto(&copy.root, &["index"]);
    assert_eq!((code, out.as_str()), (0, WROTE), "{err}");
    let db = open(&copy.root);
    assert_eq!(
        strings(&db, "SELECT list || ' ' || id || ' ' || target FROM same_as ORDER BY list, id, target"),
        ["families graph std:G", "families lp https://example.org/lp", "families lp std:LP", "steps check urn:x:check"]
    );
    // Without any same_as, the table is there and empty.
    let plain = copy_of("track");
    onto(&plain.root, &["index"]);
    assert_eq!(number(&open(&plain.root), "SELECT count(*) FROM same_as"), 0);
}

#[test]
fn a_shared_same_as_target_is_a_note_and_both_rows_stay() {
    let copy = copy_of("track");
    edit(&copy.root, "lists/families.json", |v| {
        v[0]["same_as"] = serde_json::json!(["std:M"]);
        v[1]["same_as"] = serde_json::json!(["std:M"]);
    });
    assert_eq!(onto(&copy.root, &["write"]).0, 0);
    let (code, out, err) = onto(&copy.root, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("note: lists/families.json: [1].same_as[0]: \"std:M\" is also the same_as of \"lp\"\n"), "{out}");
    onto(&copy.root, &["index"]);
    assert_eq!(strings(&open(&copy.root), "SELECT id FROM same_as WHERE target = 'std:M' ORDER BY id"), ["graph", "lp"]);
}
