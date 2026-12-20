//! What has been done, as four grids: the closed cases by equipment group and question, the
//! methods by use, the hypotheses by kind and verdict, and the ticks by record.
//!
//! The first three go by the tags of the done cases; the fourth goes by the records that a done
//! case reads. Each grid adds up: a machine kind in no group, a method, a kind or a tick on no
//! list, and a hypothesis that has no kind or no verdict yet, stand in a row or a column of
//! their own, which is there only when it is needed.
//!
//! Each grid is counted once, and printed as text or as JSON from the same counts. The JSON has
//! every row and every column, and goes by ids where the text goes by titles: what the text
//! gives words of its own (no group, no kind, on no list) is null there, and a method or a kind
//! on no list is marked as such.

use crate::methods;
use crate::model::{Group, Lists, Repo, Verdict};
use crate::text;
use serde_json::{Map, Value, json};

/// A row of the second grid: a method, whether it is on the list, and the closed cases that used it.
type MethodRow<'a> = (&'a str, bool, Vec<methods::Use<'a>>);

/// A row of the third grid: a kind or None, whether it is on the list, and its count under each of `VERDICTS`.
type KindRow<'a> = (Option<&'a str>, bool, [usize; 4]);

/// A row of the fourth grid: a question or None, and its ticks, each with how many records have it.
type TickRow<'a> = (Option<&'a str>, Vec<(&'a str, usize)>);

/// The four grids, each under its head and a blank line, with a blank line between them.
pub fn text(repo: &Repo, lists: &Lists) -> String {
    let grids = [
        (
            "Closed cases by group and question (a case counts under each question it answers)".to_string(),
            by_group_and_question(repo, lists),
        ),
        ("Methods by use".to_string(), methods_by_use(repo, lists)),
        ("Hypotheses by kind and verdict".to_string(), by_kind_and_verdict(repo, lists)),
        (ticked(repo), ticks_by_record(repo, lists)),
    ];
    grids.map(|(head, body)| format!("{head}\n\n{body}")).join("\n")
}

/// The four grids as one JSON object, a key for each, and the closed cases that have no tags
/// and are left out of the first three.
pub fn json(repo: &Repo, lists: &Lists) -> String {
    let groups: Vec<Value> = groups(repo, lists)
        .iter()
        .map(|(group, counts)| {
            let questions: Map<String, Value> = (1..=5).zip(counts).map(|(question, n)| (question.to_string(), json!(n))).collect();
            json!({"group": group.map(|group| &group.id), "title": group.map(|group| group.title.trim()), "questions": questions})
        })
        .collect();
    let methods: Vec<Value> = methods_used(repo, lists)
        .iter()
        .map(|(id, listed, uses)| {
            let cases: Vec<Value> = uses.iter().map(|(case, _)| json!({"id": case.id, "short": methods::short(case)})).collect();
            json!({"id": id, "listed": listed, "cases": cases})
        })
        .collect();
    let kinds: Vec<Value> = kinds_and_verdicts(repo, lists)
        .0
        .iter()
        .map(|(kind, listed, counts)| {
            let mut row = Map::new();
            row.insert("kind".to_string(), json!(kind));
            row.insert("listed".to_string(), json!(listed));
            for (verdict, n) in VERDICTS.iter().zip(counts) {
                row.insert(verdict.map_or("no_verdict", Verdict::word).to_string(), json!(n));
            }
            Value::Object(row)
        })
        .collect();
    let questions: Vec<Value> = ticks(repo, lists)
        .iter()
        .map(|(question, ticks)| {
            let ticks: Vec<Value> = ticks.iter().map(|(id, records)| json!({"id": id, "records": records})).collect();
            json!({"question": question, "ticks": ticks})
        })
        .collect();
    let untagged: Vec<&str> = repo.cases.iter().filter(|case| case.tags.is_none()).map(|case| case.id.as_str()).collect();
    let all = json!({
        "cases_by_group_and_question": groups,
        "methods_by_use": methods,
        "hypotheses_by_kind_and_verdict": kinds,
        "ticks_by_record": {"read": repo.records.len(), "ticked": ticked_records(repo), "questions": questions},
        "untagged": untagged,
    });
    format!("{all:#}\n")
}

/// The rows of the first grid: each group in the order of the list, then None for the machine
/// kinds in no group when a case has one, with how many cases answer each question from 1 to 5.
fn groups<'a>(repo: &Repo, lists: &'a Lists) -> Vec<(Option<&'a Group>, [usize; 5])> {
    // The group of each tagged case, by its id, and the questions the case answers.
    let cases: Vec<(Option<&str>, Vec<u8>)> = repo
        .cases
        .iter()
        .filter_map(|case| Some((lists.group_of(&case.tags.as_ref()?.machine).map(|group| group.id.as_str()), case.questions())))
        .collect();
    let counts = |group: Option<&str>| -> [usize; 5] {
        std::array::from_fn(|i| cases.iter().filter(|(of, questions)| *of == group && questions.contains(&(i as u8 + 1))).count())
    };
    let mut rows: Vec<(Option<&Group>, [usize; 5])> =
        lists.equipment.iter().flatten().map(|group| (Some(group), counts(Some(&group.id)))).collect();
    if cases.iter().any(|(group, _)| group.is_none()) {
        rows.push((None, counts(None)));
    }
    rows
}

/// A row for each group in the order of the list, a column for each question. A case counts
/// under each question it answers, so a row may add to more than its cases. A cell with no
/// case is a dot.
fn by_group_and_question(repo: &Repo, lists: &Lists) -> String {
    let mut rows: Vec<Vec<String>> = vec![std::iter::once(String::new()).chain((1..=5).map(|question| question.to_string())).collect()];
    for (group, counts) in groups(repo, lists) {
        let title = match group {
            Some(group) if group.title.trim().is_empty() => group.id.as_str(),
            Some(group) => group.title.trim(),
            None => "no group",
        };
        let cells = counts.map(|n| if n == 0 { ".".to_string() } else { n.to_string() });
        rows.push(std::iter::once(title.to_string()).chain(cells).collect());
    }
    text::columns(&rows, "")
}

/// The methods, the most used first and in the order of the list among equals, each with
/// whether it is on the list and the closed cases that used it. A method that is on no list
/// comes after the listed ones among its equals.
fn methods_used<'a>(repo: &'a Repo, lists: &'a Lists) -> Vec<MethodRow<'a>> {
    let listed: Vec<&str> = lists.methods.iter().flatten().map(|method| method.id.as_str()).collect();
    let mut ids = listed.clone();
    for used in repo.cases.iter().filter_map(|case| case.tags.as_ref()).flat_map(|tags| &tags.methods) {
        if !ids.contains(&used.as_str()) {
            ids.push(used);
        }
    }
    let mut used: Vec<MethodRow> = ids.iter().map(|id| (*id, listed.contains(id), methods::uses(repo, id))).collect();
    // The sort is stable, so methods used as often stay in the order they had.
    used.sort_by_key(|(_, _, uses)| std::cmp::Reverse(uses.len()));
    used
}

/// A row for each method: how many closed cases used it, and under it the cases by their short
/// names, each name whole on a line.
fn methods_by_use(repo: &Repo, lists: &Lists) -> String {
    let rows: Vec<(Vec<String>, String)> = methods_used(repo, lists)
        .iter()
        .map(|(id, _, uses)| {
            let cases: Vec<String> = uses.iter().map(|(case, _)| text::whole(methods::short(case))).collect();
            (vec![uses.len().to_string(), id.to_string()], cases.join("; "))
        })
        .collect();
    text::rows(&rows, "")
}

/// The columns of the third grid, in order: each verdict, then None for no verdict yet.
const VERDICTS: [Option<Verdict>; 4] = [Some(Verdict::Supported), Some(Verdict::Rejected), Some(Verdict::CannotTell), None];

/// The rows of the third grid, over the hypotheses of the tagged cases: each kind in the order
/// of the list, then a kind on no list, then None for no kind when a hypothesis has none; each
/// with whether it is on the list and its count under each of `VERDICTS`. With them, whether any
/// hypothesis has no verdict yet.
fn kinds_and_verdicts<'a>(repo: &'a Repo, lists: &'a Lists) -> (Vec<KindRow<'a>>, bool) {
    let all: Vec<(Option<&str>, Option<Verdict>)> = repo
        .cases
        .iter()
        .filter(|case| case.tags.is_some())
        .flat_map(|case| {
            case.hypotheses.iter().map(move |hypothesis| {
                let kind = case.kind_of(&hypothesis.id).map(str::trim).filter(|kind| !kind.is_empty());
                (kind, case.verdict_of(&hypothesis.id).map(|entry| entry.verdict))
            })
        })
        .collect();
    let listed: Vec<Option<&str>> = lists.hypothesis_kinds.iter().flatten().map(|item| Some(item.id.as_str())).collect();
    let mut kinds = listed.clone();
    for (kind, _) in all.iter().filter(|(kind, _)| kind.is_some()) {
        if !kinds.contains(kind) {
            kinds.push(*kind);
        }
    }
    // What has no kind comes after every kind.
    if all.iter().any(|(kind, _)| kind.is_none()) {
        kinds.push(None);
    }
    let rows = kinds
        .into_iter()
        .map(|kind| {
            let counts = VERDICTS.map(|verdict| all.iter().filter(|found| **found == (kind, verdict)).count());
            (kind, kind.is_some() && listed.contains(&kind), counts)
        })
        .collect();
    (rows, all.iter().any(|(_, verdict)| verdict.is_none()))
}

/// A row for each kind of hypothesis, a column for each verdict, and one for no verdict when a
/// hypothesis has none yet.
fn by_kind_and_verdict(repo: &Repo, lists: &Lists) -> String {
    let (kinds, unjudged) = kinds_and_verdicts(repo, lists);
    let columns = if unjudged { 4 } else { 3 };
    let head = VERDICTS[..columns].iter().map(|verdict| verdict.map_or("no verdict", Verdict::plain).to_string());
    let mut rows: Vec<Vec<String>> = vec![std::iter::once(String::new()).chain(head).collect()];
    for (kind, _, counts) in kinds {
        let counts = counts[..columns].iter().map(|n| n.to_string());
        rows.push(std::iter::once(kind.unwrap_or("no kind").to_string()).chain(counts).collect());
    }
    text::columns(&rows, "")
}

/// How many of the records that a closed case reads are ticked.
fn ticked_records(repo: &Repo) -> usize {
    repo.records.iter().filter(|record| record.shape.as_ref().is_some_and(|ticks| !ticks.is_empty())).count()
}

/// The head of the fourth grid.
fn ticked(repo: &Repo) -> String {
    format!("Ticks by record ({} of the {} records read by a closed case are ticked)", ticked_records(repo), repo.records.len())
}

/// The rows of the fourth grid: each question about a dataset's shape, in the order of the
/// list, with each of its ticks and the number of records that have it; then None with the ticks
/// that are on no list, when a record has one. A record counts once for a tick.
fn ticks<'a>(repo: &'a Repo, lists: &'a Lists) -> Vec<TickRow<'a>> {
    let with = |tick: &str| repo.records.iter().filter(|record| record.shape.iter().flatten().any(|found| found == tick)).count();
    let mut rows: Vec<TickRow> = lists
        .data_shape
        .iter()
        .flatten()
        .map(|question| (Some(question.question.as_str()), question.ticks.iter().map(|(id, _)| (id.as_str(), with(id))).collect()))
        .collect();
    let listed = lists.ticks().unwrap_or_default();
    let mut unlisted: Vec<&str> = Vec::new();
    for tick in repo.records.iter().flat_map(|record| record.shape.iter().flatten()).map(String::as_str) {
        if !listed.contains(&tick) && !unlisted.contains(&tick) {
            unlisted.push(tick);
        }
    }
    if !unlisted.is_empty() {
        rows.push((None, unlisted.iter().map(|tick| (*tick, with(tick))).collect()));
    }
    rows
}

/// A row for each question about a dataset's shape, and under it each of its ticks with the
/// number of records that have it, the two on one line. The ticks that are on no list stand
/// under a row of their own.
fn ticks_by_record(repo: &Repo, lists: &Lists) -> String {
    let rows: Vec<(Vec<String>, String)> = ticks(repo, lists)
        .iter()
        .map(|(question, ticks)| {
            let counted: Vec<String> = ticks.iter().map(|(tick, n)| text::whole(&format!("{tick} {n}"))).collect();
            (vec![question.unwrap_or("on no list").to_string()], counted.join(", "))
        })
        .collect();
    text::rows(&rows, "")
}
