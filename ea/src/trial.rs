//! `ea trial`: the agent trial, counted. Each case under `trial/` was planned twice by a fresh
//! agent from what it had at its start, once with the look-up output it saved and once without.
//! The judge marked both plans against a checklist drawn from the case's review, without knowing
//! which plan had the look-up. Two counts are made, each case marked better, worse or even and
//! the marks judged by the rehearsal's rule (`chance`): the checklist, and the plans' id forms
//! against the case's tags.

use crate::chance::{self, Mark, Tally};
use crate::model::{Checklist, Form, Item, Label, Lists, Repo, Source, Tags, TrialCase};
use crate::problem::Problem;
use crate::text;
use std::collections::BTreeSet;

/// The three lines that say what the trial is, and what it is not.
const HEADER: &str = "\
The agent trial: each case in trial/ was planned twice by a fresh agent from what it had at its
start, once with the look-up output it saved and once without, and judged without knowing which
was which. A plan is not run: this measures what a plan foresees, not how the case went.
";

/// The fields of the id form, as the form names them. The last is the set of hypothesis kinds.
const FIELDS: [&str; 5] = ["methods", "hold_back", "goes_wrong", "faults_from", "hypotheses"];

/// The ids of one form or one case's tags, field by field.
type Sets<'a> = [BTreeSet<&'a str>; 5];

/// The id that the lists give to "nothing", as in "nothing held back".
const NONE: &str = "none";

/// A row of a count, with its case's mark; or the reason the case is not scored in it.
type Scored = Result<(Vec<String>, Mark), &'static str>;

/// The two labels, X first.
const LABELS: [Label; 2] = [Label::X, Label::Y];

fn name(label: Label) -> &'static str {
    match label {
        Label::X => "X",
        Label::Y => "Y",
    }
}

fn index(label: Label) -> usize {
    match label {
        Label::X => 0,
        Label::Y => 1,
    }
}

fn other(label: Label) -> Label {
    match label {
        Label::X => Label::Y,
        Label::Y => Label::X,
    }
}

/// Where a trial folder's case stands in the books.
enum Standing<'a> {
    Closed(&'a Tags),
    NotClosed,
    /// Names no case: refused by `problems` before the counts are made.
    Unknown,
}

fn standing<'a>(repo: &'a Repo, id: &str) -> Standing<'a> {
    if let Some(case) = repo.cases.iter().find(|case| case.id == id) {
        return Standing::Closed(case.tags.as_ref().expect("refused by trial::problems"));
    }
    if repo.in_progress.iter().any(|(folder, _)| folder == id) { Standing::NotClosed } else { Standing::Unknown }
}

/// What the trial's files say that disagrees: with the books, with each other, with the hash
/// committed before the key was opened, or with the order the steps are taken in. Every file has
/// read. The folder of a case not yet closed is left for when it is, but for its hash.
pub fn problems(repo: &Repo, cases: &[TrialCase]) -> Vec<Problem> {
    let mut problems = Vec::new();
    // Two keys with one salt hash alike: the judge would see which cases share a label, and one
    // opened key would open the rest.
    let mut hashes: Vec<(&str, &str)> = Vec::new();
    for trial in cases {
        let Some(hash) = &trial.committed else { continue };
        match hashes.iter().find(|(seen, _)| seen == hash) {
            Some((_, first)) => problems.push(Problem::new(
                format!("trial/{}/key.sha256", trial.id),
                "hash",
                format!("the same as trial/{first}/key.sha256; each key needs a salt of its own"),
            )),
            None => hashes.push((hash, &trial.id)),
        }
    }
    for trial in cases {
        let folder = format!("trial/{}", trial.id);
        let Some(case) = repo.cases.iter().find(|case| case.id == trial.id) else {
            if !repo.in_progress.iter().any(|(id, _)| *id == trial.id) {
                problems.push(Problem::new(&folder, "folder", "names no case under cases/"));
            }
            continue;
        };
        let Some(tags) = &case.tags else {
            problems.push(Problem::new(&folder, "tags", "the case has no tags to score against"));
            continue;
        };
        if let Some(checklist) = &trial.checklist {
            checklist_problems(&format!("{folder}/checklist.json"), checklist, tags, &mut problems);
        }
        order_problems(&folder, trial, &mut problems);
        judgment_problems(&folder, trial, &mut problems);
        key_problems(&folder, trial, &mut problems);
    }
    problems
}

/// The steps in their order, as far as the files show it: the checklist before any plan, and the
/// judgments before the key. A key opened while a checklist waits to be judged would let the judge
/// know which plan had the look-up. A checklist with no items has nothing to judge, so its key may
/// be opened at once.
fn order_problems(folder: &str, trial: &TrialCase, problems: &mut Vec<Problem>) {
    if trial.checklist.is_none() && trial.forms.iter().any(Option::is_some) {
        problems.push(Problem::new(folder, "checklist.json", "missing; the checklist is committed before any plan"));
    }
    let to_judge = trial.checklist.as_ref().is_some_and(|checklist| !checklist.items.is_empty());
    if to_judge && trial.key.is_some() && trial.judgments.is_none() {
        problems.push(Problem::new(
            format!("{folder}/key.json"),
            "judgments.json",
            "missing; the key is opened only after the judgments are committed",
        ));
    }
}

/// A checklist names each review line and rule it draws on, once an item id is not used twice;
/// and it accounts for every review line and every rule the case added, by an item or a dropped
/// entry, so that nothing of the review is left out without a reason.
fn checklist_problems(file: &str, checklist: &Checklist, tags: &Tags, problems: &mut Vec<Problem>) {
    let mut ids = BTreeSet::new();
    for (i, item) in checklist.items.iter().enumerate() {
        if !ids.insert(item.id.as_str()) {
            problems.push(Problem::new(file, format!("items[{i}].id"), format!("{} is used twice", item.id)));
        }
    }
    let items = checklist.items.iter().enumerate().map(|(i, item)| (format!("items[{i}].from"), &item.from));
    let dropped = checklist.dropped.iter().enumerate().map(|(i, line)| (format!("dropped[{i}].from"), &line.from));
    let (mut lines, mut rules) = (BTreeSet::new(), BTreeSet::new());
    for (field, from) in items.chain(dropped) {
        match from {
            Source::Review(line) => {
                if *line > tags.review.len() {
                    problems.push(Problem::new(file, field, format!("names review line {line}; the case has {}", tags.review.len())));
                }
                lines.insert(*line);
            }
            Source::Rule(rule) => {
                if !tags.rules_added.contains(rule) {
                    problems.push(Problem::new(file, field, format!("names rule {rule}, which the case did not add")));
                }
                rules.insert(rule.as_str());
            }
        }
    }
    for line in (1..=tags.review.len()).filter(|line| !lines.contains(line)) {
        problems.push(Problem::new(file, "from", format!("review line {line} is named by no item and no dropped entry")));
    }
    for rule in tags.rules_added.iter().filter(|rule| !rules.contains(rule.as_str())) {
        problems.push(Problem::new(file, "from", format!("rule {rule} is named by no item and no dropped entry")));
    }
}

/// Judgments mark every item of the checklist for both labels, and nothing else.
fn judgment_problems(folder: &str, trial: &TrialCase, problems: &mut Vec<Problem>) {
    let Some(judgments) = &trial.judgments else { return };
    let file = format!("{folder}/judgments.json");
    let Some(checklist) = &trial.checklist else {
        problems.push(Problem::new(&file, "checklist", "there is no checklist.json to judge against"));
        return;
    };
    for label in LABELS {
        let marked = &judgments[index(label)];
        for item in checklist.items.iter().filter(|item| !marked.iter().any(|(id, _)| *id == item.id)) {
            problems.push(Problem::new(&file, name(label), format!("misses item {}", item.id)));
        }
        for (id, _) in marked.iter().filter(|(id, _)| !checklist.items.iter().any(|item| item.id == *id)) {
            problems.push(Problem::new(&file, format!("{}.{id}", name(label)), "names no item on the checklist"));
        }
    }
}

/// An opened key has its hash beside it, committed before it was opened, and matches it.
fn key_problems(folder: &str, trial: &TrialCase, problems: &mut Vec<Problem>) {
    let Some(key) = &trial.key else { return };
    match &trial.committed {
        None => {
            problems.push(Problem::new(format!("{folder}/key.json"), "key.sha256", "missing; the key's hash is committed before the key"))
        }
        Some(hash) if *hash != key.sha256 => problems.push(Problem::new(format!("{folder}/key.sha256"), "hash", "does not match key.json")),
        Some(_) => {}
    }
}

/// The whole output.
pub fn text(repo: &Repo, lists: &Lists, cases: &[TrialCase]) -> String {
    let head = |cells: &[&str]| cells.iter().map(|cell| cell.to_string()).collect::<Vec<String>>();
    let mut checklist_rows = vec![head(&["case", "items", "with", "without", "with the look-up"])];
    let mut form_rows = vec![head(&["case", "won", "lost", "even", "left out", "with the look-up"])];
    let (mut by_checklist, mut by_form) = (Tally::default(), Tally::default());
    let (mut checklist_left, mut form_left) = (0, 0);
    let mut not_scored: Vec<Vec<String>> = Vec::new();
    let mut off_the_lists: Vec<Vec<String>> = Vec::new();
    let on_the_lists = list_ids(lists);

    for trial in cases {
        let (by_items, by_ids) = match standing(repo, &trial.id) {
            Standing::Unknown => continue,
            Standing::NotClosed => (Err("not closed yet"), Err("not closed yet")),
            Standing::Closed(tags) => {
                off_the_lists.extend(ids_on_no_list(trial, &on_the_lists));
                (checklist_count(trial), form_count(trial, tags))
            }
        };
        if let Some(why) = reasons(by_items.as_ref().err().copied(), by_ids.as_ref().err().copied()) {
            not_scored.push(vec![trial.id.clone(), why]);
        }
        match by_items {
            Ok((row, mark)) => {
                by_checklist.add(mark);
                checklist_rows.push(row);
            }
            Err(_) => checklist_left += 1,
        }
        match by_ids {
            Ok((row, mark)) => {
                by_form.add(mark);
                form_rows.push(row);
            }
            Err(_) => form_left += 1,
        }
    }

    let mut parts = vec![HEADER.to_string()];
    parts.push(format!(
        "1. The checklist: items drawn from the case's review, judged blind\n{}{}\n",
        text::columns(&checklist_rows, ""),
        by_checklist.summary(checklist_left)
    ));
    parts.push(format!(
        "2. The id form: each plan's ids against the case's tags, field by field\n{}{}\n",
        text::columns(&form_rows, ""),
        by_form.summary(form_left)
    ));
    if !not_scored.is_empty() {
        parts.push(format!("Not scored\n{}", text::columns(&not_scored, "")));
    }
    if !off_the_lists.is_empty() {
        parts.push(format!("Ids on no list\n{}", text::columns(&off_the_lists, "")));
    }
    parts.join("\n")
}

/// Why a case is not scored, in one line: the same reason in both counts is said once.
fn reasons(by_items: Option<&str>, by_ids: Option<&str>) -> Option<String> {
    match (by_items, by_ids) {
        (Some(a), Some(b)) if a == b => Some(format!("every count: {a}")),
        (Some(a), Some(b)) => Some(format!("checklist: {a}; id form: {b}")),
        (Some(a), None) => Some(format!("checklist: {a}")),
        (None, Some(b)) => Some(format!("id form: {b}")),
        (None, None) => None,
    }
}

/// Count 1: how many of the checklist's items each plan meets, as the judge marked them.
fn checklist_count(trial: &TrialCase) -> Scored {
    let checklist = trial.checklist.as_ref().ok_or("no checklist yet")?;
    if checklist.items.is_empty() {
        return Err("no checklist items");
    }
    let judgments = trial.judgments.as_ref().ok_or("not judged yet")?;
    let key = trial.key.as_ref().ok_or("key not opened")?;
    let yes = |label: Label| judgments[index(label)].iter().filter(|(_, yes)| *yes).count() as u64;
    let (with, without) = (yes(key.look_up), yes(other(key.look_up)));
    let mark = chance::mark(with, 1, without, 1);
    let row = vec![trial.id.clone(), checklist.items.len().to_string(), with.to_string(), without.to_string(), mark.word().to_string()];
    Ok((row, mark))
}

/// Count 2: field by field, the plan whose ids agree better with the case's tags, by the share of
/// ids they hold in common.
fn form_count(trial: &TrialCase, tags: &Tags) -> Scored {
    let [x, y] = &trial.forms;
    let x = x.as_ref().ok_or("plan X not written")?;
    let y = y.as_ref().ok_or("plan Y not written")?;
    let key = trial.key.as_ref().ok_or("key not opened")?;
    let (with, without) = if key.look_up == Label::X { (x, y) } else { (y, x) };
    let (with, without, case) =
        (saying_nothing_once(form_sets(with)), saying_nothing_once(form_sets(without)), saying_nothing_once(tag_sets(tags)));
    let (mut won, mut lost, mut even, mut left_out) = (0u64, 0u64, 0u64, 0u64);
    for i in 0..FIELDS.len() {
        if with[i].is_empty() && without[i].is_empty() && case[i].is_empty() {
            left_out += 1;
            continue;
        }
        let (a, b) = (score(&with[i], &case[i]), score(&without[i], &case[i]));
        match chance::mark(a.0, a.1, b.0, b.1) {
            Mark::Better => won += 1,
            Mark::Worse => lost += 1,
            Mark::Even => even += 1,
        }
    }
    let mark = chance::mark(won, 1, lost, 1);
    let row = [trial.id.clone(), won.to_string(), lost.to_string(), even.to_string(), left_out.to_string(), mark.word().to_string()];
    Ok((row.to_vec(), mark))
}

/// The sets with the id `none` taken out. The lists give "nothing" an id, and the tags of a closed
/// case must name it rather than leave a field empty; a plan may say it either way. Both are the
/// same answer, so both become the empty set.
fn saying_nothing_once(mut sets: Sets<'_>) -> Sets<'_> {
    for set in &mut sets {
        set.remove(NONE);
    }
    sets
}

/// A plan's share of the case's ids in one field: the ids both hold over the ids either holds.
/// When neither holds any, the plan rightly said "none", and the share is whole.
fn score(plan: &BTreeSet<&str>, case: &BTreeSet<&str>) -> (u64, u64) {
    let either = plan.union(case).count() as u64;
    if either == 0 { (1, 1) } else { (plan.intersection(case).count() as u64, either) }
}

fn set(ids: &[String]) -> BTreeSet<&str> {
    ids.iter().map(String::as_str).collect()
}

fn form_sets(form: &Form) -> Sets<'_> {
    let kinds = form.hypotheses.iter().map(|(_, kind)| kind.as_str()).collect();
    [set(&form.methods), set(&form.hold_back), set(&form.goes_wrong), set(&form.faults_from), kinds]
}

fn tag_sets(tags: &Tags) -> Sets<'_> {
    let kinds = tags.hypotheses.iter().map(|(_, kind)| kind.as_str()).collect();
    [set(&tags.methods), set(&tags.hold_back), set(&tags.goes_wrong), set(&tags.faults_from), kinds]
}

/// The ids on each list, in the order of `FIELDS`.
fn list_ids(lists: &Lists) -> Sets<'_> {
    let methods = lists.methods.iter().flatten().map(|method| method.id.as_str()).collect();
    [methods, item_ids(&lists.hold_back), item_ids(&lists.goes_wrong), item_ids(&lists.faults_from), item_ids(&lists.hypothesis_kinds)]
}

fn item_ids(list: &Option<Vec<Item>>) -> BTreeSet<&str> {
    list.iter().flatten().map(|item| item.id.as_str()).collect()
}

/// One row for each plan and field that names ids on no list. A plan is named `with` or `without`
/// once the key is opened, and by its label before.
fn ids_on_no_list(trial: &TrialCase, on_the_lists: &Sets) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for label in LABELS {
        let Some(form) = &trial.forms[index(label)] else { continue };
        let plan = match &trial.key {
            Some(key) if key.look_up == label => "with",
            Some(_) => "without",
            None => name(label),
        };
        for (i, ids) in form_sets(form).iter().enumerate() {
            let off: Vec<&str> = ids.iter().filter(|id| !on_the_lists[i].contains(*id)).copied().collect();
            if !off.is_empty() {
                rows.push(vec![trial.id.clone(), format!("{plan}: {}: {}", FIELDS[i], off.join(", "))]);
            }
        }
    }
    rows
}
