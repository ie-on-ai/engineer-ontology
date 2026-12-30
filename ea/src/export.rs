//! `ea export`: the publishable catalog, written as six JSON files into `export/`. With
//! `--first-checks` three more are written beside them, for the First checks page (`ea/try/`);
//! without the flag the export is what it was, byte for byte, and the three files of an earlier
//! run with the flag are removed, so that none of them outlives the cases it names.
//!
//! A case is exported only when every record it reads is in the books and has a `publish`
//! decision of `yes`. A record is exported only when an exported case reads it, and its
//! `read_by` names only the exported cases. A case in progress is never exported. The JSON is
//! built by the same helpers as the listings, so a case, record, hypothesis or method is written
//! here exactly as `ea ... --json` writes it. `export/lists.json` carries the name lists so
//! coverage grids and graph navigation know every group, kind and part, and `export/rules.json`
//! carries only rule ids referenced by exported cases — never rule prose or left-out cases.
//! An item of `export/lists.json` carries `same_as`, its other names, only when it has some, as
//! the declaration's reader (`books`) read them from an item of a declared list: a catalog with no
//! `same_as` stays byte for byte what it was.
//!
//! The three files of `--first-checks` say nothing of a left-out case either:
//! - `export/data-shape.json`: the questions about a dataset's shape and their ticks, as the list
//!   has them.
//! - `export/like.json`: for every machine kind, group and failure of the lists, the exported cases
//!   that `ea like` lists under it, by id.
//! - `export/lessons.json`: the lessons of the exported cases, as `ea lessons --json` gives them. A
//!   rule goes out as its id and its heading, never its body. `--without-book BOOK` leaves the
//!   rules of `rules/BOOK.md` out of this file, and changes no other.

use crate::like;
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

/// The three more files of `--first-checks`, in the order they are written and reported.
const FIRST_CHECKS: [&str; 3] = ["export/data-shape.json", "export/like.json", "export/lessons.json"];

/// What `--first-checks` asks for: the rule files whose rules stay out of the lessons, each by its
/// name without `.md`.
pub(crate) struct FirstChecks {
    pub without_books: Vec<String>,
}

/// `ea export`: read the books, then write the catalog and say what was written. The books are
/// read first, so a file that does not read is said before `export/` is made or any file is
/// written. So is a rule file that `--without-book` names and that is not there.
pub(crate) fn export_catalog(root: &Path, first_checks: Option<&FirstChecks>) -> Result<(), ExitCode> {
    let repo = crate::voice::standard(|voice| crate::read_to_look_up(root, voice))?;
    // A book is named as its file is, letter for letter: on a file system that takes `R.md` for
    // `r.md` the file would be found, and none of its rules left out.
    let rule_files: Vec<String> = std::fs::read_dir(root.join("rules"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    for book in first_checks.iter().flat_map(|asked| asked.without_books.iter()) {
        if !rule_files.contains(&format!("{book}.md")) {
            crate::voice::standard(|voice| voice.warn(&format!("--without-book: there is no rules/{book}.md")));
            return Err(ExitCode::from(2));
        }
    }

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
    let lists_json = format!("{:#}\n", lists_value(repo.lists.as_ref(), &same_as_by_item(root)));
    let rules = rules_values(&exported);
    let rule_count = rules.len();
    let rules_json = listing::as_json(rules);

    if let Err(e) = std::fs::create_dir_all(root.join("export")) {
        eprintln!("ea: export: cannot be written ({e})");
        return Err(ExitCode::from(1));
    }
    // The three more files, and how many lessons went out, when they are asked for.
    let more = first_checks.map(|asked| {
        let lessons = listing::lesson_values(&repo, &exported, &asked.without_books);
        let count = lessons.len();
        let texts = [
            listing::as_json(data_shape_values(repo.lists.as_ref())),
            format!("{:#}\n", like_table(&repo, &exported)),
            listing::as_json(lessons),
        ];
        (texts, count)
    });

    let mut texts: Vec<(&str, &str)> = FILES
        .iter()
        .copied()
        .zip([&cases_json, &records_json, &methods_json, &hypotheses_json, &lists_json, &rules_json].map(String::as_str))
        .collect();
    if let Some((more, _)) = &more {
        texts.extend(FIRST_CHECKS.iter().copied().zip(more.iter().map(String::as_str)));
    }
    for (rel, text) in &texts {
        if let Err(e) = frame::files::write_atomic(&root.join(rel), text, &format!(".ea-{}", std::process::id())) {
            eprintln!("ea: {rel}: cannot be written ({e})");
            return Err(ExitCode::from(1));
        }
        crate::say(&format!("wrote {rel}\n"));
    }

    // Without the flag, the three files of an earlier run with it are taken away: they may name a
    // case that has since been left out, and `export/` is what gets published.
    if first_checks.is_none() {
        for rel in FIRST_CHECKS {
            let path = root.join(rel);
            if !path.is_file() {
                continue;
            }
            if let Err(e) = std::fs::remove_file(&path) {
                eprintln!("ea: {rel}: cannot be removed ({e})");
                return Err(ExitCode::from(1));
            }
            crate::say(&format!("removed {rel}\n"));
        }
    }

    let left_out = repo.cases.len() - exported.len();
    let cases_summary = if left_out == 0 {
        text::counted(exported.len(), "case", "cases")
    } else {
        format!("{} ({left_out} left out)", text::counted(exported.len(), "case", "cases"))
    };
    let hypothesis_count: usize = exported.iter().map(|case| case.hypotheses.len()).sum();
    let lessons_summary = more.map_or(String::new(), |(_, count)| format!(", {}", text::counted(count, "lesson", "lessons")));
    crate::say(&format!(
        "exported {cases_summary}, {}, {}, {}, {}{lessons_summary}\n",
        text::counted(records.len(), "record", "records"),
        text::counted(method_count, "method", "methods"),
        text::counted(hypothesis_count, "hypothesis", "hypotheses"),
        text::counted(rule_count, "rule", "rules"),
    ));
    Ok(())
}

/// The questions about a dataset's shape, each with its ticks, as the list has them; none without
/// the list.
fn data_shape_values(lists: Option<&Lists>) -> Vec<Value> {
    lists
        .and_then(|lists| lists.data_shape.as_deref())
        .into_iter()
        .flatten()
        .map(|question| {
            let ticks: Vec<Value> = question.ticks.iter().map(|(id, title)| json!({"id": id, "title": title})).collect();
            json!({"question": question.question, "asks": question.asks, "ticks": ticks})
        })
        .collect()
}

/// For every machine kind, group and failure of the lists, the ids of the exported cases that
/// `ea like` lists under it when it alone is asked for, in id order. Every id of the lists is a
/// key; without the lists the three tables are empty.
fn like_table(repo: &Repo, exported: &[&Case]) -> Value {
    let listed = |ask: like::Ask| -> Value {
        let Some(lists) = repo.lists.as_ref() else { return json!([]) };
        let named = like::named(repo, exported, lists, &ask);
        json!(named.bands.first().map_or(Vec::new(), |band| band.listed.iter().map(|case| case.id.as_str()).collect::<Vec<&str>>()))
    };
    let ask = || like::Ask { machines: Vec::new(), groups: Vec::new(), fails: Vec::new(), record: None, all: true };
    let (mut machines, mut groups, mut fails) = (serde_json::Map::new(), serde_json::Map::new(), serde_json::Map::new());
    let lists = repo.lists.as_ref();
    for group in lists.and_then(|lists| lists.equipment.as_deref()).into_iter().flatten() {
        groups.entry(group.id.clone()).or_insert_with(|| listed(like::Ask { groups: vec![group.id.clone()], ..ask() }));
        for (kind, _) in &group.machines {
            machines.entry(kind.clone()).or_insert_with(|| listed(like::Ask { machines: vec![kind.clone()], ..ask() }));
        }
    }
    for failure in lists.and_then(|lists| lists.goes_wrong.as_deref()).into_iter().flatten() {
        fails.entry(failure.id.clone()).or_insert_with(|| listed(like::Ask { fails: vec![failure.id.clone()], ..ask() }));
    }
    json!({"machines": machines, "groups": groups, "fails": fails})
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

/// Where an item is: its list's file, the id of the element that encloses it (empty for none), and
/// its id.
type Place = (String, String, String);

/// The well-formed `same_as` of each item on a list the declaration reads from a file, by place;
/// empty when there is no declaration, or it does not read.
fn same_as_by_item(root: &Path) -> BTreeMap<Place, Vec<String>> {
    let Ok(declaration) = books::declaration::read(root) else { return BTreeMap::new() };
    let books = books::books::read(root, declaration);
    let mut out = BTreeMap::new();
    for list in &books.lists {
        let Some(file) = &list.file else { continue };
        for item in list.items.iter().filter(|item| !item.same_as.is_empty()) {
            out.entry((file.clone(), item.under.clone(), item.id.clone())).or_insert_with(|| item.same_as.clone());
        }
    }
    out
}

/// `value`, an object, with `same_as` added when the item `id` under `under` on `file` has any.
fn with_same_as(mut value: Value, same_as: &BTreeMap<Place, Vec<String>>, file: &str, under: &str, id: &str) -> Value {
    if let Some(names) = same_as.get(&(file.to_string(), under.to_string(), id.to_string())) {
        value["same_as"] = json!(names);
    }
    value
}

/// The name lists as one JSON object with all six keys always present, in list order.
fn lists_value(lists: Option<&Lists>, same_as: &BTreeMap<Place, Vec<String>>) -> Value {
    const EQUIPMENT: &str = "lists/equipment.json";
    let equipment: Vec<Value> = lists
        .and_then(|lists| lists.equipment.as_deref())
        .into_iter()
        .flatten()
        .map(|group| {
            let machines: Vec<Value> = group
                .machines
                .iter()
                .map(|(id, title)| with_same_as(json!({"id": id, "title": title}), same_as, EQUIPMENT, &group.id, id))
                .collect();
            let value = json!({
                "id": group.id,
                "title": group.title,
                "does": group.does,
                "machines": machines,
            });
            with_same_as(value, same_as, EQUIPMENT, "", &group.id)
        })
        .collect();
    let parts: Vec<Value> = lists
        .and_then(|lists| lists.parts.as_deref())
        .into_iter()
        .flatten()
        .map(|part| {
            let value = json!({
                "id": part.id,
                "title": part.title,
                "machines": part.machines,
            });
            with_same_as(value, same_as, "lists/parts.json", "", &part.id)
        })
        .collect();
    let items = |file: &str, items: Option<&[Item]>| items_value(items, same_as, file);
    json!({
        "equipment": equipment,
        "hypothesis_kinds": items("lists/hypothesis-kinds.json", lists.and_then(|lists| lists.hypothesis_kinds.as_deref())),
        "parts": parts,
        "goes_wrong": items("lists/goes-wrong.json", lists.and_then(|lists| lists.goes_wrong.as_deref())),
        "faults_from": items("lists/faults-from.json", lists.and_then(|lists| lists.faults_from.as_deref())),
        "hold_back": items("lists/hold-back.json", lists.and_then(|lists| lists.hold_back.as_deref())),
    })
}

fn items_value(items: Option<&[Item]>, same_as: &BTreeMap<Place, Vec<String>>, file: &str) -> Vec<Value> {
    items
        .into_iter()
        .flatten()
        .map(|item| {
            let value = json!({
                "id": item.id,
                "title": item.title,
                "means": item.means,
            });
            with_same_as(value, same_as, file, "", &item.id)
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
