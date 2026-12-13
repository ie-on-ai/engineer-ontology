//! `ea export`: the publishable catalog, written as six JSON files into `export/`.
//!
//! A case is exported only when every record it reads is in the books and has a `publish`
//! decision of `yes`. A record is exported only when an exported case reads it, and its
//! `read_by` names only the exported cases. A case in progress is never exported. The JSON is
//! built by the same helpers as the listings, so a case, record, hypothesis or method is written
//! here exactly as `ea ... --json` writes it. `export/lists.json` carries the name lists so
//! coverage grids and graph navigation know every group, kind and part, and `export/rules.json`
//! carries only rule ids referenced by exported cases — never rule prose or left-out cases.

use crate::listing;
use crate::methods;
use crate::model::{Case, Item, Lists, Record, Repo};
use crate::text;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

/// The six files, in the order they are written and reported.
const FILES: [&str; 6] =
    ["export/cases.json", "export/records.json", "export/methods.json", "export/hypotheses.json", "export/lists.json", "export/rules.json"];

/// `ea export`: read the books, then write the catalog and say what was written. The books are
/// read first, so a file that does not read is said before `export/` is made or any file is
/// written.
pub(crate) fn export_catalog(root: &Path) -> Result<(), ExitCode> {
    let repo = crate::voice::standard(|voice| crate::read_to_look_up(root, voice))?;

    // The exported cases: every record they read is in the books and published `yes`.
    let exported: Vec<&Case> = repo.cases.iter().filter(|case| case.records_read().iter().all(|name| published(&repo, name))).collect();

    // The exported records: those an exported case reads, by record name.
    let mut records: Vec<&Record> =
        repo.records.iter().filter(|record| exported.iter().any(|case| case.records_read().contains(&record.name.as_str()))).collect();
    records.sort_by(|a, b| a.name.cmp(&b.name));

    let cases_json = listing::as_json(exported.iter().map(|case| listing::case_value(case, repo.lists.as_ref())).collect());
    let records_json = listing::as_json(
        records.iter().map(|record| listing::record_value(&record.name, Some(record), &read_by_exported(&exported, record))).collect(),
    );
    let hypotheses_json = listing::as_json(
        exported.iter().flat_map(|case| case.hypotheses.iter().map(|hypothesis| listing::hypothesis_value(case, hypothesis))).collect(),
    );
    let (methods_json, method_count) = match repo.lists.as_ref().and_then(|lists| lists.methods.as_ref()) {
        Some(methods) => {
            let list: Vec<Value> = methods
                .iter()
                .map(|method| methods::method_value(method, &methods::uses_in(exported.iter().copied(), &method.id)))
                .collect();
            (listing::as_json(list), methods.len())
        }
        None => ("[]\n".to_string(), 0),
    };
    let lists_json = format!("{:#}\n", lists_value(repo.lists.as_ref()));
    let rules = rules_values(&exported);
    let rule_count = rules.len();
    let rules_json = listing::as_json(rules);

    if let Err(e) = std::fs::create_dir_all(root.join("export")) {
        eprintln!("ea: export: cannot be written ({e})");
        return Err(ExitCode::from(1));
    }
    let texts = [&cases_json, &records_json, &methods_json, &hypotheses_json, &lists_json, &rules_json];
    for (rel, text) in FILES.iter().zip(texts.iter()) {
        if let Err(e) = frame::files::write_atomic(&root.join(rel), text, &format!(".ea-{}", std::process::id())) {
            eprintln!("ea: {rel}: cannot be written ({e})");
            return Err(ExitCode::from(1));
        }
        crate::say(&format!("wrote {rel}\n"));
    }

    let left_out = repo.cases.len() - exported.len();
    let cases_summary = if left_out == 0 {
        text::counted(exported.len(), "case", "cases")
    } else {
        format!("{} ({left_out} left out)", text::counted(exported.len(), "case", "cases"))
    };
    let hypothesis_count: usize = exported.iter().map(|case| case.hypotheses.len()).sum();
    crate::say(&format!(
        "exported {cases_summary}, {}, {}, {}, {}\n",
        text::counted(records.len(), "record", "records"),
        text::counted(method_count, "method", "methods"),
        text::counted(hypothesis_count, "hypothesis", "hypotheses"),
        text::counted(rule_count, "rule", "rules"),
    ));
    Ok(())
}

/// Whether a record of this name is in the books and published `yes`.
fn published(repo: &Repo, name: &str) -> bool {
    repo.records
        .iter()
        .find(|record| record.name == name)
        .is_some_and(|record| record.publish.as_ref().is_some_and(|publish| publish.decision == "yes"))
}

/// The exported cases that read the record, as their ids: only the exported ones, never a case
/// that was left out.
fn read_by_exported<'a>(exported: &[&'a Case], record: &Record) -> Vec<&'a str> {
    exported.iter().filter(|case| case.records_read().contains(&record.name.as_str())).map(|case| case.id.as_str()).collect()
}

/// The name lists as one JSON object with all six keys always present, in list order.
fn lists_value(lists: Option<&Lists>) -> Value {
    let equipment: Vec<Value> = lists
        .and_then(|lists| lists.equipment.as_deref())
        .into_iter()
        .flatten()
        .map(|group| {
            let machines: Vec<Value> = group.machines.iter().map(|(id, title)| json!({"id": id, "title": title})).collect();
            json!({
                "id": group.id,
                "title": group.title,
                "does": group.does,
                "machines": machines,
            })
        })
        .collect();
    let parts: Vec<Value> = lists
        .and_then(|lists| lists.parts.as_deref())
        .into_iter()
        .flatten()
        .map(|part| {
            json!({
                "id": part.id,
                "title": part.title,
                "machines": part.machines,
            })
        })
        .collect();
    json!({
        "equipment": equipment,
        "hypothesis_kinds": items_value(lists.and_then(|lists| lists.hypothesis_kinds.as_deref())),
        "parts": parts,
        "goes_wrong": items_value(lists.and_then(|lists| lists.goes_wrong.as_deref())),
        "faults_from": items_value(lists.and_then(|lists| lists.faults_from.as_deref())),
        "hold_back": items_value(lists.and_then(|lists| lists.hold_back.as_deref())),
    })
}

fn items_value(items: Option<&[Item]>) -> Vec<Value> {
    items
        .into_iter()
        .flatten()
        .map(|item| {
            json!({
                "id": item.id,
                "title": item.title,
                "means": item.means,
            })
        })
        .collect()
}

/// The rule ids referenced by exported cases, sorted ascending by id. Never reads rule markdown
/// files and never mentions a left-out case.
fn rules_values(exported: &[&Case]) -> Vec<Value> {
    let mut rules: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for case in exported {
        let Some(tags) = case.tags.as_ref() else {
            continue;
        };
        for raw in &tags.rules_added {
            let id = raw.trim();
            if !id.is_empty() {
                let entry = rules.entry(id.to_string()).or_default();
                if !entry.0.contains(&case.id) {
                    entry.0.push(case.id.clone());
                }
            }
        }
        for raw in &tags.rules_extended {
            let id = raw.trim();
            if !id.is_empty() {
                let entry = rules.entry(id.to_string()).or_default();
                if !entry.1.contains(&case.id) {
                    entry.1.push(case.id.clone());
                }
            }
        }
    }
    rules
        .into_iter()
        .map(|(id, (added_by, extended_by))| {
            json!({
                "id": id,
                "added_by": added_by,
                "extended_by": extended_by,
            })
        })
        .collect()
}
