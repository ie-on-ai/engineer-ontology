//! The cross-checks: where the books do not agree with each other. A file that did not read is
//! not in the Repo, so it gets no cross-check and one mistake gives one line.
//!
//! Whether a done case's tags are filled is judged here too, and not where the file is read:
//! a done case with empty tags is a case without tags, and the books can still be counted.

use std::collections::BTreeSet;
use std::path::Path;

use crate::blocks;
use crate::counts::Counts;
use crate::desk;
use crate::handoff;
use crate::model::{Case, Lists, Record, Repo, Rule, VerdictEntry};
use crate::problem::Problem;

pub fn check(repo: &Repo) -> Vec<Problem> {
    let mut problems = Vec::new();
    let lists = repo.lists.as_ref();
    let desk_from = crate::eajson::read(&repo.root, &mut problems).desk_from;
    for case in &repo.cases {
        check_case(case, &mut problems);
        check_records_of(case, &repo.record_files, &mut problems);
        check_tags(case, repo, &mut problems);
        check_card(case, &repo.records, &mut problems);
        problems.extend(desk::problems(&repo.root, case));
        problems.extend(handoff::of_done(&repo.root, case).problems);
        problems.extend(desk_from.as_deref().and_then(|day| desk::missing(&repo.root, case, day)));
    }
    for record in &repo.records {
        check_record(record, lists, &mut problems);
    }
    for rule in &repo.rules {
        check_rule(rule, &repo.case_folders, &mut problems);
    }
    if let Some(lists) = lists {
        check_lists(lists, &mut problems);
    }
    problems
}

/// The list checks left to the declaration, and its notes. `skip` is every file a load problem
/// names, plus the folder `lists` when the repository has no lists/. Without ontology.json: one
/// problem when lists/ exists, else none.
pub fn declared(root: &Path, repo: &Repo, load_problems: &[Problem]) -> (Vec<Problem>, Vec<frame::problem::Note>) {
    let mut skip: BTreeSet<String> = load_problems.iter().map(|p| p.file.clone()).collect();
    if repo.lists.is_none() {
        skip.insert("lists".to_string());
    }
    for folder in &repo.case_folders {
        if !repo.cases.iter().any(|case| case.id == *folder) {
            skip.insert(format!("cases/{folder}/card.json"));
        }
    }
    match books::tools::check(root, &skip) {
        Some(report) => {
            let mut problems = report.problems;
            problems.extend(signal_kinds_unchecked(root, repo));
            problems.extend(card_domains_unchecked(root, repo));
            (problems, report.notes)
        }
        None if repo.lists.is_some() => {
            (vec![Problem::new("ontology.json", "file", "missing, a repository with lists/ declares them")], Vec::new())
        }
        None => (Vec::new(), Vec::new()),
    }
}

/// Dictionaries whose kinds no declared use checks would pass unjudged. A declaration that does
/// not read is reported already, and gives no line here.
fn signal_kinds_unchecked(root: &Path, repo: &Repo) -> Option<Problem> {
    if repo.signal_files.is_empty() {
        return None;
    }
    let declaration = books::declaration::read(root).ok()?;
    let covered = declaration.checks("datasets/*.signals.json", "signals[].kind", "lists/signals.json");
    (!covered).then(|| Problem::new("ontology.json", "uses", "none checks the kinds of datasets/*.signals.json against lists/signals.json"))
}

/// Public cards whose domains no declared use checks would pass unjudged. Either an unconditional
/// use or the done-case condition of `cases/*/tags.json` covers them.
fn card_domains_unchecked(root: &Path, repo: &Repo) -> Option<Problem> {
    if !repo.cases.iter().any(|case| case.has_card_file) {
        return None;
    }
    let declaration = books::declaration::read(root).ok()?;
    let done_only =
        |w: &books::declaration::When| w.file.as_deref() == Some("case.json") && w.field.text() == "status" && w.equals == "done";
    let covered = declaration.uses.iter().any(|u| {
        u.when.as_ref().is_none_or(done_only)
            && u.files == "cases/*/card.json"
            && u.field.text() == "domain"
            && declaration.lists.iter().any(|l| {
                l.name == u.list && matches!(&l.source, books::declaration::ListSource::File { file, .. } if file == "lists/domains.json")
            })
    });
    (!covered).then(|| Problem::new("ontology.json", "uses", "none checks the domain of cases/*/card.json against lists/domains.json"))
}

/// The last item, generated text: markers that are broken, pinned numbers that have moved, and
/// whatever `ea write` would change. It is asked whenever the files read, also of books that
/// disagree, because `ea write` writes from the same files in the same state.
pub fn generated_text(repo: &Repo) -> Vec<Problem> {
    let plan = blocks::plan(repo, &Counts::of(repo));
    let mut problems = plan.broken;
    problems.extend(plan.expect);
    problems.extend(plan.stale);
    problems
}

/// The tags of a done case: filled, and in step with the case file and the rules. Whether their
/// values are on the lists is checked through the declaration (`books`, in `declared`).
fn check_tags(case: &Case, repo: &Repo, problems: &mut Vec<Problem>) {
    let file = format!("cases/{}/tags.json", case.id);
    let Some(tags) = &case.tags else {
        // Tags that are there and did not read have their problems said already.
        if repo.lists.is_some() && !case.has_tags_file {
            problems.push(Problem::new(file, "file", "missing, a done case needs tags once lists/ exists"));
        }
        return;
    };

    for (field, text) in [("short", &tags.short), ("data", &tags.data), ("machine", &tags.machine), ("part", &tags.part)] {
        if text.trim().is_empty() {
            problems.push(Problem::new(&file, field, "is blank"));
        }
    }
    let sizes = [
        ("questions", tags.questions.len()),
        ("goes_wrong", tags.goes_wrong.len()),
        ("faults_from", tags.faults_from.len()),
        ("hold_back", tags.hold_back.len()),
        ("methods", tags.methods.len()),
    ];
    for (field, size) in sizes {
        if size == 0 {
            problems.push(Problem::new(&file, field, "is empty"));
        }
    }

    if !tags.questions.is_empty() && !tags.questions.contains(&case.question) {
        problems.push(Problem::new(&file, "questions", format!("must include {}, the question in case.json", case.question)));
    }
    for id in first_of_each(case.hypotheses.iter().map(|h| h.id.as_str())) {
        if !tags.hypotheses.iter().any(|(hypothesis, _)| hypothesis == id) {
            problems.push(Problem::new(&file, "hypotheses", format!("{id} has no kind")));
        }
    }
    for (id, _) in &tags.hypotheses {
        if !case.hypotheses.iter().any(|h| h.id == *id) {
            problems.push(Problem::new(&file, "hypotheses", format!("{id} is not a hypothesis of this case")));
        }
    }
    for (method, _) in &tags.method_notes {
        if !tags.methods.contains(method) {
            problems.push(Problem::new(&file, "method_notes", format!("{method:?} is not among this case's methods")));
        }
    }
    for (i, rule) in tags.rules_added.iter().enumerate() {
        if !repo.rules.iter().any(|r| r.id == *rule) {
            problems.push(Problem::new(&file, format!("rules_added[{i}]"), format!("no rule {rule:?} in rules/")));
        }
    }
    // A rule is extended by the cases after the one that added it, so a case does not both add
    // and extend one: it would be counted twice as that case's lesson.
    for (i, rule) in tags.rules_extended.iter().enumerate() {
        let field = format!("rules_extended[{i}]");
        if !repo.rules.iter().any(|r| r.id == *rule) {
            problems.push(Problem::new(&file, field, format!("no rule {rule:?} in rules/")));
        } else if tags.rules_added.contains(rule) {
            problems.push(Problem::new(&file, field, format!("{rule} is a rule this case adds")));
        }
    }
    // Whether a part is on lists/parts.json is the declaration's; that it is a part of this
    // case's machine kind is checked here.
    let parts = repo.lists.as_ref().and_then(|lists| lists.parts.as_ref());
    for (i, id) in tags.parts.iter().enumerate() {
        let Some(part) = parts.into_iter().flatten().find(|part| part.id == *id) else { continue };
        if !part.machines.contains(&tags.machine) {
            let what = format!("{id} is a part of {}, not of {}", part.machines.join(", "), tags.machine);
            problems.push(Problem::new(&file, format!("parts[{i}]"), what));
        }
    }
}

/// Publish gate on a done case's public card: every dataset the case reads must have publish
/// decision `yes`. A card is written to be published, and only a `yes` clears a dataset for that.
/// A dataset that does not read has its problems said already, and gives no line here.
fn check_card(case: &Case, records: &[Record], problems: &mut Vec<Problem>) {
    if !case.has_card_file {
        return;
    }
    let file = format!("cases/{}/card.json", case.id);
    for name in case.records_read() {
        let Some(record) = records.iter().find(|r| r.name == name) else { continue };
        match record.publish.as_ref().map(|p| p.decision.as_str()) {
            Some("yes") => {}
            Some(decision) => problems.push(Problem::new(&file, "file", format!("dataset {name:?} has publish decision {decision}"))),
            None => problems.push(Problem::new(&file, "file", format!("dataset {name:?} has no publish decision"))),
        }
    }
}

/// The lists: a method's needs name ticks, and a part's machine kinds are on the equipment list.
/// Ids and tags on lists are the declaration's.
fn check_lists(lists: &Lists, problems: &mut Vec<Problem>) {
    if let (Some(parts), Some(groups)) = (&lists.parts, &lists.equipment) {
        let kinds: Vec<&str> = groups.iter().flat_map(|group| group.machines.iter()).map(|(id, _)| id.as_str()).collect();
        for (i, part) in parts.iter().enumerate() {
            for (j, kind) in part.machines.iter().enumerate().filter(|(_, kind)| !kinds.contains(&kind.as_str())) {
                let what = format!("no machine kind {kind:?} on lists/equipment.json");
                problems.push(Problem::new("lists/parts.json", format!("[{i}].machines[{j}]"), what));
            }
        }
    }
    if let Some(methods) = &lists.methods {
        let file = "lists/methods.json";
        let Some(ticks) = lists.ticks() else { return };
        for (i, method) in methods.iter().enumerate() {
            for (j, any_of) in method.needs.iter().enumerate() {
                for tick in any_of.iter().filter(|tick| !ticks.contains(&tick.as_str())) {
                    let what = format!("{tick:?} is not a tick on lists/data-shape.json");
                    problems.push(Problem::new(file, format!("[{i}].needs[{j}]"), what));
                }
            }
        }
    }
}

/// Every record a done case reads has a record file, and its `reads.json` includes its `dataset`.
fn check_records_of(case: &Case, record_files: &[String], problems: &mut Vec<Problem>) {
    if !record_files.contains(&case.dataset) {
        let file = format!("cases/{}/case.json", case.id);
        problems.push(Problem::new(file, "dataset", format!("no record file datasets/{}.json", case.dataset)));
    }
    let Some(reads) = &case.reads else { return };
    let file = format!("cases/{}/reads.json", case.id);
    for (i, name) in reads.iter().enumerate() {
        if !record_files.contains(name) {
            problems.push(Problem::new(&file, format!("datasets[{i}]"), format!("no record file datasets/{name}.json")));
        }
    }
    if !reads.contains(&case.dataset) {
        problems.push(Problem::new(&file, "datasets", format!("must include {:?}, the dataset in case.json", case.dataset)));
    }
}

/// A record that a done case reads: its name against its file, the fields that need another,
/// and its shape ticks against the list.
fn check_record(record: &Record, lists: Option<&Lists>, problems: &mut Vec<Problem>) {
    let file = format!("datasets/{}.json", record.name);
    if record.declared_name != record.name {
        problems.push(Problem::new(&file, "name", format!("is {:?}, the file is {:?}", record.declared_name, record.name)));
    }
    if let Some(access) = record.access.as_deref().filter(|access| *access != "open")
        && record.fetch_note.is_none()
    {
        problems.push(Problem::new(&file, "fetch_note", format!("missing, needed when access is {access}")));
    }
    if let Some(publish) = record.publish.as_ref().filter(|publish| publish.decision != "undecided")
        && publish.date.is_none()
    {
        problems.push(Problem::new(&file, "publish.date", format!("missing, needed when the decision is {}", publish.decision)));
    }
    if let Some(lists) = lists {
        problems.extend(ticks_of(record, lists));
    }
}

/// The ticks of a record's shape that are on no list.
pub fn ticks_of(record: &Record, lists: &Lists) -> Vec<Problem> {
    let (Some(shape), Some(ticks)) = (&record.shape, lists.ticks()) else {
        return Vec::new();
    };
    let file = format!("datasets/{}.json", record.name);
    shape
        .iter()
        .enumerate()
        .filter(|(_, tick)| !ticks.contains(&tick.as_str()))
        .map(|(i, tick)| Problem::new(&file, format!("shape[{i}]"), format!("{tick:?} is not a tick on lists/data-shape.json")))
        .collect()
}

/// A rule has a "Last used" line, which begins with a case folder's name or says not yet used.
fn check_rule(rule: &Rule, case_folders: &[String], problems: &mut Vec<Problem>) {
    let file = format!("rules/{}.md", rule.file);
    let Some(last_used) = &rule.last_used else {
        problems.push(Problem::new(file, &rule.id, "no \"Last used\" line"));
        return;
    };
    if last_used.starts_with("not yet used") {
        return;
    }
    let first = last_used.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).next().unwrap_or("");
    if !case_folders.iter().any(|folder| folder == first) {
        let what = format!("\"Last used\" begins with {first:?}, which is neither a case nor \"not yet used\"");
        problems.push(Problem::new(file, &rule.id, what));
    }
}

/// A done case: its id against its folder, its ids against each other, its verdicts against
/// its hypotheses, and its verdict files against its verdicts.
fn check_case(case: &Case, problems: &mut Vec<Problem>) {
    let file = format!("cases/{}/case.json", case.id);
    if case.declared_id != case.id {
        problems.push(Problem::new(&file, "id", format!("is {:?}, the folder is {:?}", case.declared_id, case.id)));
    }
    unique(&file, "hypotheses", case.hypotheses.iter().map(|h| h.id.as_str()), problems);
    unique(&file, "tests", case.test_ids.iter().map(String::as_str), problems);
    unique(&file, "findings", case.findings.iter().map(|f| f.id.as_str()), problems);

    for id in first_of_each(case.hypotheses.iter().map(|h| h.id.as_str())) {
        let n = case.verdicts.iter().filter(|v| v.hypothesis == id).count();
        if n != 1 {
            problems.push(Problem::new(&file, "verdicts", format!("hypothesis {id} has {n} verdicts, a done case needs exactly one")));
        }
    }

    for id in first_of_each(case.verdicts.iter().map(|v| v.hypothesis.as_str())) {
        let has_a_file = case.verdict_files.iter().any(|f| f.named_for == id) || case.verdict_files_unread.iter().any(|n| n == id);
        if !has_a_file {
            let missing = format!("cases/{}/out/verdict-{id}.csv", case.id);
            problems.push(Problem::new(missing, "file", format!("missing, case.json has a verdict for {id}")));
        }
    }

    for f in &case.verdict_files {
        let file = format!("cases/{}/out/verdict-{}.csv", case.id, f.named_for);
        if !case.hypotheses.iter().any(|h| h.id == f.named_for) {
            problems.push(Problem::new(file, "hypothesis", format!("the case has no hypothesis {}", f.named_for)));
            continue;
        }
        if f.hypothesis != f.named_for {
            problems.push(Problem::new(file, "hypothesis", format!("is {}, the file is named for {}", f.hypothesis, f.named_for)));
            continue;
        }
        let entries: Vec<&VerdictEntry> = case.verdicts.iter().filter(|v| v.hypothesis == f.named_for).collect();
        match entries.as_slice() {
            [] => problems.push(Problem::new(file, "verdict", format!("case.json has no verdict for {}", f.named_for))),
            [entry] => {
                if f.verdict != entry.verdict.word() {
                    let what = format!("is {}, case.json says {}", f.verdict, entry.verdict.word());
                    problems.push(Problem::new(&file, "verdict", what));
                }
                // Numbers agree by value: 12 and 12.0 are the same, and an empty cell is null.
                if f.deciding_number != entry.deciding_number {
                    let written = if f.number_as_written.is_empty() { "empty" } else { f.number_as_written.as_str() };
                    let said = entry.deciding_number.map_or("null".to_string(), |n| n.to_string());
                    problems.push(Problem::new(&file, "deciding_number", format!("is {written}, case.json says {said}")));
                }
            }
            // More than one verdict for the hypothesis: said above, at `verdicts`.
            _ => {}
        }
    }
}

/// One problem for each id that an earlier entry of the list already has.
fn unique<'a>(file: &str, list: &str, ids: impl Iterator<Item = &'a str>, problems: &mut Vec<Problem>) {
    unique_at(file, ids.enumerate().map(|(i, id)| (format!("{list}[{i}].id"), id)), problems);
}

/// One problem for each id that an earlier one already has. Each id comes with its path.
fn unique_at<'a>(file: &str, ids: impl Iterator<Item = (String, &'a str)>, problems: &mut Vec<Problem>) {
    let mut seen: Vec<&str> = Vec::new();
    for (path, id) in ids {
        if seen.contains(&id) {
            problems.push(Problem::new(file, path, format!("{id:?} is already used")));
        } else {
            seen.push(id);
        }
    }
}

/// Each id once, in the order of its first appearance.
fn first_of_each<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen: Vec<&str> = Vec::new();
    for id in ids {
        if !seen.contains(&id) {
            seen.push(id);
        }
    }
    seen
}
