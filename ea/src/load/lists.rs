//! `lists/*.json`: the seven name lists. Without a `lists/` folder there are none, and nothing
//! is asked. Once the folder is there, all seven files must be. Three more are read when they
//! are there: the signal kinds, the domains and the parts.
//!
//! Read here: that each file is a list of entries with exactly the fields of its kind. Every entry
//! with an id may also carry `same_as`, its other names; that key, like whether ids are unique, is
//! checked through the declaration (`books`). Whether a method's needs name real ticks is for the
//! cross-checks.

use crate::model::{Domain, Group, Item, Lists, Method, Part, Repo, ShapeQuestion};
use crate::problem::Problem;
use crate::reader::{self, Object, Sink};
use serde_json::Value;
use std::path::Path;

pub fn load(root: &Path, repo: &mut Repo, problems: &mut Vec<Problem>) {
    if !root.join("lists").is_dir() {
        return;
    }
    repo.lists = Some(Lists {
        equipment: read(root, "equipment", problems, group),
        goes_wrong: read(root, "goes-wrong", problems, item),
        methods: read(root, "methods", problems, method),
        data_shape: read(root, "data-shape", problems, shape_question),
        faults_from: read(root, "faults-from", problems, item),
        hold_back: read(root, "hold-back", problems, item),
        hypothesis_kinds: read(root, "hypothesis-kinds", problems, item),
        // Not one of the seven: read, strictly, only when the file is there.
        signals: if root.join("lists/signals.json").is_file() { read(root, "signals", problems, item) } else { None },
        domains: if root.join("lists/domains.json").is_file() { read(root, "domains", problems, domain) } else { None },
        parts: if root.join("lists/parts.json").is_file() { read(root, "parts", problems, part) } else { None },
    });
}

/// One list file. None when it is missing or has any problem.
fn read<T>(root: &Path, name: &str, problems: &mut Vec<Problem>, entry: fn(&Object, &str, &mut Sink) -> Option<T>) -> Option<Vec<T>> {
    let rel = format!("lists/{name}.json");
    if !root.join(&rel).is_file() {
        problems.push(Problem::new(rel, "file", "missing"));
        return None;
    }
    let items = reader::read_list(root, &rel, problems)?;
    let mut sink = Sink::new(&rel, problems);
    let entries = reader::objects(&items, "", &mut sink, entry);
    if sink.added() > 0 { None } else { entries }
}

fn item(entry: &Object, at: &str, sink: &mut Sink) -> Option<Item> {
    reader::no_other_fields(entry, &["id", "title", "means", "same_as"], at, sink);
    let id = reader::text_not_blank(entry, "id", at, sink);
    let title = reader::text(entry, "title", at, sink);
    let means = reader::text(entry, "means", at, sink);
    Some(Item { id: id?, title: title?, means: means? })
}

fn part(entry: &Object, at: &str, sink: &mut Sink) -> Option<Part> {
    reader::no_other_fields(entry, &["id", "title", "machines", "same_as"], at, sink);
    let id = reader::text_not_blank(entry, "id", at, sink);
    let title = reader::text(entry, "title", at, sink);
    let machines = reader::list_of_text(entry, "machines", at, sink);
    Some(Part { id: id?, title: title?, machines: machines? })
}

fn domain(entry: &Object, at: &str, sink: &mut Sink) -> Option<Domain> {
    reader::no_other_fields(entry, &["id", "title", "ko", "en", "means", "same_as"], at, sink);
    let id = reader::text_not_blank(entry, "id", at, sink);
    let title = reader::text_not_blank(entry, "title", at, sink);
    let ko = reader::text_not_blank(entry, "ko", at, sink);
    let en = reader::text_not_blank(entry, "en", at, sink);
    let means = reader::text_not_blank(entry, "means", at, sink);
    Some(Domain { id: id?, title: title?, ko: ko?, en: en?, means: means? })
}

fn group(entry: &Object, at: &str, sink: &mut Sink) -> Option<Group> {
    reader::no_other_fields(entry, &["id", "title", "does", "machines", "same_as"], at, sink);
    let id = reader::text_not_blank(entry, "id", at, sink);
    let title = reader::text(entry, "title", at, sink);
    let does = reader::text(entry, "does", at, sink);
    let machines = reader::entries(entry, "machines", at, sink, id_and_title);
    Some(Group { id: id?, title: title?, does: does?, machines: machines? })
}

fn shape_question(entry: &Object, at: &str, sink: &mut Sink) -> Option<ShapeQuestion> {
    reader::no_other_fields(entry, &["question", "asks", "ticks"], at, sink);
    let question = reader::text_not_blank(entry, "question", at, sink);
    let asks = reader::text(entry, "asks", at, sink);
    let ticks = reader::entries(entry, "ticks", at, sink, id_and_title);
    Some(ShapeQuestion { question: question?, asks: asks?, ticks: ticks? })
}

/// A machine kind or a tick: an id and a title.
fn id_and_title(entry: &Object, at: &str, sink: &mut Sink) -> Option<(String, String)> {
    reader::no_other_fields(entry, &["id", "title", "same_as"], at, sink);
    let id = reader::text_not_blank(entry, "id", at, sink);
    let title = reader::text(entry, "title", at, sink);
    Some((id?, title?))
}

fn method(entry: &Object, at: &str, sink: &mut Sink) -> Option<Method> {
    reader::no_other_fields(entry, &["id", "title", "when", "questions", "needs", "same_as"], at, sink);
    let id = reader::text_not_blank(entry, "id", at, sink);
    let title = reader::text(entry, "title", at, sink);
    let when = reader::text(entry, "when", at, sink);
    let questions = reader::list_of_whole_numbers(entry, "questions", at, 1, 5, sink);
    let needs = reader::present(entry, "needs", at, sink).and_then(|v| reader::as_list_of(v, &reader::at(at, "needs"), sink, need));
    Some(Method { id: id?, title: title?, when: when?, questions: questions?, needs: needs? })
}

/// One entry of a method's needs: a tick id, or a list of tick ids of which any one will do.
fn need(value: &Value, field: &str, sink: &mut Sink) -> Option<Vec<String>> {
    let any_of: Option<Vec<String>> = match value {
        Value::String(tick) => Some(vec![tick.clone()]),
        Value::Array(ticks) if !ticks.is_empty() => ticks.iter().map(|tick| tick.as_str().map(str::to_string)).collect(),
        _ => None,
    };
    if any_of.is_none() {
        sink.add(field, format!("must be a tick id or a list of tick ids, found {}", reader::shown(value)));
    }
    any_of
}
