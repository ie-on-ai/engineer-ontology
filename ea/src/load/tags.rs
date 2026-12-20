//! `cases/<id>/tags.json` of the done cases. The tags of an unfinished case are not opened.
//!
//! Read here: that the file has the thirteen fields, each of its kind, and no other field but
//! `rules_extended` and `parts`, which may be left out: a case written before they were there
//! has none. Whether
//! the tags are filled is for the cross-checks; whether their values are on the lists is checked
//! through the declaration (`books`).

use crate::model::{Repo, Tags};
use crate::problem::Problem;
use crate::reader::{self, Sink};
use std::path::Path;

const FIELDS: [&str; 15] = [
    "short",
    "data",
    "questions",
    "machine",
    "part",
    "goes_wrong",
    "faults_from",
    "hold_back",
    "methods",
    "method_notes",
    "hypotheses",
    "review",
    "rules_added",
    "rules_extended",
    "parts",
];

pub fn load(root: &Path, repo: &mut Repo, problems: &mut Vec<Problem>) {
    for case in &mut repo.cases {
        let rel = format!("cases/{}/tags.json", case.id);
        case.has_tags_file = root.join(&rel).is_file();
        if case.has_tags_file {
            case.tags = read_tags(root, &rel, problems);
        }
    }
}

/// None when the file has any problem. Every field is read first, so that all are named at once.
fn read_tags(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Tags> {
    let top = reader::read_object(root, rel, problems)?;
    let mut sink = Sink::new(rel, problems);
    let sink = &mut sink;

    reader::no_other_fields(&top, &FIELDS, "", sink);
    let short = reader::text(&top, "short", "", sink);
    let data = reader::text(&top, "data", "", sink);
    let questions = reader::list_of_whole_numbers(&top, "questions", "", 1, 5, sink);
    let machine = reader::text(&top, "machine", "", sink);
    let part = reader::text(&top, "part", "", sink);
    let goes_wrong = reader::list_of_text(&top, "goes_wrong", "", sink);
    let faults_from = reader::list_of_text(&top, "faults_from", "", sink);
    let hold_back = reader::list_of_text(&top, "hold_back", "", sink);
    let methods = reader::list_of_text(&top, "methods", "", sink);
    let method_notes = reader::object_of_text(&top, "method_notes", "", sink);
    let hypotheses = reader::object_of_text(&top, "hypotheses", "", sink);
    let review = reader::list_of_text(&top, "review", "", sink);
    let rules_added = reader::list_of_text(&top, "rules_added", "", sink);
    let rules_extended = match top.get("rules_extended") {
        None => Some(Vec::new()),
        Some(value) => reader::as_list_of_text(value, "rules_extended", sink),
    };
    let parts = match top.get("parts") {
        None => Some(Vec::new()),
        Some(value) => reader::as_list_of_text(value, "parts", sink),
    };

    if sink.added() > 0 {
        return None;
    }
    Some(Tags {
        short: short?,
        data: data?,
        questions: questions?,
        machine: machine?,
        part: part?,
        goes_wrong: goes_wrong?,
        faults_from: faults_from?,
        hold_back: hold_back?,
        methods: methods?,
        method_notes: method_notes?,
        hypotheses: hypotheses?,
        review: review?,
        rules_added: rules_added?,
        rules_extended: rules_extended?,
        parts: parts?,
    })
}
