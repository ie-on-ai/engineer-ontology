//! The look-up at the start of a case: the closed cases that are like the new one, in bands,
//! the nearest first. Same machine kind; same group of machine kinds; same failure; like data.
//!
//! Only done cases with tags are shown. A case is listed once among the first three: in full in
//! the first band that was asked for and fits it, else by one line in the folded band of its
//! group. The band of like data is a view of its own, a line a case with the ticks it shares.
//!
//! A new dataset speaks in its own words. `found` looks for them in the lists and in the cases
//! already tagged, and answers with the machine kinds, groups and failures they lead to.

use crate::model::{Case, Item, Lists, Record, Repo, Tags, title_of};
use crate::show::{self, labelled};
use crate::text;

/// What `ea like` is asked for. The ids are on their lists: the command line was checked.
pub struct Ask {
    /// Machine kinds. Each gives a band, and the band of its group, folded.
    pub machines: Vec<String>,
    /// Groups of machine kinds.
    pub groups: Vec<String>,
    /// What goes wrong.
    pub fails: Vec<String>,
    /// A record with its ticks: the cases whose data shares the most ticks with it.
    pub record: Option<Record>,
    /// Show every case: no band is folded, and like data lists every case that shares a tick.
    pub all: bool,
}

/// The most cases that like data lists, but for those that share as many ticks as the last.
const NEAREST: usize = 5;

/// One band: its head without the count, whether its cases are folded to a line each, and the
/// done cases that fit it, in id order.
struct Band<'a> {
    head: String,
    folded: bool,
    fits: Vec<&'a Case>,
}

/// One band by name, as `named` settles it: how many cases fit it and which of them it lists.
pub struct NamedBand<'a> {
    /// The head without the count.
    pub head: String,
    /// Whether its cases are folded to a line each.
    pub folded: bool,
    /// How many done cases fit the band.
    pub fit: usize,
    /// The cases the band lists, in id order: the fitting cases that no band before it took.
    pub listed: Vec<&'a Case>,
}

/// The band of like data, as `named` settles it.
pub struct NamedLikeData<'a> {
    /// The cases listed, each with the ticks it shares with the record, the most ticks first.
    pub rows: Vec<(&'a Case, Vec<String>)>,
    /// How many more cases share fewer ticks and are not listed.
    pub fewer: usize,
    /// The record's ticks, in its order, each once, that no visible case with tags has.
    pub uncovered: Vec<String>,
}

/// The cases a look-up names, apart from how they are printed.
pub struct Named<'a> {
    /// The bands that go by a name, in order.
    pub bands: Vec<NamedBand<'a>>,
    /// The band of like data, when a record was asked.
    pub like_data: Option<NamedLikeData<'a>>,
}

impl<'a> Named<'a> {
    /// The id of every case that any band or the like-data band lists, each once, sorted.
    pub fn ids(&self) -> Vec<&'a str> {
        let by_name = self.bands.iter().flat_map(|band| band.listed.iter());
        let by_data = self.like_data.iter().flat_map(|data| data.rows.iter().map(|(case, _)| case));
        let mut ids: Vec<&str> = by_name.chain(by_data).map(|case| case.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }
}

/// The cases the bands asked for name, among the `visible` ones: only a case in `visible` (done,
/// with tags) may fit a band or share a tick.
pub fn named<'a>(repo: &'a Repo, visible: &[&'a Case], lists: &Lists, ask: &Ask) -> Named<'a> {
    let bands = listed_by_name(visible, lists, ask);
    let like_data = ask.record.as_ref().map(|record| like_data_named(repo, visible, record, ask.all));
    Named { bands, like_data }
}

/// The bands asked for, in order: each machine kind, the group of each kind, each group, each
/// failure, and like data. A blank line stands between them.
pub fn bands(repo: &Repo, lists: &Lists, ask: &Ask) -> String {
    let all: Vec<&Case> = repo.cases.iter().collect();
    let settled = named(repo, &all, lists, ask);
    let mut parts = Vec::new();
    let by_name = by_name(&settled.bands, lists);
    if !by_name.is_empty() {
        parts.push(by_name);
    }
    if let (Some(record), Some(data)) = (&ask.record, &settled.like_data) {
        parts.push(like_data(record, data));
        parts.extend(signals(repo, lists, record, ask.all));
    }
    parts.join("\n")
}

/// The bands that go by a name on a list: machine kinds, their groups, groups, failures.
fn listed_by_name<'a>(visible: &[&'a Case], lists: &Lists, ask: &Ask) -> Vec<NamedBand<'a>> {
    let fitting = |fits: &dyn Fn(&Tags) -> bool| -> Vec<&'a Case> {
        visible.iter().copied().filter(|case| case.tags.as_ref().is_some_and(fits)).collect()
    };
    let group_band = |group: &str, folded: bool| {
        let title = lists.equipment.iter().flatten().find(|found| found.id == group).map_or(group, |found| found.title.as_str());
        let fits = fitting(&|tags| lists.group_of(&tags.machine).is_some_and(|found| found.id == group));
        Band { head: format!("Same group: {title}"), folded, fits }
    };

    let mut bands: Vec<Band<'a>> = Vec::new();
    let kinds = each_once(ask.machines.iter().map(String::as_str));
    let groups = each_once(ask.groups.iter().map(String::as_str));
    for kind in &kinds {
        bands.push(Band {
            head: format!("Same machine kind: {}", lists.kind_title(kind)),
            folded: false,
            fits: fitting(&|tags| tags.machine == *kind),
        });
    }
    // The group of a kind asked for is a band of its own, folded, unless the group is asked for.
    let of_kinds = each_once(kinds.iter().filter_map(|kind| lists.group_of(kind)).map(|group| group.id.as_str()));
    for group in of_kinds.iter().filter(|group| !groups.contains(group)) {
        bands.push(group_band(group, !ask.all));
    }
    for group in &groups {
        bands.push(group_band(group, false));
    }
    for failure in each_once(ask.fails.iter().map(String::as_str)) {
        let fits = fitting(&|tags| tags.goes_wrong.iter().any(|id| id == failure));
        bands.push(Band { head: format!("Same failure: {}", title_of(&lists.goes_wrong, failure)), folded: false, fits });
    }
    taken_by(bands)
}

/// The values in the order given, each once.
pub fn each_once<'a>(values: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut once: Vec<&str> = Vec::new();
    for value in values {
        if !once.contains(&value) {
            once.push(value);
        }
    }
    once
}

/// What each band lists. The bands that show their cases in full take their cases first, in
/// order; a folded band lists what none of them shows.
fn taken_by(bands: Vec<Band<'_>>) -> Vec<NamedBand<'_>> {
    let mut listed: Vec<Vec<&Case>> = vec![Vec::new(); bands.len()];
    let mut taken: Vec<&str> = Vec::new();
    for folded in [false, true] {
        for (band, listed) in bands.iter().zip(listed.iter_mut()).filter(|(band, _)| band.folded == folded) {
            for case in band.fits.iter().copied().filter(|case| !taken.contains(&case.id.as_str())) {
                listed.push(case);
            }
            taken.extend(listed.iter().map(|case| case.id.as_str()));
        }
    }
    bands
        .into_iter()
        .zip(listed)
        .map(|(band, listed)| NamedBand { head: band.head, folded: band.folded, fit: band.fits.len(), listed })
        .collect()
}

/// The bands as text, a blank line between them. A band whose cases are partly shown under
/// another head counts the rest as `other`.
fn by_name(bands: &[NamedBand], lists: &Lists) -> String {
    let parts: Vec<String> = bands
        .iter()
        .map(|band| {
            let listed = &band.listed;
            let count = if listed.len() == band.fit {
                text::counted(listed.len(), "closed case", "closed cases")
            } else {
                text::counted(listed.len(), "other closed case", "other closed cases")
            };
            let head = format!("{} ({count})\n", band.head);
            if listed.is_empty() {
                head
            } else if band.folded {
                let rows: Vec<Vec<String>> = listed.iter().map(|case| folded(case, lists)).collect();
                format!("{head}{}  (--all opens them)\n", text::columns(&rows, "  "))
            } else {
                let entries: Vec<String> = listed.iter().map(|case| entry(case, lists)).collect();
                format!("{head}\n{}", entries.join("\n"))
            }
        })
        .collect();
    parts.join("\n")
}

/// Each visible done case with tags whose records share a tick with this one, with the ticks
/// shared, in the record's order: the most first, then in id order. A case has the ticks of all
/// the records it reads.
pub fn shared<'a, 'r>(repo: &Repo, visible: &[&'a Case], record: &'r Record) -> Vec<(&'a Case, Vec<&'r str>)> {
    let ticks = each_once(record.shape.iter().flatten().map(String::as_str));
    let mut shared: Vec<(&Case, Vec<&str>)> = visible
        .iter()
        .copied()
        .filter(|case| case.tags.is_some())
        .filter_map(|case| {
            let of_case = repo.ticks_of(case);
            let both: Vec<&str> = ticks.iter().copied().filter(|tick| of_case.contains(tick)).collect();
            (!both.is_empty()).then_some((case, both))
        })
        .collect();
    // The sort is stable, so cases that share as many stay in id order.
    shared.sort_by_key(|(_, both)| std::cmp::Reverse(both.len()));
    shared
}

/// The last line of the band of like data. The band gives a case a row and no more, where the
/// bands of like machines give its verdicts, what review caught and the rules it added.
const IN_FULL: &str = "  (ea show CASE gives a case's verdicts, what review caught and the rules it added)\n";

/// The rows of the band of like data: the nearest cases with the ticks each shares. Past the
/// fifth, only the cases that share as many as the fifth.
fn like_data_named<'a>(repo: &Repo, visible: &[&'a Case], record: &Record, all: bool) -> NamedLikeData<'a> {
    let shared = shared(repo, visible, record);
    let had: Vec<&str> = visible.iter().filter(|case| case.tags.is_some()).flat_map(|case| repo.ticks_of(case)).collect();
    let uncovered = each_once(record.shape.iter().flatten().map(String::as_str))
        .into_iter()
        .filter(|tick| !had.contains(tick))
        .map(str::to_string)
        .collect();
    let listed = match shared.get(NEAREST - 1) {
        Some((_, last)) if !all => shared.iter().take_while(|(_, both)| both.len() >= last.len()).count(),
        _ => shared.len(),
    };
    let fewer = shared.len() - listed;
    let rows = shared.into_iter().take(listed).map(|(case, both)| (case, both.into_iter().map(str::to_string).collect())).collect();
    NamedLikeData { rows, fewer, uncovered }
}

/// The band of like data as text: the record's ticks, then a row for each case listed with the
/// ticks it shares under it. Its last line says where a case is shown in full.
fn like_data(record: &Record, data: &NamedLikeData) -> String {
    let ticks = each_once(record.shape.iter().flatten().map(String::as_str));
    let head = text::wrap(&ticks.join(", "), &format!("Like data: {} has ", record.name), "    ");
    if data.rows.is_empty() {
        return format!("{head}\n  no closed case shares a tick\n");
    }
    let rows: Vec<(Vec<String>, String)> = data
        .rows
        .iter()
        .map(|(case, both)| {
            let short = case.tags.as_ref().map_or("", |tags| tags.short.trim());
            (vec![format!("{} shared", both.len()), case.id.clone(), short.to_string()], both.join(", "))
        })
        .collect();
    let fewer = match data.fewer {
        0 => String::new(),
        1 => "  (1 more shares fewer ticks; --all lists it)\n".to_string(),
        more => format!("  ({more} more share fewer ticks; --all lists them)\n"),
    };
    let uncovered = match data.uncovered.is_empty() {
        true => String::new(),
        false => text::wrap(&data.uncovered.join(", "), "  no closed case has: ", "    "),
    };
    format!("{head}{uncovered}\n{}{fewer}{IN_FULL}", text::rows(&rows, "  "))
}

/// The kinds of signal the dictionaries of these records carry, in the order the dictionaries
/// give them, each once.
fn kinds_of<'a>(repo: &'a Repo, records: &[&str]) -> Vec<&'a str> {
    let carried = repo
        .dictionaries
        .iter()
        .filter(|dictionary| records.contains(&dictionary.record.as_str()))
        .flat_map(|dictionary| dictionary.signals.iter().map(|signal| signal.kind.as_str()));
    each_once(carried)
}

/// The band of like signals: the kinds of signal the record carries, then a row for each case
/// whose records carry some of them, with the kinds shared. None when the repository has no
/// dictionary at all. The nearest five, and their ties, unless `all`.
fn signals(repo: &Repo, lists: &Lists, record: &Record, all: bool) -> Option<String> {
    if repo.dictionaries.is_empty() {
        return None;
    }
    let Some(own) = repo.dictionaries.iter().find(|dictionary| dictionary.record == record.name) else {
        return Some(format!("Like signals: no datasets/{}.signals.json yet\n", record.name));
    };
    let kinds = kinds_of(repo, &[record.name.as_str()]);
    let titles = |ids: &[&str]| ids.iter().map(|id| title_of(&lists.signals, id)).collect::<Vec<&str>>().join(", ");
    let head = text::wrap(&titles(&kinds), &format!("Like signals: {} carries ", record.name), "    ");
    let tagged: Vec<&Case> = repo.cases.iter().filter(|case| case.tags.is_some()).collect();
    if !tagged.iter().any(|case| case.records_read().iter().any(|name| repo.dictionaries.iter().any(|d| d.record == *name))) {
        return Some(format!("{head}\n  no closed case's record has a signal dictionary yet\n"));
    }
    let mut shared: Vec<(&Case, Vec<&str>)> = tagged
        .iter()
        .copied()
        .filter_map(|case| {
            let carried = kinds_of(repo, &case.records_read());
            let both: Vec<&str> = kinds.iter().copied().filter(|kind| carried.contains(kind)).collect();
            (!both.is_empty()).then_some((case, both))
        })
        .collect();
    if shared.is_empty() {
        return Some(format!("{head}\n  no closed case shares a kind of signal\n"));
    }
    shared.sort_by_key(|(_, both)| std::cmp::Reverse(both.len()));
    let listed = match shared.get(NEAREST - 1) {
        Some((_, last)) if !all => shared.iter().take_while(|(_, both)| both.len() >= last.len()).count(),
        _ => shared.len(),
    };
    let fewer = match shared.len() - listed {
        0 => String::new(),
        1 => "  (1 more shares fewer kinds; --all lists it)\n".to_string(),
        more => format!("  ({more} more share fewer kinds; --all lists them)\n"),
    };
    let rows: Vec<(Vec<String>, String)> = shared[..listed]
        .iter()
        .map(|(case, both)| {
            let tags = case.tags.as_ref();
            let short = tags.map_or("", |tags| tags.short.trim());
            let methods = tags.map(show::methods_of).filter(|methods| !methods.is_empty());
            let under = match methods {
                Some(methods) => format!("{}; methods: {methods}", titles(both)),
                None => titles(both),
            };
            (vec![format!("{} shared", both.len()), case.id.clone(), short.to_string()], under)
        })
        .collect();
    // The dictionaries read here: the record's own and those of the records the listed cases read.
    let mut read: Vec<&str> = vec![own.record.as_str()];
    for (case, _) in &shared[..listed] {
        for name in case.records_read() {
            if repo.dictionaries.iter().any(|d| d.record == name) && !read.contains(&name) {
                read.push(name);
            }
        }
    }
    let drafts = read.iter().filter(|name| repo.dictionaries.iter().any(|d| d.record == **name && d.draft)).count();
    let note = match (drafts, read.len()) {
        (0, _) => String::new(),
        (_, 1) => "  (the dictionary read here is a draft)\n".to_string(),
        (k, n) => format!("  ({k} of the {n} dictionaries read here are drafts)\n"),
    };
    Some(format!("{head}\n{}{fewer}{note}", text::rows(&rows, "  ")))
}

/// What a dataset's own words lead to: the machine kinds, groups and failures to ask for, and
/// the lines that say how each was found. The words are looked for in the titles of the machine
/// kinds; in each group's title and what its machines do; in each failure's title and meaning (and
/// the ids of all three);
/// and in each tagged case's title, equipment text and part, which lead to its machine kind.
pub fn found(repo: &Repo, lists: &Lists, words: &str) -> (Ask, String) {
    let quoted = format!("{:?}", words.trim());
    let mut ask = Ask { machines: Vec::new(), groups: Vec::new(), fails: Vec::new(), record: None, all: false };
    let mut lines: Vec<String> = Vec::new();

    for (kind, title) in lists.equipment.iter().flatten().flat_map(|group| group.machines.iter()) {
        if text::has_words(&format!("{kind} {title}"), words) {
            ask.machines.push(kind.clone());
            lines.push(format!("{quoted} names the machine kind {}", lists.kind_title(kind)));
        }
    }

    // The kinds that the words reach through a case, with the cases, the most cases first.
    let mut through: Vec<(&str, Vec<&str>)> = Vec::new();
    for case in &repo.cases {
        let Some(tags) = case.tags.as_ref() else { continue };
        if !text::has_words(&format!("{} {} {}", case.title, case.equipment(), tags.part), words) {
            continue;
        }
        let short = if tags.short.trim().is_empty() { case.id.as_str() } else { tags.short.trim() };
        match through.iter_mut().find(|(kind, _)| *kind == tags.machine) {
            Some((_, cases)) => cases.push(short),
            None => through.push((tags.machine.as_str(), vec![short])),
        }
    }
    through.sort_by_key(|(_, cases)| std::cmp::Reverse(cases.len()));
    for (kind, cases) in through {
        if ask.machines.iter().any(|named| named == kind) {
            continue;
        }
        ask.machines.push(kind.to_string());
        let count = text::counted(cases.len(), "closed case", "closed cases");
        lines.push(format!("{quoted} is in {count} of the machine kind {}: {}", lists.kind_title(kind), cases.join(", ")));
    }

    for group in lists.equipment.iter().flatten() {
        if text::has_words(&format!("{} {} {}", group.id, group.title, group.does), words) {
            ask.groups.push(group.id.clone());
            lines.push(format!("{quoted} names the group {}", group.title));
        }
    }
    for item in lists.goes_wrong.iter().flatten() {
        if text::has_words(&format!("{} {} {}", item.id, item.title, item.means), words) {
            ask.fails.push(item.id.clone());
            lines.push(format!("{quoted} names what goes wrong: {}", title_of(&lists.goes_wrong, &item.id)));
        }
    }

    if lines.is_empty() {
        lines.push(format!("nothing found for {quoted}"));
    }
    (ask, lines.iter().map(|line| text::wrap(line, "", "    ")).collect())
}

/// A case folded to one line: its id, its machine kind and its short name.
fn folded(case: &Case, lists: &Lists) -> Vec<String> {
    let (kind, short) = case.tags.as_ref().map_or(("", ""), |tags| (lists.kind_title(&tags.machine), tags.short.trim()));
    vec![case.id.clone(), kind.to_string(), short.to_string()]
}

/// One case as the look-up shows it: what it was about, how it was judged, and what it left
/// behind. A part that is empty is left out.
pub fn entry(case: &Case, lists: &Lists) -> String {
    let Some(tags) = case.tags.as_ref() else {
        return format!("{}\n", case.id);
    };
    let mut lines = vec![text::wrap(&tags.short, &format!("{}    ", case.id), "    ")];
    lines.extend(labelled("data", &tags.data));
    let kind = lists.kind_title(&tags.machine);
    lines.extend(labelled("machine", &if tags.part.trim().is_empty() { kind.to_string() } else { format!("{kind}: {}", tags.part) }));
    lines.extend(labelled("goes wrong", &titles(&lists.goes_wrong, &tags.goes_wrong)));

    let questions: Vec<String> = case.questions().iter().map(u8::to_string).collect();
    let label = format!("{} {}", if questions.len() == 1 { "question" } else { "questions" }, questions.join(", "));
    let mut parts = Vec::new();
    if !tags.faults_from.is_empty() {
        parts.push(format!("faults {}", titles(&lists.faults_from, &tags.faults_from)));
    }
    if !tags.hold_back.is_empty() {
        parts.push(format!("held back {}", titles(&lists.hold_back, &tags.hold_back)));
    }
    lines.push(text::labelled_parts(&label, &parts));

    lines.extend(labelled("methods", &show::methods_of(tags)));
    lines.extend(show::hypotheses(case, false));

    // Each review line has its own dash and goes on under its own text; the label stands once.
    for (i, line) in tags.review.iter().enumerate() {
        let label = if i == 0 { "review" } else { "" };
        lines.push(text::wrap(line, &format!("  {label:<13} - "), &" ".repeat(18)));
    }
    lines.extend(labelled("rules", &tags.rules_added.join(", ")));
    lines.concat()
}

/// The titles of ids on a plain list, in the order given. An id on no list stands as written.
fn titles(items: &Option<Vec<Item>>, ids: &[String]) -> String {
    ids.iter().map(|id| title_of(items, id)).collect::<Vec<&str>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn books() -> (Repo, Lists) {
        let (mut repo, _) = crate::load::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/books"));
        let lists = repo.lists.take().expect("the fixture has lists");
        (repo, lists)
    }

    fn ask(machine: &str, group: Option<&str>, record: &str, all: bool) -> Ask {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/books");
        let record = crate::load::records::named(&root, record, &mut Vec::new());
        Ask { machines: vec![machine.to_string()], groups: group.map(str::to_string).into_iter().collect(), fails: Vec::new(), record, all }
    }

    #[test]
    fn named_lists_what_bands_prints_each_once() {
        let (repo, lists) = books();
        let all: Vec<&Case> = repo.cases.iter().collect();
        for ask in [ask("pump", None, "pump-a", false), ask("press", Some("fluid-machines"), "oven-a", true)] {
            let printed = bands(&repo, &lists, &ask);
            let mut want: Vec<&str> = repo.cases.iter().map(|case| case.id.as_str()).filter(|id| printed.contains(id)).collect();
            want.sort_unstable();
            assert!(!want.is_empty());
            assert_eq!(named(&repo, &all, &lists, &ask).ids(), want);
        }
    }

    #[test]
    fn a_case_left_out_of_visible_is_named_nowhere() {
        let (repo, lists) = books();
        let visible: Vec<&Case> = repo.cases.iter().filter(|case| case.id != "2026-01-05-pump-seal").collect();
        let ask = ask("pump", None, "pump-a", false);
        assert!(!named(&repo, &visible, &lists, &ask).ids().contains(&"2026-01-05-pump-seal"));
        let all: Vec<&Case> = repo.cases.iter().collect();
        assert!(named(&repo, &all, &lists, &ask).ids().contains(&"2026-01-05-pump-seal"));
    }
}
