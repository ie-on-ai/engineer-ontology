//! What a command line names: the lists, a record, a case, an id on a list. Each function
//! answers with the thing named, or with the exit code once it has said why there is none.

use crate::model::{Case, Lists, Record, Repo, Status};
use crate::problem::Problem;
use crate::voice::Voice;
use crate::{check, load, text};
use std::process::ExitCode;

/// The name lists, which every look-up sorts by.
pub fn lists<'a>(repo: &'a Repo, voice: &mut Voice) -> Result<&'a Lists, ExitCode> {
    repo.lists.as_ref().ok_or_else(|| {
        voice.warn("this repository has no lists/, so there is nothing to sort by");
        ExitCode::from(1)
    })
}

/// An id given to an option must be on its list. A title typed in its place is taken as the id
/// it belongs to, when it is the title of one item alone, with a line to say so; so is an id
/// typed in other capitals or with stray spaces. Words that squeeze to nothing are no title. Anything else
/// is a wrong command line: an empty answer would read as "no such cases". The refusal names
/// the items whose id and title hold the typed words. `items` are `(id, title)`; the result is
/// the id taken.
pub fn on_the_list(option: &str, value: &str, items: &[(&str, &str)], list: &str, voice: &mut Voice) -> Result<String, ExitCode> {
    if items.iter().any(|(id, _)| *id == value) {
        return Ok(value.to_string());
    }
    let squeezed = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let typed = squeezed(value);
    let same: Vec<&str> = if typed.is_empty() {
        Vec::new()
    } else {
        items.iter().filter(|(id, title)| squeezed(title) == typed || squeezed(id) == typed).map(|(id, _)| *id).collect()
    };
    if let [id] = same.as_slice() {
        voice.warn(&format!("{option}: {value:?} taken as {id}"));
        return Ok(id.to_string());
    }
    let words = value.chars().any(char::is_alphanumeric);
    let may: Vec<String> = items
        .iter()
        .filter(|(id, title)| words && text::has_words(&format!("{id} {title}"), value))
        .take(5)
        .map(|(id, title)| format!("{id} ({title})"))
        .collect();
    if may.is_empty() {
        voice.warn(&format!("{option}: {value:?} is not on lists/{list}.json, and no id or title there has these words"));
    } else {
        voice.warn(&format!("{option}: {value:?} is not on lists/{list}.json; it may be one of: {}", may.join(", ")));
    }
    Err(ExitCode::from(2))
}

/// A record named on the command line, with its ticks. It is opened on request, also when no
/// done case reads it: a look-up is run at the start of a case, when its record is new. A name
/// is the name of a file in `datasets/`, typed as `NAME`, `NAME.json` or `datasets/NAME.json`,
/// and never another path.
pub fn record(repo: &Repo, lists: &Lists, option: &str, typed: &str, voice: &mut Voice) -> Result<Record, ExitCode> {
    let name = typed.strip_prefix("datasets/").unwrap_or(typed);
    let name = name.strip_suffix(".json").unwrap_or(name);
    if !repo.record_files.iter().any(|file| file == name) {
        voice.warn(&format!("{option}: no record named {typed:?} in datasets/"));
        return Err(ExitCode::from(2));
    }
    let mut problems = Vec::new();
    let Some(record) = load::records::named(&repo.root, name, &mut problems) else {
        return Err(crate::report_in(voice, problems));
    };
    if record.shape.as_ref().is_none_or(Vec::is_empty) {
        problems.push(Problem::new(format!("datasets/{name}.json"), "shape", "not ticked yet, tick it from lists/data-shape.json"));
    }
    problems.extend(check::ticks_of(&record, lists));
    if problems.is_empty() { Ok(record) } else { Err(crate::report_in(voice, problems)) }
}

/// A case named on the command line: a done case, or an unfinished one by its folder and status.
pub enum Found<'a> {
    Done(&'a Case),
    Unfinished(&'a str, Status),
}

impl<'a> Found<'a> {
    /// The name of the case's folder.
    pub fn folder(&self) -> &'a str {
        match self {
            Found::Done(case) => &case.id,
            Found::Unfinished(folder, _) => folder,
        }
    }
}

/// The case whose folder has this name, else the one case whose folder's name holds it. The
/// repository's other tools take `cases/<id>`, so a path is taken by its last part. No case, or
/// more than one, is a wrong command line.
pub fn case<'a>(repo: &'a Repo, asked: &str, voice: &mut Voice) -> Result<Found<'a>, ExitCode> {
    let name = asked.trim().trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let mut all: Vec<(&str, Found)> = repo.cases.iter().map(|case| (case.id.as_str(), Found::Done(case))).collect();
    all.extend(repo.in_progress.iter().map(|(folder, status)| (folder.as_str(), Found::Unfinished(folder, *status))));
    all.sort_by_key(|(folder, _)| *folder);
    let whole = all.iter().filter(|(folder, _)| *folder == name).count();
    all.retain(|(folder, _)| if whole > 0 { *folder == name } else { !name.is_empty() && folder.contains(name) });
    if all.len() > 1 {
        let folders: Vec<&str> = all.iter().map(|(folder, _)| *folder).collect();
        voice.warn(&format!("{asked:?} matches {} cases: {}", folders.len(), folders.join(", ")));
        return Err(ExitCode::from(2));
    }
    all.pop().map(|(_, found)| found).ok_or_else(|| {
        voice.warn(&format!("no case matches {asked:?}"));
        ExitCode::from(2)
    })
}

/// The line that names the done cases without tags, which a look-up leaves out. None when
/// every done case has its tags.
pub fn untagged_line(repo: &Repo) -> Option<String> {
    untagged_said(repo, true)
}

/// The same for a listing, which shows such a case with what it has.
pub fn untagged_listed(repo: &Repo) -> Option<String> {
    untagged_said(repo, false)
}

fn untagged_said(repo: &Repo, left_out: bool) -> Option<String> {
    let ids: Vec<&str> = repo.cases.iter().filter(|case| case.tags.is_none()).map(|case| case.id.as_str()).collect();
    let (have, are) = if ids.len() == 1 { ("has", "is") } else { ("have", "are") };
    let cases = text::counted(ids.len(), "closed case", "closed cases");
    let left = if left_out { format!(" and {are} left out") } else { String::new() };
    (!ids.is_empty()).then(|| format!("{cases} {have} no tags{left}: {}", ids.join(", ")))
}

/// The same line as the last of a look-up's output, after a blank line. Empty when there is
/// nothing to say.
pub fn untagged(repo: &Repo) -> String {
    untagged_line(repo).map(|line| format!("\n{}", text::wrap(&line, "", "    "))).unwrap_or_default()
}
