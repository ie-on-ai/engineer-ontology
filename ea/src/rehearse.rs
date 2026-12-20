//! `ea rehearse`: each closed case with tags is hidden in turn, and the look-up is asked what a
//! new case would ask, by its record and its machine kind. Two counts are made against a blind
//! pick of the same size: the tick filter, and the like cases in two views.

use crate::chance::{self, Mark, Tally};
use crate::like::{self, Ask};
use crate::methods::fits;
use crate::model::{Case, Lists, Record, Repo, Tags};
use crate::{check, load, text};

/// The three lines that say what the rehearsal is, and what it is not.
const HEADER: &str = "\
Rehearsal of the look-up: each closed case with tags is hidden in turn, and the look-up is asked
what a new case would ask, by its record and its machine kind. The lists and the tags were written
with every case in view, so this is a rehearsal, not a proof.
";

/// The two views of the like cases: the name, and whether the cases that read the record are hidden.
const VIEWS: [(&str, bool); 2] = [("new data", true), ("all cases", false)];

/// One unit's row in the like-cases count of a view.
struct Shown {
    shown: usize,
    methods: Share,
    failures: Share,
    visible: usize,
}

/// Of the cases that share a method, or a failure, with a unit: how many the look-up shows, how
/// many are visible, and how that compares with a blind pick.
struct Share {
    shown: usize,
    visible: usize,
    mark: Mark,
}

/// The tags of a unit: a case is a unit only when it has them.
fn tags_of(case: &Case) -> &Tags {
    case.tags.as_ref().expect("a unit has tags")
}

/// The record of a case, read from `datasets/` as a new case's record is, or the first reason that
/// the tool would refuse to answer for it and its machine kind as it would for a new case.
fn record_or_refusal(repo: &Repo, lists: &Lists, tags_machine: &str, record_name: &str) -> Result<Record, String> {
    if !repo.record_files.iter().any(|file| file == record_name) {
        return Err(format!("record {record_name} is not in datasets/"));
    }
    let Some(record) = load::records::named(&repo.root, record_name, &mut Vec::new()) else {
        return Err(format!("record {record_name} does not read"));
    };
    if record.shape.as_ref().is_none_or(Vec::is_empty) {
        return Err(format!("record {record_name} has no ticks"));
    }
    if !check::ticks_of(&record, lists).is_empty() {
        return Err(format!("record {record_name} has a tick on no list"));
    }
    if !lists.machine_kinds().unwrap_or_default().contains(&tags_machine) {
        return Err(format!("machine kind {tags_machine} is on no list"));
    }
    Ok(record)
}

/// The values of a list, each once, in order.
fn once(values: &[String]) -> Vec<&str> {
    like::each_once(values.iter().map(String::as_str))
}

/// Whether two lists of ids have one in common.
fn meet(left: &[&str], right: &[String]) -> bool {
    right.iter().any(|id| left.contains(&id.as_str()))
}

/// The reason that count 1 is not made for a case that used a method that is on no list: the ids
/// in the order the tags give them, each once. Such a method counts in m but can never be kept.
fn off_the_list(lists: &Lists, tags: &Tags) -> Option<String> {
    let methods = lists.methods.as_deref().unwrap_or_default();
    let off: Vec<&str> = once(&tags.methods).into_iter().filter(|id| !methods.iter().any(|method| method.id == *id)).collect();
    (!off.is_empty()).then(|| format!("the tick filter: method {} on no list", off.join(", ")))
}

/// Count 1 for a unit: what the ticks of its record allow against the methods it used. The row
/// is its record, "k of M", the methods used, those kept, the number a blind pick keeps, and the mark.
fn tick_filter(lists: &Lists, case: &Case, record: &Record) -> Result<(Vec<String>, Mark), String> {
    let tags = tags_of(case);
    let methods = lists.methods.as_deref().unwrap_or_default();
    let ticks = record.shape.as_deref().unwrap_or_default();
    let allowed: Vec<&str> = methods.iter().filter(|method| fits(method, ticks)).map(|method| method.id.as_str()).collect();
    if let Some(why) = off_the_list(lists, tags) {
        return Err(why);
    }
    let used = once(&tags.methods);
    if used.is_empty() {
        return Err("the tick filter: no method used".to_string());
    }
    let kept = used.iter().filter(|id| allowed.contains(id)).count() as u64;
    let (k, m, total) = (allowed.len() as u64, used.len() as u64, methods.len() as u64);
    let mark = chance::mark(kept, k, m, total);
    let row = vec![
        case.id.clone(),
        record.name.clone(),
        format!("{k} of {total}"),
        m.to_string(),
        kept.to_string(),
        chance::by_chance(m, k, total),
        mark.word().to_string(),
    ];
    Ok((row, mark))
}

/// Whether `other` is out of sight while `case` is hidden: the case itself, and in the new-data
/// view every case that reads the same record.
fn is_hidden(case: &Case, record: &Record, hide_readers: bool, other: &Case) -> bool {
    other.id == case.id || (hide_readers && other.records_read().contains(&record.name.as_str()))
}

/// The cases with tags that are in sight while `case` is hidden.
fn visible<'a>(repo: &'a Repo, case: &Case, record: &Record, hide_readers: bool) -> Vec<&'a Case> {
    repo.cases.iter().filter(|other| other.tags.is_some() && !is_hidden(case, record, hide_readers, other)).collect()
}

/// What a unit is asked in one view: the cases in sight, and the ids the look-up shows among them,
/// as `ea like --record R --machine K` shows them on the books without the hidden cases.
fn view<'a>(repo: &'a Repo, lists: &Lists, case: &Case, record: &Record, hide_readers: bool) -> (Vec<&'a Case>, Vec<&'a str>) {
    let tags = tags_of(case);
    let visible = visible(repo, case, record, hide_readers);
    if visible.is_empty() {
        return (visible, Vec::new());
    }
    let ask = Ask { machines: vec![tags.machine.clone()], groups: Vec::new(), fails: Vec::new(), record: Some(record.clone()), all: false };
    let shown = like::named(repo, &visible, lists, &ask).ids();
    (visible, shown)
}

/// Counts 2 and 3 for a unit in one view: the look-up asked with the hidden cases out of sight.
/// How many cases it shows, and how many of them share a method and a failure with the unit
/// against how many of the visible ones do.
fn like_cases(repo: &Repo, lists: &Lists, case: &Case, record: &Record, hide_readers: bool, view_name: &str) -> Result<Shown, String> {
    let tags = tags_of(case);
    let (visible, shown) = view(repo, lists, case, record, hide_readers);
    if visible.is_empty() {
        return Err(format!("like cases, {view_name}: no case visible"));
    }
    if shown.is_empty() {
        return Err(format!("like cases, {view_name}: no case shown"));
    }
    let (methods, failures) = (once(&tags.methods), once(&tags.goes_wrong));
    let count = |share: &dyn Fn(&Case) -> bool| -> Share {
        let s = visible.iter().filter(|other| share(other)).count();
        let f = visible.iter().filter(|other| shown.contains(&other.id.as_str()) && share(other)).count();
        Share { shown: f, visible: s, mark: chance::mark(f as u64, shown.len() as u64, s as u64, visible.len() as u64) }
    };
    let by_method = count(&|other| other.tags.as_ref().is_some_and(|t| meet(&methods, &t.methods)));
    let by_failure = count(&|other| other.tags.as_ref().is_some_and(|t| meet(&failures, &t.goes_wrong)));
    Ok(Shown { shown: shown.len(), methods: by_method, failures: by_failure, visible: visible.len() })
}

/// The row of a unit in a like-cases section.
fn like_row(id: &str, shown: &Shown) -> Vec<String> {
    let of = |share: &Share| {
        [format!("{} of {}", share.shown, shown.shown), format!("{} of {}", share.visible, shown.visible), share.mark.word().to_string()]
    };
    let mut row = vec![id.to_string(), shown.shown.to_string()];
    row.extend(of(&shown.methods));
    row.extend(of(&shown.failures));
    row
}

/// The whole output but the line about cases without tags.
pub fn text(repo: &Repo, lists: &Lists) -> String {
    let units: Vec<&Case> = repo.cases.iter().filter(|case| case.tags.is_some()).collect();
    let head = |cells: &[&str]| cells.iter().map(|cell| cell.to_string()).collect::<Vec<String>>();

    let mut filter_rows = vec![head(&["case", "record", "allowed", "used", "kept", "by chance", "than chance"])];
    let mut filter = Tally::default();
    let like_head = head(&["case", "shown", "share a method", "of visible", "than chance", "share a failure", "of visible", "than chance"]);
    let mut like_rows = [vec![like_head.clone()], vec![like_head]];
    let mut by_method = [Tally::default(), Tally::default()];
    let mut by_failure = [Tally::default(), Tally::default()];
    let mut not_scored: Vec<Vec<String>> = Vec::new();

    for case in units {
        let tags = tags_of(case);
        let record = match record_or_refusal(repo, lists, &tags.machine, &case.dataset) {
            Ok(record) => record,
            Err(why) => {
                not_scored.push(vec![case.id.clone(), format!("every count: {why}")]);
                continue;
            }
        };
        let record = &record;
        let mut reasons: Vec<String> = Vec::new();
        match tick_filter(lists, case, record) {
            Ok((row, mark)) => {
                filter.add(mark);
                filter_rows.push(row);
            }
            Err(why) => reasons.push(why),
        }
        for (i, (view, hide_readers)) in VIEWS.into_iter().enumerate() {
            match like_cases(repo, lists, case, record, hide_readers, view) {
                Ok(shown) => {
                    by_method[i].add(shown.methods.mark);
                    by_failure[i].add(shown.failures.mark);
                    like_rows[i].push(like_row(&case.id, &shown));
                }
                Err(why) => reasons.push(why),
            }
        }
        if !reasons.is_empty() {
            not_scored.push(vec![case.id.clone(), reasons.join("; ")]);
        }
    }

    let all = repo.cases.iter().filter(|case| case.tags.is_some()).count();
    let mut parts = vec![HEADER.to_string()];
    parts.push(format!(
        "1. The tick filter: ea methods --for RECORD\n{}{}\n",
        text::columns(&filter_rows, ""),
        filter.summary(all - (filter_rows.len() - 1))
    ));
    let titles = [
        "2. Like cases, new data: the hidden case and every other case that reads its record are hidden",
        "3. Like cases, all cases: only the hidden case is hidden",
    ];
    for i in 0..2 {
        let left_out = all - (like_rows[i].len() - 1);
        parts.push(format!(
            "{}\n{}methods: {}\nfailures: {}\n",
            titles[i],
            text::columns(&like_rows[i], ""),
            by_method[i].summary(left_out),
            by_failure[i].summary(left_out)
        ));
    }
    if !not_scored.is_empty() {
        parts.push(format!("Not scored\n{}", text::columns(&not_scored, "")));
    }
    parts.join("\n")
}

/// What each closed case with tags will be asked, and what is hidden with it in the new-data view.
/// Nothing is counted and `like` is never asked.
pub fn plan(repo: &Repo, lists: &Lists) -> String {
    let mut rows = vec![["case", "record", "machine kind", "hidden with it"].map(String::from).to_vec()];
    let mut not_scored: Vec<Vec<String>> = Vec::new();
    for case in repo.cases.iter().filter(|case| case.tags.is_some()) {
        let tags = tags_of(case);
        let record = match record_or_refusal(repo, lists, &tags.machine, &case.dataset) {
            Ok(record) => record,
            Err(why) => {
                not_scored.push(vec![case.id.clone(), format!("every count: {why}")]);
                continue;
            }
        };
        let mut reasons: Vec<String> = Vec::new();
        if let Some(why) = off_the_list(lists, tags) {
            reasons.push(why);
        } else if tags.methods.is_empty() {
            reasons.push("the tick filter: no method used".to_string());
        }
        let others: Vec<&str> = repo
            .cases
            .iter()
            .filter(|other| other.tags.is_some() && other.id != case.id && is_hidden(case, &record, true, other))
            .map(|other| other.id.as_str())
            .collect();
        for (view, hide_readers) in VIEWS {
            if visible(repo, case, &record, hide_readers).is_empty() {
                reasons.push(format!("like cases, {view}: no case visible"));
            }
        }
        let hidden = if others.is_empty() { "-".to_string() } else { others.join(", ") };
        rows.push(vec![case.id.clone(), record.name.clone(), tags.machine.clone(), hidden]);
        if !reasons.is_empty() {
            not_scored.push(vec![case.id.clone(), reasons.join("; ")]);
        }
    }
    let mut parts = vec![String::from(
        "Rehearsal plan: what each closed case with tags will be asked, and what is hidden with it in the\nnew-data view. No count is made.\n",
    )];
    parts.push(text::columns(&rows, ""));
    if !not_scored.is_empty() {
        parts.push(format!("Not scored\n{}", text::columns(&not_scored, "")));
    }
    parts.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn copy_dir(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), &target).unwrap();
            }
        }
    }

    /// The ids among `ids` that `text` holds as whole ids: no id-letter stands before or after.
    fn whole_ids<'a>(text: &str, ids: &[&'a str]) -> Vec<&'a str> {
        let part_of_id = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let mut found: Vec<&str> = ids
            .iter()
            .copied()
            .filter(|id| {
                text.match_indices(id).any(|(at, _)| {
                    let before = text[..at].chars().next_back().is_none_or(|c| !part_of_id(c));
                    let after = text[at + id.len()..].chars().next().is_none_or(|c| !part_of_id(c));
                    before && after
                })
            })
            .collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn whole_ids_do_not_match_a_part_of_another() {
        assert_eq!(whole_ids("a-b-c and a-b", &["a-b", "a"]), vec!["a-b"]);
        assert_eq!(whole_ids("a-b-c", &["a-b", "a-b-c"]), vec!["a-b-c"]);
    }

    #[test]
    fn the_cases_counted_are_those_ea_like_prints_without_the_hidden() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rehearse");
        let (mut repo, problems) = load::load(&fixture);
        assert!(problems.is_empty());
        let lists = repo.lists.take().expect("the fixture has lists");
        let mut checked = 0;
        for (n, case) in repo.cases.iter().filter(|case| case.tags.is_some()).enumerate() {
            let tags = case.tags.as_ref().unwrap();
            let Ok(record) = record_or_refusal(&repo, &lists, &tags.machine, &case.dataset) else { continue };
            for (view_no, (name, hide_readers)) in VIEWS.into_iter().enumerate() {
                let (_, shown) = view(&repo, &lists, case, &record, hide_readers);
                let root = std::env::temp_dir().join(format!("ea-unit-rehearse-{}-{n}-{view_no}", std::process::id()));
                let _ = fs::remove_dir_all(&root);
                copy_dir(&fixture, &root);
                for other in repo.cases.iter().filter(|other| is_hidden(case, &record, hide_readers, other)) {
                    fs::remove_dir_all(root.join("cases").join(&other.id)).unwrap();
                }
                let (mut copy, problems) = load::load(&root);
                assert!(problems.is_empty(), "{}: {name}", case.id);
                let copy_lists = copy.lists.take().unwrap();
                let ask = Ask {
                    machines: vec![tags.machine.clone()],
                    groups: Vec::new(),
                    fails: Vec::new(),
                    record: Some(record.clone()),
                    all: false,
                };
                let printed = like::bands(&copy, &copy_lists, &ask);
                let ids: Vec<&str> = repo.cases.iter().map(|other| other.id.as_str()).collect();
                assert_eq!(whole_ids(&printed, &ids), shown, "{} in {name}:\n{printed}", case.id);
                let _ = fs::remove_dir_all(&root);
                checked += 1;
            }
        }
        assert_eq!(checked, 12);
    }
}
