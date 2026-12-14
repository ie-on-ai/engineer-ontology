//! `onto sql`: one read-only statement on the index, printed as text or JSON.

mod common;

use common::{copy_of, edit, onto};

fn indexed() -> common::Scratch {
    let copy = copy_of("track");
    let (code, out, err) = onto(&copy.root, &["index"]);
    assert_eq!(code, 0, "{out}{err}");
    copy
}

#[test]
fn rows_as_text() {
    let copy = indexed();
    let (code, out, err) = onto(&copy.root, &["sql", "SELECT id, under FROM item WHERE list = 'steps' ORDER BY ord"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "id\tunder\nstate\t[0]\nsolve\t[0]\ncheck\t[1]\n", ""));
}

#[test]
fn rows_as_json() {
    let copy = indexed();
    let (code, out, err) = onto(&copy.root, &["sql", "--json", "SELECT id, under FROM item WHERE list = 'steps' ORDER BY ord"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.ends_with("]\n"));
    let rows: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 3);
    assert_eq!(rows[0], serde_json::json!({"id": "state", "under": "[0]"}));
    let (code, out, err) = onto(&copy.root, &["sql", "--json", "SELECT n FROM count WHERE name = 'cards.{}' AND split = 'lp'"]);
    assert_eq!(code, 0, "{err}");
    let rows: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(rows, serde_json::json!([{"n": 2}]));
    let (_, out, _) = onto(&copy.root, &["sql", "--json", "SELECT NULL AS a, 1.5 AS b, x'0aFf' AS c"]);
    let rows: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(rows, serde_json::json!([{"a": null, "b": 1.5, "c": "0aff"}]));
}

#[test]
fn a_teaching_question() {
    let copy = indexed();
    let (code, out, err) =
        onto(&copy.root, &["sql", "SELECT record FROM link WHERE list = 'concepts' AND value = 'dual-value' ORDER BY record"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "record\ncards/01.json\ncards/02.json\n", ""));
}

#[test]
fn one_statement() {
    let copy = indexed();
    let (code, out, _) = onto(&copy.root, &["sql", "SELECT 1; "]);
    assert_eq!((code, out.as_str()), (0, "1\n1\n"));
    let (code, out, err) = onto(&copy.root, &["sql", "SELECT 1; SELECT 2"]);
    assert_eq!((code, out.as_str(), err.as_str()), (1, "", "onto: one statement at a time\n"));
    for blank in ["  ", "", " ; "] {
        let (code, out, err) = onto(&copy.root, &["sql", blank]);
        assert_eq!((code, out.as_str(), err.as_str()), (1, "", "onto: no statement\n"), "{blank:?}");
    }
}

#[test]
fn nothing_is_written() {
    let copy = indexed();
    let (code, out, err) = onto(&copy.root, &["sql", "DELETE FROM record"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.starts_with("onto: sql: "), "{err}");
    let (code, out, _) = onto(&copy.root, &["sql", "SELECT count(*) FROM record"]);
    assert_eq!((code, out.as_str()), (0, "count(*)\n3\n"));
    let index = copy.root.join(".onto/index.sqlite");
    let before = std::fs::read(&index).unwrap();
    let out_db = copy.root.join("out.db");
    for sql in [
        format!("VACUUM INTO '{}'", out_db.display()),
        "PRAGMA writable_schema = 1".to_string(),
        format!("ATTACH DATABASE '{}' AS x", index.display()),
        "DETACH DATABASE x".to_string(),
    ] {
        let (code, out, err) = onto(&copy.root, &["sql", &sql]);
        assert_eq!((code, out.as_str(), err.as_str()), (1, "", "onto: sql: only a statement that reads is run\n"), "{sql}");
    }
    assert!(!out_db.exists());
    assert_eq!(std::fs::read(&index).unwrap(), before);
    let (code, out, _) = onto(&copy.root, &["sql", "SELECT count(*) FROM record"]);
    assert_eq!((code, out.as_str()), (0, "count(*)\n3\n"));
    let (code, out, err) = onto(&copy.root, &["sql", "SELECT name FROM pragma_table_info('record') ORDER BY cid"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("name\npath\n"), "{out}");
    let (code, out, err) = onto(&copy.root, &["sql", "PRAGMA table_info(record)"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\tpath\t"), "{out}");
    let (code, _, err) = onto(&copy.root, &["sql", "SELECT nonsense FROM nowhere"]);
    assert_eq!(code, 1);
    assert!(err.starts_with("onto: sql: "), "{err}");
}

#[test]
fn text_is_escaped() {
    let copy = indexed();
    let (code, out, _) = onto(&copy.root, &["sql", "SELECT 'a' || char(9) || 'b' AS t"]);
    assert_eq!((code, out.as_str()), (0, "t\na\\tb\n"));
    let (_, out, _) =
        onto(&copy.root, &["sql", r"SELECT '\' || char(10) || char(13) || NULL || 'x' AS t, NULL AS n, 2.5 AS r, x'0aFf' AS b"]);
    assert_eq!(out, "t\tn\tr\tb\n\t\t2.5\t0aff\n");
    let (_, out, _) = onto(&copy.root, &["sql", r"SELECT '\' || char(10) || char(13) || 'x' AS t"]);
    assert_eq!(out, "t\n\\\\\\n\\rx\n");
}

#[test]
fn stale_is_refused() {
    let copy = indexed();
    edit(&copy.root, "cards/02.json", |v| v["title"] = serde_json::json!("changed title"));
    let (code, out, err) = onto(&copy.root, &["sql", "SELECT 1"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("changed: cards/02.json\n") && err.ends_with("stale, run onto index\n"), "{err}");
    let (code, out, err) = onto(&copy.root, &["sql", "--stale-ok", "SELECT 1"]);
    assert_eq!((code, out.as_str()), (0, "1\n1\n"));
    assert!(err.contains("changed: cards/02.json\n") && err.ends_with("stale, run onto index\n"), "{err}");
}

#[test]
fn no_index_is_refused() {
    let copy = copy_of("track");
    let (code, out, err) = onto(&copy.root, &["sql", "--stale-ok", "SELECT 1"]);
    assert_eq!((code, out.as_str(), err.as_str()), (1, "", "no index, run onto index\n"));
}

#[test]
fn with_another_repository() {
    let copy = indexed();
    let other = indexed();
    let with = format!("other={}", other.root.display());
    let (code, out, err) = onto(&copy.root, &["sql", "--with", &with, "SELECT count(*) FROM other.record"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "count(*)\n3\n", ""));

    let (code, out, err) = onto(&copy.root, &["sql", "--with", &format!("1x={}", other.root.display()), "SELECT 1"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(err, format!("onto: --with 1x={}: NAME is a letter or _, then letters, digits or _\n", other.root.display()));
    let (code, _, err) = onto(&copy.root, &["sql", "--with", &format!("main={}", other.root.display()), "SELECT 1"]);
    assert_eq!(code, 1);
    assert!(err.contains("NAME is a letter or _"), "{err}");

    let nowhere = copy.root.join("nowhere");
    let (code, _, err) = onto(&copy.root, &["sql", "--with", &format!("o={}", nowhere.display()), "SELECT 1"]);
    assert_eq!((code, err), (1, format!("onto: --with o: no ontology.json in {}\n", nowhere.display())));

    // The attached index is checked as well, and its lines carry its root.
    edit(&other.root, "cards/02.json", |v| v["title"] = serde_json::json!("moved"));
    let (code, _, err) = onto(&copy.root, &["sql", "--with", &with, "SELECT 1"]);
    assert_eq!(code, 1);
    let prefix = format!("{}: ", other.root.display());
    assert!(
        err.contains(&format!("{prefix}changed: cards/02.json\n")) && err.contains(&format!("{prefix}stale, run onto index\n")),
        "{err}"
    );
    let (code, out, _) = onto(&copy.root, &["sql", "--stale-ok", "--with", &with, "SELECT count(*) FROM other.record"]);
    assert_eq!((code, out.as_str()), (0, "count(*)\n3\n"));
}

#[test]
fn same_as_joins_two_repositories_that_name_things_differently() {
    let here = copy_of("track");
    edit(&here.root, "lists/families.json", |v| {
        v[0]["same_as"] = serde_json::json!(["std:LP"]);
        v[1]["same_as"] = serde_json::json!(["std:G"]);
    });
    let other = copy_of("track");
    edit(&other.root, "lists/families.json", |v| {
        v[0]["same_as"] = serde_json::json!(["https://example.org/b/lp", "std:LP"]);
        v[2]["same_as"] = serde_json::json!(["std:G"]);
    });
    for root in [&here.root, &other.root] {
        assert_eq!(onto(root, &["write"]).0, 0);
        let (code, out, err) = onto(root, &["index"]);
        assert_eq!(code, 0, "{out}{err}");
    }
    let with = format!("other={}", other.root.display());
    let query = "SELECT a.id AS here, b.id AS there, a.target FROM same_as AS a JOIN other.same_as AS b \
                 ON a.list = b.list AND a.target = b.target WHERE a.list = 'families' ORDER BY a.target";
    let (code, out, err) = onto(&here.root, &["sql", "--with", &with, query]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "here\tthere\ttarget\ngraph\tqueue\tstd:G\nlp\tlp\tstd:LP\n", ""));
}

#[test]
fn a_path_with_odd_characters_attaches() {
    let copy = indexed();
    let odd = common::empty("odd");
    // `?` cannot be in a file name on Windows; `#` and `%` need percent-encoding as well.
    let home = odd.root.join(if cfg!(windows) { "a#b%c d" } else { "a?b#c%d" });
    let from = copy_of("track");
    // Copy the indexed track into a folder whose name needs percent-encoding.
    let (code, ..) = onto(&from.root, &["index"]);
    assert_eq!(code, 0);
    std::fs::create_dir_all(home.join(".onto")).unwrap();
    std::fs::copy(from.root.join("ontology.json"), home.join("ontology.json")).unwrap();
    for dir in ["cards", "lists", "notes"] {
        std::fs::create_dir_all(home.join(dir)).unwrap();
        for e in std::fs::read_dir(from.root.join(dir)).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                std::fs::copy(e.path(), home.join(dir).join(e.file_name())).unwrap();
            }
        }
    }
    std::fs::copy(from.root.join("catalog.md"), home.join("catalog.md")).unwrap();
    std::fs::copy(from.root.join(".onto/index.sqlite"), home.join(".onto/index.sqlite")).unwrap();
    let (code, out, err) =
        onto(&copy.root, &["sql", "--stale-ok", "--with", &format!("odd={}", home.display()), "SELECT count(*) FROM odd.record"]);
    assert_eq!((code, out.as_str()), (0, "count(*)\n3\n"), "{err}");
}

#[test]
fn json_refuses_a_column_named_twice() {
    let copy = indexed();
    let q = "SELECT u.id, i.id FROM item AS u, item AS i LIMIT 1";
    let (code, out, err) = onto(&copy.root, &["sql", "--json", q]);
    assert_eq!((code, out.as_str(), err.as_str()), (1, "", "onto: sql: the column id is named twice, rename one with AS\n"));
    let (code, out, _) = onto(&copy.root, &["sql", q]);
    assert_eq!(code, 0);
    assert!(out.starts_with("id\tid\n"), "{out}");
}
