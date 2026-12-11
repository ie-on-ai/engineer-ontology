//! `datasets/*.signals.json`: the signal dictionaries. A dictionary is not a record; it is
//! read and judged in form whether or not a done case reads its record.
//!
//! The kinds are checked through the declaration (`books`), not here.

use super::file_names;
use crate::model::{Dictionary, Repo, Signal};
use crate::problem::Problem;
use crate::reader::{self, Object, Sink};
use std::collections::BTreeSet;
use std::path::Path;

/// What a dictionary's file name ends with.
pub const SUFFIX: &str = ".signals.json";

const STATUS: [(&str, bool); 2] = [("draft", true), ("read", false)];
const TOP: [&str; 3] = ["status", "read_on", "signals"];
const ENTRY: [&str; 8] = ["column", "file", "count", "means", "kind", "unit", "rate", "source"];

pub fn load(root: &Path, repo: &mut Repo, problems: &mut Vec<Problem>) {
    repo.signal_files =
        file_names(&root.join("datasets")).iter().filter_map(|name| name.strip_suffix(SUFFIX)).map(str::to_string).collect();
    if repo.signal_files.is_empty() {
        return;
    }
    if !root.join("lists/signals.json").is_file() {
        problems.push(Problem::new("lists/signals.json", "file", "missing"));
    }
    for name in repo.signal_files.clone() {
        let rel = format!("datasets/{name}{SUFFIX}");
        if !repo.record_files.contains(&name) {
            problems.push(Problem::new(&rel, "file", format!("no record datasets/{name}.json")));
        }
        if let Some(dictionary) = read(root, &name, &rel, problems) {
            repo.dictionaries.push(dictionary);
        }
    }
}

fn read(root: &Path, name: &str, rel: &str, problems: &mut Vec<Problem>) -> Option<Dictionary> {
    let top = reader::read_object(root, rel, problems)?;
    let mut sink = Sink::new(rel, problems);
    let sink = &mut sink;
    reader::no_other_fields(&top, &TOP, "", sink);

    let draft = reader::word(&top, "status", "", &STATUS, sink);
    let read_on = match (top.get("read_on"), draft) {
        (Some(_), Some(true)) => {
            sink.add("read_on", "only with status read");
            None
        }
        (Some(value), _) => reader::as_date(value, "read_on", sink),
        (None, Some(false)) => {
            sink.add("read_on", "missing");
            None
        }
        (None, _) => None,
    };
    let signals = reader::present(&top, "signals", "", sink).and_then(|v| reader::as_list(v, "signals", sink)).and_then(|items| {
        if items.is_empty() {
            sink.add("signals", "is empty");
            return None;
        }
        let mut seen = BTreeSet::new();
        reader::objects(items, "signals", sink, |entry, at, sink| signal(entry, at, &mut seen, sink))
    });

    if sink.added() > 0 {
        return None;
    }
    Some(Dictionary { record: name.to_string(), draft: draft?, read_on, signals: signals? })
}

fn signal(entry: &Object, at: &str, seen: &mut BTreeSet<(String, Option<String>)>, sink: &mut Sink) -> Option<Signal> {
    reader::no_other_fields(entry, &ENTRY, at, sink);
    let column = reader::text_not_blank(entry, "column", at, sink);
    let file = entry.get("file").and_then(|v| reader::as_text_not_blank(v, &reader::at(at, "file"), sink));
    let count = entry.get("count").and_then(|v| reader::as_count(v, &reader::at(at, "count"), 2, sink));
    let means = reader::text_not_blank(entry, "means", at, sink);
    let kind = reader::text_not_blank(entry, "kind", at, sink);
    let unit = reader::text_not_blank(entry, "unit", at, sink);
    let rate = reader::text_not_blank(entry, "rate", at, sink);
    let source = reader::text_not_blank(entry, "source", at, sink);
    // An entry whose column or file has a form problem has said so; it is not judged again as a repeat.
    if let (Some(column), false) = (&column, entry.get("file").is_some() && file.is_none())
        && !seen.insert((column.clone(), file.clone()))
    {
        let what = match &file {
            Some(file) => format!("{column:?} in {file:?} is already used"),
            None => format!("{column:?} is already used"),
        };
        sink.add(reader::at(at, "column"), what);
    }
    Some(Signal { column: column?, file, count, means: means?, kind: kind?, unit: unit?, rate: rate?, source: source? })
}
