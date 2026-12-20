//! Case files, their verdict files and their test files.
//!
//! Of every case: that `case.json` is valid JSON, and its status. Of an unfinished case nothing
//! more: its other fields and its other files are not opened. Of a done case, strictly: what
//! `ea` counts or joins. The rest of a case file is free.

use super::file_names;
use crate::model::{Case, Finding, Hypothesis, Repo, Status, Verdict, VerdictEntry, VerdictFile};
use crate::problem::Problem;
use crate::reader::{self, Object, Sink};
use std::path::Path;

const STATUS: [(&str, Status); 4] =
    [("context", Status::Context), ("checkpoint", Status::Checkpoint), ("testing", Status::Testing), ("done", Status::Done)];
const VERDICT: [(&str, Verdict); 3] =
    [("supported", Verdict::Supported), ("rejected", Verdict::Rejected), ("cannot_tell", Verdict::CannotTell)];
const HYPOTHESIS_STATUS: [(&str, &str); 3] = [("proposed", "proposed"), ("agreed", "agreed"), ("tested", "tested")];
const VERDICT_HEADER: [&str; 4] = ["hypothesis", "verdict", "deciding_number", "deciding_text"];
/// The lists of a case file that are read as they come, beside its context.
const FREE_LISTS: [&str; 3] = ["inferred", "actions", "open_items"];

pub fn load(root: &Path, repo: &mut Repo, problems: &mut Vec<Problem>) {
    for folder in case_folders(root) {
        read_case(root, &folder, repo, problems);
        repo.case_folders.push(folder);
    }
}

/// The folders under `cases/` that hold a `case.json`, in name order.
fn case_folders(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = match std::fs::read_dir(root.join("cases")) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().join("case.json").is_file())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names
}

fn read_case(root: &Path, folder: &str, repo: &mut Repo, problems: &mut Vec<Problem>) {
    let rel = format!("cases/{folder}/case.json");
    let Some(value) = reader::read_json(root, &rel, problems) else { return };
    let mut sink = Sink::new(&rel, problems);
    let Some(top) = value.as_object() else {
        sink.add("file", "must be a JSON object");
        return;
    };
    let Some(status) = reader::word(top, "status", "", &STATUS, &mut sink) else { return };
    if status != Status::Done {
        repo.in_progress.push((folder.to_string(), status));
        return;
    }
    let Some(mut case) = read_done(folder, top, &mut sink) else { return };
    case.reads = read_reads(root, folder, problems);
    read_verdict_files(root, &mut case, problems);
    let tests = root.join("cases").join(folder).join("tests");
    case.tests = file_names(&tests).iter().filter(|name| name.starts_with("test-") && name.ends_with(".R")).count();
    repo.cases.push(case);
}

/// The strict fields of a done case. Every field is read before any is judged missing, so that
/// all of the file's problems are named at once.
fn read_done(folder: &str, top: &Object, sink: &mut Sink) -> Option<Case> {
    let declared_id = reader::text(top, "id", "", sink);
    let title = reader::text_not_blank(top, "title", "", sink);
    let question = reader::whole_number(top, "question", "", 1, 5, sink);
    let dataset = reader::text_not_blank(top, "dataset", "", sink);
    let hypotheses = reader::entries(top, "hypotheses", "", sink, |entry, at, sink| {
        let id = reader::text(entry, "id", at, sink);
        let statement = reader::text(entry, "statement", at, sink);
        let status = reader::word(entry, "status", at, &HYPOTHESIS_STATUS, sink);
        Some(Hypothesis { id: id?, statement: statement?, status: status?.to_string() })
    });
    let test_ids = reader::entries(top, "tests", "", sink, |entry, at, sink| {
        let id = reader::text(entry, "id", at, sink);
        let hypothesis = reader::text(entry, "hypothesis", at, sink);
        hypothesis.and(id)
    });
    let verdicts = reader::entries(top, "verdicts", "", sink, |entry, at, sink| {
        let hypothesis = reader::text(entry, "hypothesis", at, sink);
        let verdict = reader::word(entry, "verdict", at, &VERDICT, sink);
        let deciding_number = reader::number_or_null(entry, "deciding_number", at, sink);
        let deciding_text = entry.get("deciding_text").and_then(|v| v.as_str()).map(str::to_string);
        let test = reader::text(entry, "test", at, sink);
        Some(VerdictEntry { hypothesis: hypothesis?, verdict: verdict?, deciding_number: deciding_number?, deciding_text, test: test? })
    });
    let findings = reader::entries(top, "findings", "", sink, |entry, at, sink| {
        let id = reader::text(entry, "id", at, sink);
        let statement = reader::text(entry, "statement", at, sink);
        Some(Finding { id: id?, statement: statement? })
    });
    Some(Case {
        id: folder.to_string(),
        declared_id: declared_id?,
        title: title?,
        question: question?,
        dataset: dataset?,
        hypotheses: hypotheses?,
        test_ids: test_ids?,
        verdicts: verdicts?,
        findings: findings?,
        context: top.get("context").cloned().unwrap_or_default(),
        more: FREE_LISTS.iter().filter_map(|name| top.get(*name).map(|value| (name.to_string(), value.clone()))).collect(),
        verdict_files: Vec::new(),
        verdict_files_unread: Vec::new(),
        tests: 0,
        reads: None,
        tags: None,
        has_tags_file: false,
        card: None,
        has_card_file: false,
        desk: None,
        decisions: Vec::new(),
    })
}

/// `reads.json`: an object with the one key `datasets`, a list of record names, not empty and
/// none twice. None when the case has no such file, or when it did not read.
pub(crate) fn read_reads(root: &Path, folder: &str, problems: &mut Vec<Problem>) -> Option<Vec<String>> {
    let rel = format!("cases/{folder}/reads.json");
    if !root.join(&rel).is_file() {
        return None;
    }
    let top = reader::read_object(root, &rel, problems)?;
    let mut sink = Sink::new(&rel, problems);
    reader::no_other_fields(&top, &["datasets"], "", &mut sink);
    let names = reader::present(&top, "datasets", "", &mut sink).and_then(|v| reader::as_list_of_text(v, "datasets", &mut sink));
    if let Some(names) = &names {
        if names.is_empty() {
            sink.add("datasets", "is empty");
        }
        for (i, name) in names.iter().enumerate() {
            if names[..i].contains(name) {
                sink.add(format!("datasets[{i}]"), format!("{name:?} is listed twice"));
            }
        }
    }
    if sink.added() > 0 { None } else { names }
}

fn read_verdict_files(root: &Path, case: &mut Case, problems: &mut Vec<Problem>) {
    let out = root.join("cases").join(&case.id).join("out");
    for name in file_names(&out) {
        let Some(named_for) = name.strip_prefix("verdict-").and_then(|rest| rest.strip_suffix(".csv")) else { continue };
        let rel = format!("cases/{}/out/{name}", case.id);
        let mut sink = Sink::new(&rel, problems);
        match read_verdict_file(&out.join(&name), named_for, &mut sink) {
            Some(file) => case.verdict_files.push(file),
            None => case.verdict_files_unread.push(named_for.to_string()),
        }
    }
}

/// A verdict file as `R/verdicts.R` writes it: the one header, then one row.
fn read_verdict_file(path: &Path, named_for: &str, sink: &mut Sink) -> Option<VerdictFile> {
    let mut reader = match csv::ReaderBuilder::new().has_headers(false).flexible(true).from_path(path) {
        Ok(reader) => reader,
        Err(e) => {
            sink.add("file", format!("cannot be read ({e})"));
            return None;
        }
    };
    let mut records = Vec::new();
    for record in reader.records() {
        match record {
            Ok(record) => records.push(record),
            Err(e) => {
                sink.add("file", format!("not valid CSV ({e})"));
                return None;
            }
        }
    }
    let header_is_known = records.first().is_some_and(|header| header.iter().eq(VERDICT_HEADER));
    if !header_is_known {
        sink.add("header", format!("must be {}", VERDICT_HEADER.join(",")));
        return None;
    }
    let rows = &records[1..];
    let [row] = rows else {
        sink.add("rows", format!("has {} rows, a verdict file has exactly one", rows.len()));
        return None;
    };
    if row.len() != VERDICT_HEADER.len() {
        sink.add("rows", format!("the row has {} cells, the header has {}", row.len(), VERDICT_HEADER.len()));
        return None;
    }
    let cell = row[2].trim();
    let deciding_number = if cell.is_empty() {
        None
    } else {
        match cell.parse::<f64>() {
            Ok(number) => Some(number),
            Err(_) => {
                sink.add("deciding_number", format!("is not a number: {cell:?}"));
                return None;
            }
        }
    };
    Some(VerdictFile {
        named_for: named_for.to_string(),
        hypothesis: row[0].to_string(),
        verdict: row[1].to_string(),
        deciding_number,
        number_as_written: cell.to_string(),
    })
}
