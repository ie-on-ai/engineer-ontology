//! `datasets/*.json`: every record file is counted, and the records that a done case reads are
//! opened and judged. A record that no done case reads is not opened (design, section 6.9),
//! unless a command line names it.
//!
//! Of an opened record: `name` is text, and the fields this tool added are judged where they
//! are present. Every other field is free in this stage.

use super::file_names;
use crate::model::{Publish, Record, Repo};
use crate::problem::Problem;
use crate::reader::{self, Sink};
use std::path::Path;

const ACCESS: [(&str, &str); 3] = [("open", "open"), ("sign-in", "sign-in"), ("by-hand", "by-hand")];
const DECISION: [(&str, &str); 3] = [("yes", "yes"), ("no", "no"), ("undecided", "undecided")];

pub fn load(root: &Path, repo: &mut Repo, problems: &mut Vec<Problem>) {
    repo.record_files = file_names(&root.join("datasets"))
        .iter()
        .filter(|name| !name.ends_with(super::signals::SUFFIX))
        .filter_map(|name| name.strip_suffix(".json"))
        .map(str::to_string)
        .collect();
    let mut read: Vec<String> = repo.cases.iter().flat_map(|case| case.records_read()).map(str::to_string).collect();
    read.sort();
    read.dedup();
    for name in read.iter().filter(|name| repo.record_files.contains(name)) {
        if let Some(record) = read_record(root, name, problems) {
            repo.records.push(record);
        }
    }
}

/// A record that a command line names, opened on request whether or not a done case reads it,
/// and read as a record of a done case is.
pub fn named(root: &Path, name: &str, problems: &mut Vec<Problem>) -> Option<Record> {
    read_record(root, name, problems)
}

fn read_record(root: &Path, name: &str, problems: &mut Vec<Problem>) -> Option<Record> {
    let rel = format!("datasets/{name}.json");
    let top = reader::read_object(root, &rel, problems)?;
    let mut sink = Sink::new(&rel, problems);
    let sink = &mut sink;

    let declared_name = reader::text(&top, "name", "", sink);
    let access = top.get("access").and_then(|v| reader::as_word(v, "access", &ACCESS, sink));
    let fetch_note = top.get("fetch_note").and_then(|v| reader::as_text(v, "fetch_note", sink));
    let licence = top.get("licence").and_then(|v| reader::as_text_not_blank(v, "licence", sink));
    let shape = top.get("shape").and_then(|v| reader::as_list_of_text(v, "shape", sink));
    let listing_holds_outcome = top.get("listing_holds_outcome").and_then(|v| reader::as_true_or_false(v, "listing_holds_outcome", sink));
    let publish = top.get("publish").and_then(|v| reader::as_object(v, "publish", sink)).and_then(|publish| {
        let decision = reader::word(publish, "decision", "publish", &DECISION, sink);
        let date = publish.get("date").and_then(|v| reader::as_text(v, "publish.date", sink));
        let note = publish.get("note").and_then(|v| reader::as_text(v, "publish.note", sink));
        Some(Publish { decision: decision?.to_string(), date, note })
    });
    if let Some(manifest) = top.get("manifest").and_then(|v| reader::as_object(v, "manifest", sink)) {
        reader::text(manifest, "rel_path", "manifest", sink);
        reader::text(manifest, "sha256", "manifest", sink);
    }

    if sink.added() > 0 {
        return None;
    }
    Some(Record {
        name: name.to_string(),
        declared_name: declared_name?,
        title: top.get("title").and_then(|v| v.as_str()).map(str::to_string),
        access: access.map(str::to_string),
        fetch_note,
        licence,
        publish,
        shape,
        listing_holds_outcome,
    })
}
