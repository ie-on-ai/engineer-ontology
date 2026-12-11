//! `trial/<case>/`: the agent trial's files, read for their shapes. Whether they agree with each
//! other and with the case's tags is for `trial::problems`. Only `ea trial` reads here.
//!
//! Every folder directly under `trial/` is a case, in name order; plain files beside the folders
//! or inside them are left alone. A file that is not there is None; a file that does not read
//! gives its problems and is None.

use crate::model::{Checklist, ChecklistItem, DroppedLine, Form, Key, Label, Source, TrialCase};
use crate::problem::Problem;
use crate::reader::{self, Sink};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

/// The two labels a plan is judged under, as the files write them.
const LABELS: [(&str, Label); 2] = [("X", Label::X), ("Y", Label::Y)];

/// The fields of a plan's form.
const FORM_FIELDS: [&str; 5] = ["methods", "hold_back", "goes_wrong", "faults_from", "hypotheses"];

/// The fewest characters of a key's salt.
const SALT_MIN: usize = 32;

pub fn read(root: &Path) -> (Vec<TrialCase>, Vec<Problem>) {
    let mut problems = Vec::new();
    let cases = folder_names(&root.join("trial")).into_iter().map(|id| read_case(root, id, &mut problems)).collect();
    (cases, problems)
}

/// The names of the folders in a folder, in name order. A folder that is not there has none.
fn folder_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names
}

fn read_case(root: &Path, id: String, problems: &mut Vec<Problem>) -> TrialCase {
    let there = |file: &str| {
        let rel = format!("trial/{id}/{file}");
        root.join(&rel).is_file().then_some(rel)
    };
    let checklist = there("checklist.json").and_then(|rel| read_checklist(root, &rel, problems));
    let forms = LABELS.map(|(name, _)| there(&format!("{name}/form.json")).and_then(|rel| read_form(root, &rel, problems)));
    let judgments = there("judgments.json").and_then(|rel| read_judgments(root, &rel, problems));
    let key = there("key.json").and_then(|rel| read_key(root, &rel, problems));
    let committed = there("key.sha256").and_then(|rel| read_committed(root, &rel, problems));
    TrialCase { id, checklist, forms, judgments, key, committed }
}

/// `checklist.json`: its items, and the review lines and rules that gave none.
fn read_checklist(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Checklist> {
    let top = reader::read_object(root, rel, problems)?;
    let mut sink = Sink::new(rel, problems);
    let sink = &mut sink;
    reader::no_other_fields(&top, &["items", "dropped"], "", sink);
    let items = reader::list(&top, "items", "", sink).and_then(|items| {
        reader::objects(items, "items", sink, |item, here, sink| {
            reader::no_other_fields(item, &["id", "text", "from"], here, sink);
            let id = reader::text_not_blank(item, "id", here, sink);
            let text = reader::text_not_blank(item, "text", here, sink);
            let from = reader::present(item, "from", here, sink).and_then(|value| source(value, &reader::at(here, "from"), sink));
            Some(ChecklistItem { id: id?, text: text?, from: from? })
        })
    });
    let dropped = reader::list(&top, "dropped", "", sink).and_then(|dropped| {
        reader::objects(dropped, "dropped", sink, |entry, here, sink| {
            reader::no_other_fields(entry, &["from", "why"], here, sink);
            let from = reader::present(entry, "from", here, sink).and_then(|value| source(value, &reader::at(here, "from"), sink));
            let why = reader::text_not_blank(entry, "why", here, sink);
            Some(DroppedLine { from: from?, why: why? })
        })
    });
    if sink.added() > 0 {
        return None;
    }
    Some(Checklist { items: items?, dropped: dropped? })
}

/// A `from`: an object with one field, `review` (a line counted from 1) or `rule` (an id).
fn source(value: &Value, field: &str, sink: &mut Sink) -> Option<Source> {
    let one = value.as_object().filter(|map| map.len() == 1);
    if let Some(map) = one {
        if let Some(line) = map.get("review") {
            return reader::as_count(line, &reader::at(field, "review"), 1, sink).map(|line| Source::Review(line as usize));
        }
        if let Some(rule) = map.get("rule") {
            return reader::as_text_not_blank(rule, &reader::at(field, "rule"), sink).map(Source::Rule);
        }
    }
    sink.add(field, "must have one field, review or rule");
    None
}

/// `X/form.json` or `Y/form.json`: the five fields, each there.
fn read_form(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Form> {
    let top = reader::read_object(root, rel, problems)?;
    let mut sink = Sink::new(rel, problems);
    let sink = &mut sink;
    reader::no_other_fields(&top, &FORM_FIELDS, "", sink);
    let methods = reader::list_of_text(&top, "methods", "", sink);
    let hold_back = reader::list_of_text(&top, "hold_back", "", sink);
    let goes_wrong = reader::list_of_text(&top, "goes_wrong", "", sink);
    let faults_from = reader::list_of_text(&top, "faults_from", "", sink);
    let hypotheses = reader::object_of_text(&top, "hypotheses", "", sink);
    if sink.added() > 0 {
        return None;
    }
    Some(Form { methods: methods?, hold_back: hold_back?, goes_wrong: goes_wrong?, faults_from: faults_from?, hypotheses: hypotheses? })
}

/// `judgments.json`: for X and for Y, each item's yes or no.
fn read_judgments(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<[Vec<(String, bool)>; 2]> {
    let top = reader::read_object(root, rel, problems)?;
    let mut sink = Sink::new(rel, problems);
    let sink = &mut sink;
    reader::no_other_fields(&top, &LABELS.map(|(name, _)| name), "", sink);
    let [x, y] = LABELS.map(|(name, _)| {
        let marks = reader::present(&top, name, "", sink).and_then(|value| reader::as_object(value, name, sink))?;
        let read: Vec<Option<(String, bool)>> =
            marks.iter().map(|(item, yes)| Some((item.clone(), reader::as_true_or_false(yes, &reader::at(name, item), sink)?))).collect();
        read.into_iter().collect::<Option<Vec<_>>>()
    });
    if sink.added() > 0 {
        return None;
    }
    Some([x?, y?])
}

/// `key.json`: which label had the look-up, and a salt, so that the hash committed before the key
/// was opened cannot be undone by trying the two labels.
fn read_key(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Key> {
    let top = reader::read_object(root, rel, problems)?;
    let bytes = std::fs::read(root.join(rel)).ok()?;
    let mut sink = Sink::new(rel, problems);
    let sink = &mut sink;
    reader::no_other_fields(&top, &["look_up", "salt"], "", sink);
    let look_up = reader::word(&top, "look_up", "", &LABELS, sink);
    let salt = reader::text(&top, "salt", "", sink);
    if salt.is_some_and(|salt| salt.chars().count() < SALT_MIN || !salt.chars().all(|c| c.is_ascii_hexdigit())) {
        sink.add("salt", format!("must be at least {SALT_MIN} hex characters"));
    }
    if sink.added() > 0 {
        return None;
    }
    Some(Key { look_up: look_up?, sha256: crate::hash::hex(&Sha256::digest(&bytes)) })
}

/// `key.sha256`: its first 64 characters, which must be a SHA-256 in lowercase hex. What follows
/// them, as the file name `sha256sum` writes, is not read.
fn read_committed(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<String> {
    let text = match std::fs::read_to_string(root.join(rel)) {
        Ok(text) => text,
        Err(e) => {
            problems.push(Problem::new(rel, "file", format!("cannot be read ({})", e.kind())));
            return None;
        }
    };
    let first: String = text.chars().take(64).collect();
    if crate::hash::is_sha256(&first) {
        return Some(first);
    }
    problems.push(Problem::new(rel, "hash", "not a SHA-256: 64 lowercase hex characters"));
    None
}
