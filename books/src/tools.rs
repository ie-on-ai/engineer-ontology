//! The check a tool leaves to the declaration: its lists, and the values of its uses. It reads
//! only the declared list files and, for each use, the files whose condition holds, and it skips
//! every file the tool's own reader has already reported.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use frame::problem::{Note, Problem, Report};
use serde_json::Value;

use crate::books::{beside, holds_in, items_of_a_file, judge, list_file_missing, reached, reaches_nothing, read_json};
use crate::declaration::{self, ListSource};
use crate::files;

/// The files read so far: those that read, by path, and those that did not.
#[derive(Default)]
struct Read {
    json: BTreeMap<String, Value>,
    failed: BTreeSet<String>,
}

impl Read {
    /// The file's JSON, read unless it was tried before. Why it does not read is said once, in
    /// `problems`.
    fn load(&mut self, root: &Path, path: &str, problems: &mut Vec<Problem>) -> Option<&Value> {
        if !self.json.contains_key(path) && !self.failed.contains(path) {
            match read_json(root, path) {
                Ok(value) => {
                    self.json.insert(path.to_string(), value);
                }
                Err(problem) => {
                    problems.push(problem);
                    self.failed.insert(path.to_string());
                }
            }
        }
        self.json.get(path)
    }
}

/// The list checks a tool leaves to the declaration. `None` when the root holds no ontology.json
/// (a regular file, links followed). Otherwise `Some` of the declaration's problems when it does
/// not parse, else of the checks below, with a note for each `same_as` target two items of one
/// list share, and one for each use that reaches no value in files that all read and none of
/// which the tool skipped.
pub fn check(root: &Path, skip: &BTreeSet<String>) -> Option<Report> {
    if !root.join(declaration::FILE).is_file() {
        return None;
    }
    let decl = match declaration::read(root) {
        Ok(decl) => decl,
        Err(problems) => return Some(Report { problems, notes: Vec::new() }),
    };
    let skipped = |path: &str| skip.iter().any(|s| path == s || path.strip_prefix(s.as_str()).is_some_and(|rest| rest.starts_with('/')));
    let mut problems: Vec<Problem> = Vec::new();
    let mut notes: Vec<Note> = Vec::new();
    let mut read = Read::default();

    // The lists from files: the ids of each usable one, by the list's name.
    let mut ids_of: BTreeMap<&str, (&str, HashSet<String>)> = BTreeMap::new();
    for list in &decl.lists {
        let ListSource::File { file, ids } = &list.source else { continue };
        if skipped(file) {
            continue;
        }
        if !reached(root, file) {
            problems.push(list_file_missing(root, file));
            continue;
        }
        let Some(top) = read.load(root, file, &mut problems) else { continue };
        let items = items_of_a_file(file, ids, top, &mut problems, &mut notes);
        ids_of.insert(&list.name, (file, items.into_iter().map(|i| i.id).collect()));
    }

    // The uses of those lists, file by file.
    for (index, u) in decl.uses.iter().enumerate() {
        let Some((list_file, ids)) = ids_of.get(u.list.as_str()) else { continue };
        let ids: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let (mut found, mut all_read) = (false, true);
        for path in files::matching(root, &u.files) {
            if skipped(&path) {
                all_read = false;
                continue;
            }
            if let Some(when) = &u.when {
                let file = when.file.as_deref().map_or_else(|| path.clone(), |name| beside(&path, name));
                if skipped(&file) {
                    all_read = false;
                    continue;
                }
                if !reached(root, &file) {
                    continue;
                }
                if read.load(root, &file, &mut problems).is_none() {
                    all_read = false;
                }
                if !holds_in(&read.json, &path, when) {
                    continue;
                }
            }
            let Some(value) = read.load(root, &path, &mut problems) else {
                all_read = false;
                continue;
            };
            let reach = u.field.reach(value);
            for fault in &reach.faults {
                problems.push(Problem::new(&path, &fault.field, fault.what));
            }
            found |= !reach.found.is_empty();
            for at in &reach.found {
                judge(&path, at, list_file, &ids, &mut problems);
            }
        }
        if all_read && !found {
            notes.push(reaches_nothing(index, u));
        }
    }

    // A repeat is dropped, and the first kept.
    let mut seen: BTreeSet<Problem> = BTreeSet::new();
    problems.retain(|p| seen.insert(p.clone()));
    Some(Report { problems, notes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A made-up folder under the system's temporary folder, with the files given.
    fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("books-tools-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        root
    }

    fn lines(report: Option<Report>) -> Vec<String> {
        report.expect("a declaration").problems.iter().map(Problem::to_string).collect()
    }

    fn notes(report: Option<Report>) -> Vec<String> {
        report.expect("a declaration").notes.iter().map(Note::to_string).collect()
    }

    fn no_skip() -> BTreeSet<String> {
        BTreeSet::new()
    }

    fn skipping(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn no_declaration_is_none() {
        let root = scratch("none", &[("a.json", "{}")]);
        assert!(check(&root, &no_skip()).is_none());
    }

    #[test]
    fn a_declaration_that_does_not_parse_is_its_problems() {
        let root = scratch("parse", &[("ontology.json", "{")]);
        let expected = declaration::read(&root).unwrap_err();
        assert_eq!(expected.len(), 1);
        assert!(expected[0].to_string().starts_with("ontology.json: file: not valid JSON ("));
        assert_eq!(check(&root, &no_skip()).map(|report| report.problems), Some(expected));
    }

    #[test]
    fn items_lists_and_their_uses() {
        let root = scratch(
            "items",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t",
                      "lists": [{"name": "areas", "file": "areas.json", "ids": "items[].id"}],
                      "uses": [{"files": "rec.json", "field": "areas[]", "list": "areas"}]}"#,
                ),
                ("areas.json", r#"{"list": "areas", "items": [{"id": "toy"}, {"id": "toy"}]}"#),
                ("rec.json", r#"{"areas": ["toy", "rod"]}"#),
            ],
        );
        assert_eq!(
            lines(check(&root, &no_skip())),
            ["areas.json: items[1].id: \"toy\" is already used", "rec.json: areas[1]: \"rod\" is not on areas.json"]
        );
    }

    #[test]
    fn machines_over_several_groups_and_a_second_list_on_the_file() {
        let root = scratch(
            "groups",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t",
                      "lists": [{"name": "machines", "file": "equipment.json", "ids": "[].machines[].id"},
                                {"name": "groups", "file": "equipment.json", "ids": "[].id"}]}"#,
                ),
                ("equipment.json", r#"[{"id": "g1", "machines": [{"id": "pump"}]}, {"id": "g1", "machines": [{"id": "pump"}]}]"#),
            ],
        );
        assert_eq!(
            lines(check(&root, &no_skip())),
            ["equipment.json: [1].machines[0].id: \"pump\" is already used", "equipment.json: [1].id: \"g1\" is already used"]
        );
    }

    #[test]
    fn every_value_of_an_object() {
        let root = scratch(
            "object",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t",
                      "lists": [{"name": "kinds", "file": "kinds.json", "ids": "[].id"}],
                      "uses": [{"files": "rec.json", "field": "hypotheses.*", "list": "kinds"}]}"#,
                ),
                ("kinds.json", r#"[{"id": "shows"}]"#),
                ("rec.json", r#"{"hypotheses": {"H1": "shows", "H2": "proves"}}"#),
            ],
        );
        assert_eq!(lines(check(&root, &no_skip())), ["rec.json: hypotheses.H2: \"proves\" is not on kinds.json"]);
    }

    #[test]
    fn items_by_id() {
        let root = scratch(
            "by-id",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t",
                      "lists": [{"name": "verdicts", "file": "verdicts.json", "ids": "[].id"},
                                {"name": "states", "file": "states.json", "ids": "[].id"}],
                      "uses": [{"files": "rec.json", "field": "claims[id].verdict", "list": "verdicts"},
                               {"files": "rec.json", "field": "follow_ups[id].status", "list": "states"}]}"#,
                ),
                ("verdicts.json", r#"[{"id": "holds"}]"#),
                ("states.json", r#"[{"id": "open"}]"#),
                (
                    "rec.json",
                    r#"{"claims": [{"id": "C1", "verdict": "holds"}, {"id": "C2", "verdict": "maybe"}],
                       "follow_ups": [{"id": "F1", "status": "stuck"}]}"#,
                ),
            ],
        );
        assert_eq!(
            lines(check(&root, &no_skip())),
            [
                "rec.json: claims[C2].verdict: \"maybe\" is not on verdicts.json",
                "rec.json: follow_ups[F1].status: \"stuck\" is not on states.json"
            ]
        );
    }

    fn cases_books(name: &str, b_tags: &str) -> PathBuf {
        scratch(
            name,
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t",
                      "lists": [{"name": "tags", "file": "tags.json", "ids": "[].id"}],
                      "uses": [{"files": "cases/*/tags.json", "field": "tags[]", "list": "tags",
                                "when": {"file": "case.json", "field": "status", "equals": "done"}}]}"#,
                ),
                ("tags.json", r#"[{"id": "ok"}]"#),
                ("cases/a/case.json", r#"{"status": "done"}"#),
                ("cases/a/tags.json", r#"{"tags": ["ok", "odd"]}"#),
                ("cases/b/case.json", r#"{"status": "context"}"#),
                ("cases/b/tags.json", b_tags),
            ],
        )
    }

    /// A list of areas and a record that uses it, with the uses given.
    fn areas_books(name: &str, uses: &str, files: &[(&str, &str)]) -> PathBuf {
        let declaration = format!(
            r#"{{"version": 1, "prefix": "t",
                "lists": [{{"name": "areas", "file": "areas.json", "ids": "items[].id"}}],
                "uses": [{uses}]}}"#
        );
        let mut all = vec![("ontology.json", declaration.as_str()), ("areas.json", r#"{"list": "areas", "items": [{"id": "toy"}]}"#)];
        all.extend_from_slice(files);
        scratch(name, &all)
    }

    #[test]
    fn a_blank_list_id_is_blank() {
        let root = scratch(
            "blank-id",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t", "lists": [{"name": "areas", "file": "areas.json", "ids": "items[].id"}]}"#,
                ),
                ("areas.json", r#"{"list": "areas", "items": [{"id": "toy"}, {"id": ""}, {"id": " "}]}"#),
            ],
        );
        assert_eq!(lines(check(&root, &no_skip())), ["areas.json: items[1].id: is blank", "areas.json: items[2].id: is blank"]);
    }

    #[test]
    fn a_use_that_reaches_no_value_is_a_note() {
        let root = areas_books(
            "unreached",
            r#"{"files": "rec.json", "field": "areas[]", "list": "areas"},
               {"files": "rec.json", "field": "aeras[]", "list": "areas"},
               {"files": "recs/*.json", "field": "areas[]", "list": "areas"}"#,
            &[("rec.json", r#"{"areas": ["toy"]}"#)],
        );
        assert!(lines(check(&root, &no_skip())).is_empty());
        assert_eq!(
            notes(check(&root, &no_skip())),
            ["ontology.json: uses[1]: rec.json aeras[] reaches no value", "ontology.json: uses[2]: recs/*.json areas[] reaches no value"]
        );
    }

    #[test]
    fn a_use_is_not_said_to_reach_nothing_while_a_file_of_it_is_not_read() {
        let uses = r#"{"files": "recs/*.json", "field": "areas[]", "list": "areas"}"#;
        let root = areas_books("unreached-unread", uses, &[("recs/a.json", r#"{"other": 1}"#), ("recs/b.json", "{ not json")]);
        assert!(notes(check(&root, &no_skip())).is_empty());
        assert!(notes(check(&root, &skipping(&["recs/b.json"]))).is_empty());
        std::fs::remove_file(root.join("recs/b.json")).unwrap();
        assert_eq!(notes(check(&root, &no_skip())), ["ontology.json: uses[0]: recs/*.json areas[] reaches no value"]);
    }

    #[test]
    fn a_condition_in_a_file_beside() {
        let root = cases_books("beside", "{ not json");
        assert_eq!(lines(check(&root, &no_skip())), ["cases/a/tags.json: tags[1]: \"odd\" is not on tags.json"]);
    }

    #[test]
    fn skipped_files_are_the_tools() {
        let root = cases_books("skips", "{}");
        let all = lines(check(&root, &no_skip()));
        assert_eq!(all, ["cases/a/tags.json: tags[1]: \"odd\" is not on tags.json"]);
        // A skipped record gives no problem.
        assert!(lines(check(&root, &skipping(&["cases/a/tags.json"]))).is_empty());
        // A folder covers the files under it.
        assert!(lines(check(&root, &skipping(&["cases"]))).is_empty());
        // A name that only starts like the folder does not.
        assert_eq!(lines(check(&root, &skipping(&["case"]))), all);
        // A skipped condition file: the condition does not hold.
        assert!(lines(check(&root, &skipping(&["cases/a/case.json"]))).is_empty());
        // A skipped list file: no problem, and its use is not judged.
        assert!(lines(check(&root, &skipping(&["tags.json"]))).is_empty());
    }

    #[test]
    fn a_missing_file_with_two_lists_is_said_once() {
        let root = scratch(
            "missing",
            &[(
                "ontology.json",
                r#"{"version": 1, "prefix": "t",
                  "lists": [{"name": "a", "file": "eq.json", "ids": "[].id"}, {"name": "b", "file": "eq.json", "ids": "[].g"}]}"#,
            )],
        );
        assert_eq!(lines(check(&root, &no_skip())), ["eq.json: list: missing"]);
    }

    #[test]
    fn a_blank_value() {
        let root = scratch(
            "blank",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t",
                      "lists": [{"name": "machines", "file": "m.json", "ids": "[].id"}],
                      "uses": [{"files": "rec.json", "field": "machine", "list": "machines"}]}"#,
                ),
                ("m.json", r#"[{"id": "pump"}]"#),
                ("rec.json", r#"{"machine": " "}"#),
            ],
        );
        assert_eq!(lines(check(&root, &no_skip())), ["rec.json: machine: is blank"]);
    }

    #[test]
    fn problems_keep_the_order_of_the_uses() {
        let root = scratch(
            "order",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t",
                      "lists": [{"name": "statuses", "file": "s.json", "ids": "[].id"},
                                {"name": "kinds", "file": "k.json", "ids": "[].id"}],
                      "uses": [{"files": "rec.json", "field": "status", "list": "statuses"},
                               {"files": "rec.json", "field": "kind", "list": "kinds"}]}"#,
                ),
                ("s.json", r#"[{"id": "open"}]"#),
                ("k.json", r#"[{"id": "plain"}]"#),
                ("rec.json", r#"{"status": "x", "kind": "y"}"#),
            ],
        );
        assert_eq!(lines(check(&root, &no_skip())), ["rec.json: status: \"x\" is not on s.json", "rec.json: kind: \"y\" is not on k.json"]);
    }

    #[test]
    fn lists_of_records_and_other_keys_are_not_looked_at() {
        let root = scratch(
            "others",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t",
                      "records": [{"kind": "run", "files": "runs/*.json", "id": "file"}],
                      "lists": [{"name": "runs", "records": "run"}],
                      "uses": [{"files": "rec.json", "field": "run", "list": "runs"}],
                      "documents": {"include": ["missing.md"]},
                      "counts": [{"name": "n", "files": "runs/*.json"}],
                      "tables": [{"name": "t", "records": "run", "columns": [{"title": "Id", "field": "id"}]}]}"#,
                ),
                ("runs/r1.json", r#"{"id": "r1"}"#),
                ("rec.json", r#"{"run": "nope"}"#),
            ],
        );
        assert_eq!(check(&root, &no_skip()).map(|report| report.problems), Some(vec![]));
    }

    #[test]
    fn a_condition_file_that_does_not_read() {
        let root = cases_books("cond-unread", r#"{"tags": ["odd"]}"#);
        std::fs::write(root.join("cases/a/tags.json"), r#"{"tags": ["ok"]}"#).unwrap();
        std::fs::write(root.join("cases/b/case.json"), "{ not json").unwrap();
        let expected = read_json(&root, "cases/b/case.json").unwrap_err();
        assert_eq!(expected.to_string().split('(').next(), Some("cases/b/case.json: file: not valid JSON "));
        assert_eq!(check(&root, &no_skip()).map(|report| report.problems), Some(vec![expected]));
    }

    #[test]
    fn a_record_that_does_not_read() {
        let root = cases_books("record-unread", "{ not json");
        std::fs::write(root.join("cases/a/tags.json"), r#"{"tags": ["ok"]}"#).unwrap();
        std::fs::write(root.join("cases/b/case.json"), r#"{"status": "done"}"#).unwrap();
        let expected = read_json(&root, "cases/b/tags.json").unwrap_err();
        assert_eq!(check(&root, &no_skip()).map(|report| report.problems), Some(vec![expected]));
    }

    #[test]
    fn two_lists_on_a_file_that_does_not_read() {
        let root = scratch(
            "two-unread",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t",
                      "lists": [{"name": "a", "file": "eq.json", "ids": "[].id"}, {"name": "b", "file": "eq.json", "ids": "[].g"}],
                      "uses": [{"files": "rec.json", "field": "x", "list": "a"}, {"files": "rec.json", "field": "y", "list": "b"}]}"#,
                ),
                ("eq.json", "{ not json"),
                ("rec.json", r#"{"x": "p", "y": "q"}"#),
            ],
        );
        let expected = read_json(&root, "eq.json").unwrap_err();
        assert_eq!(check(&root, &no_skip()).map(|report| report.problems), Some(vec![expected]));
    }

    #[test]
    fn same_as_is_checked_on_the_lists_a_tool_leaves_here() {
        let root = scratch(
            "same-as",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "t", "prefixes": {"std": "https://example.org/std/"},
                      "lists": [{"name": "areas", "file": "areas.json", "ids": "[].id"}]}"#,
                ),
                ("areas.json", r#"[{"id": "a", "same_as": ["std:A", "std:A"]}, {"id": "b", "same_as": ["std:A", "no space"]}]"#),
            ],
        );
        assert_eq!(
            lines(check(&root, &no_skip())),
            ["areas.json: [0].same_as[1]: duplicate same_as entry \"std:A\"", "areas.json: [1].same_as[1]: has a space inside"]
        );
        assert_eq!(notes(check(&root, &no_skip())), ["areas.json: [1].same_as[0]: \"std:A\" is also the same_as of \"a\""]);
        assert!(notes(check(&root, &skipping(&["areas.json"]))).is_empty());
    }
}
