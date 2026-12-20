//! The generated text: what `onto write` puts between a block's markers.
//!
//! Three kinds of block are known: `counts`, a Markdown list of every count; `list:NAME`, a
//! declared list as a table; and `table:NAME`, a declared table of records. Each text is empty or
//! ends in a line end.

use std::cmp::Ordering;

use frame::table::{ESCAPED, row};
use serde_json::Value;

use crate::books::{Books, List, Record};
use crate::counts::Counts;
use crate::declaration::TableDecl;

/// Each known block's name and text: `counts`, then `list:NAME` for each list, then `table:NAME`
/// for each table, in the declaration's order.
pub fn bodies(books: &Books, counts: &Counts) -> Vec<(String, String)> {
    let mut out = vec![("counts".to_string(), counts_block(counts))];
    out.extend(books.lists.iter().map(|list| (format!("list:{}", list.name), list_table(list))));
    out.extend(books.decl.tables.iter().map(|table| (format!("table:{}", table.name), records_table(books, table))));
    out
}

/// One line `- NAME: N` per value, in name order.
fn counts_block(counts: &Counts) -> String {
    counts.values.iter().map(|(name, n)| format!("- {name}: {n}\n")).collect()
}

/// A header row, then `|`, then `---|` once per column.
fn header(titles: &[String]) -> String {
    format!("{}|{}\n", row(titles, ESCAPED), "---|".repeat(titles.len()))
}

/// A value as a cell shows it: a string as itself, `null` empty, any other value its JSON text.
fn shown(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A list's items as a table. The columns are the keys of the first item's body, in their order;
/// a list of records, or one whose first item is not an object, has the single column `id`.
fn list_table(list: &List) -> String {
    let keys: Vec<String> = match list.items.first().and_then(|item| item.body.as_ref()) {
        Some(Value::Object(map)) => map.keys().cloned().collect(),
        _ => vec!["id".to_string()],
    };
    let mut items: Vec<_> = list.items.iter().collect();
    items.sort_by_key(|item| item.ord);
    let mut out = header(&keys);
    for item in items {
        let cells: Vec<String> = match &item.body {
            Some(Value::Object(map)) => keys.iter().map(|key| map.get(key).map(shown).unwrap_or_default()).collect(),
            _ => keys.iter().map(|key| if key == "id" { item.id.clone() } else { String::new() }).collect(),
        };
        out.push_str(&row(&cells, ESCAPED));
    }
    out
}

/// A declared table: the records of its kind that pass `where`, in its order, one cell a column.
fn records_table<'b>(books: &'b Books, table: &TableDecl) -> String {
    // Each row with its order value, found once: the first value `order` reaches.
    let order_of = |r: &'b Record| table.order.as_ref().and_then(|order| order.reach(&r.body).found.first().map(|at| at.value));
    let mut keyed: Vec<(Option<&Value>, &Record)> = books
        .records
        .iter()
        .filter(|r| r.kind == table.kind)
        .filter(|r| {
            table.filter.as_ref().is_none_or(|(field, equals)| {
                let reach = field.reach(&r.body);
                reach.found.len() == 1 && reach.found[0].value == equals
            })
        })
        .map(|r| (order_of(r), r))
        .collect();
    match &table.order {
        Some(_) => keyed.sort_by(|(x, a), (y, b)| by_value(*x, *y).then_with(|| a.path.cmp(&b.path))),
        None => keyed.sort_by(|(_, a), (_, b)| a.id.cmp(&b.id).then_with(|| a.path.cmp(&b.path))),
    }
    // For each column with `list` and `show`: the list, and the field of its items to show.
    let shows: Vec<Option<(&List, &str)>> = table
        .columns
        .iter()
        .map(|column| {
            let (list, field) = column.show.as_ref()?;
            books.lists.iter().find(|l| &l.name == list).map(|l| (l, field.as_str()))
        })
        .collect();
    let titles: Vec<String> = table.columns.iter().map(|c| c.title.clone()).collect();
    let mut out = header(&titles);
    for (_, record) in keyed {
        let cells: Vec<String> = table
            .columns
            .iter()
            .zip(&shows)
            .map(|(column, show)| {
                let values: Vec<String> = column
                    .field
                    .reach(&record.body)
                    .found
                    .iter()
                    .map(|at| {
                        let text = match (at.value, show) {
                            (Value::String(id), Some((list, field))) => shown_on(list, id, field).unwrap_or_else(|| id.clone()),
                            (value, _) => shown(value),
                        };
                        // An empty value stays empty: two backticks alone are not code.
                        if column.code && !text.is_empty() { format!("`{text}`") } else { text }
                    })
                    .collect();
                values.join(", ")
            })
            .collect();
        out.push_str(&row(&cells, ESCAPED));
    }
    out
}

/// The `field` of the body of the item `id` on `list`, when that is a string.
fn shown_on(list: &List, id: &str, field: &str) -> Option<String> {
    let item = list.items.iter().find(|item| item.id == id)?;
    match item.body.as_ref()?.get(field)? {
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// The order of two rows' values: numbers before strings, numbers by value, strings in byte
/// order, and any other value, or none, last.
fn by_value(a: Option<&Value>, b: Option<&Value>) -> Ordering {
    fn rank(v: Option<&Value>) -> u8 {
        match v {
            Some(Value::Number(_)) => 0,
            Some(Value::String(_)) => 1,
            _ => 2,
        }
    }
    match (a, b) {
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64().unwrap_or(f64::NAN).total_cmp(&y.as_f64().unwrap_or(f64::NAN)),
        (Some(Value::String(x)), Some(Value::String(y))) => x.as_bytes().cmp(y.as_bytes()),
        _ => rank(a).cmp(&rank(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{books, counts, declaration};
    use serde_json::json;
    use std::path::PathBuf;

    fn track() -> Books {
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/track"));
        books::read(&root, declaration::read(&root).expect("the track's declaration reads"))
    }

    #[test]
    fn the_known_blocks_in_order_each_ending_in_a_line_end() {
        let books = track();
        let counts = counts::count(&books);
        let got = bodies(&books, &counts);
        let names: Vec<&str> = got.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["counts", "list:families", "list:tools", "list:concepts", "list:steps", "list:cards", "table:lp"]);
        for (name, text) in &got {
            assert!(text.is_empty() || text.ends_with('\n'), "{name}: {text:?}");
        }
        assert_eq!(
            got[3].1,
            "| id | title | family |\n|---|---|---|\n| dual-value | Dual value | lp |\n| range | Range of a dual value | lp |\n| cut | Minimum cut | graph |\n"
        );
    }

    #[test]
    fn values_order_numbers_then_strings_then_the_rest() {
        let (one, two, a, b) = (json!(1), json!(2.5), json!("a"), json!("b"));
        assert_eq!(by_value(Some(&one), Some(&two)), Ordering::Less);
        assert_eq!(by_value(Some(&two), Some(&a)), Ordering::Less);
        assert_eq!(by_value(Some(&a), Some(&b)), Ordering::Less);
        assert_eq!(by_value(Some(&b), None), Ordering::Less);
        assert_eq!(by_value(Some(&json!(true)), Some(&b)), Ordering::Greater);
        assert_eq!(by_value(None, Some(&json!(null))), Ordering::Equal);
    }

    /// A made-up folder with a table over three runs: an order that mixes kinds, a cell that joins
    /// a number, `null`, a boolean and an object, an id that is not on its list, and an empty code.
    #[test]
    fn a_table_orders_and_shows_every_kind_of_value() {
        let root = std::env::temp_dir().join(format!("onto-generate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let files = [
            (
                "ontology.json",
                r#"{"version": 1, "prefix": "or",
                  "records": [{"kind": "run", "files": "runs/*.json", "id": "file"}],
                  "lists": [{"name": "solvers", "file": "lists/solvers.json", "ids": "[].id"}],
                  "tables": [{"name": "t", "records": "run", "order": "rank",
                    "columns": [{"title": "Run", "field": "rank"},
                                {"title": "Solvers", "field": "solvers[]", "list": "solvers", "show": "title"},
                                {"title": "Seen", "field": "seen[]"},
                                {"title": "Folder", "field": "folder", "code": true}]}]}"#,
            ),
            ("lists/solvers.json", r#"[{"id": "simplex", "title": "Simplex"}, {"id": "dual", "title": 7}]"#),
            ("runs/a.json", r#"{"rank": "b", "solvers": ["simplex", "nope"], "seen": [1, null, true, {"k": "v"}], "folder": "x"}"#),
            ("runs/b.json", r#"{"rank": 10, "solvers": ["dual"], "seen": [], "folder": ""}"#),
            ("runs/c.json", r#"{"solvers": [], "folder": null}"#),
            ("runs/d.json", r#"{"rank": 2}"#),
        ];
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let books = books::read(&root, declaration::read(&root).unwrap());
        let text = records_table(&books, &books.decl.tables[0]);
        assert_eq!(
            text,
            "| Run | Solvers | Seen | Folder |\n|---|---|---|---|\n\
             | 2 |  |  |  |\n\
             | 10 | dual |  |  |\n\
             | b | Simplex, nope | 1, , true, {\"k\":\"v\"} | `x` |\n\
             |  |  |  |  |\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
