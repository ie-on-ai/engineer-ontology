//! Saving what a person decided on the desk of a closed case: the one thing `ea mcp --decide`
//! writes, and only to the case's `decisions.json`. All of one call is judged before any of it
//! is written, so either all of it is saved or none is.

use crate::blocks;
use crate::clock;
use crate::desk;
use crate::load::desk::{decisions_file, read_decisions};
use crate::model::{Case, Choice, Decision, Desk, Point, Via, What};
use std::fs::File;
use std::path::Path;

/// One decision as it is asked for. From the screen a point is named by its question and a
/// choice by its title, as the person reads them, in English or in Korean; from the conversation
/// both go by their ids.
pub struct Asked {
    pub point: String,
    pub choice: Option<String>,
    pub line: Option<f64>,
    pub withdraw: bool,
    pub words: Option<String>,
}

/// Saves what was asked, and gives the entries the file then has; or says why nothing is saved.
/// `seen` is the number of entries the caller had read: a point decided since then is refused.
pub fn save(root: &Path, case: &Case, desk: &Desk, via: Via, seen: usize, asked: &[Asked]) -> Result<Vec<Decision>, String> {
    if asked.is_empty() {
        return Err("there is nothing to save".to_string());
    }
    // Two servers may save at the same time: the second waits here, and then reads what the first
    // wrote. A file system that has no locks is gone on without one.
    let _turn = turn_file(root, &case.id).and_then(|file| file.lock().map(|()| file));
    let mut problems = Vec::new();
    // Read again now: another session may have saved since the books were read.
    let Some(mut decisions) = read_decisions(root, &case.id, &mut problems) else {
        let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
        return Err(problems.join("; "));
    };
    if seen > decisions.len() {
        return Err(format!("seen is {seen}, and decisions.json has {} entries: read the desk again", decisions.len()));
    }
    let now = clock::utc_text(clock::now());
    // A clock that was set back does not take the times back with it.
    let at = decisions.last().map(|last| last.at.clone()).filter(|last| *last > now).unwrap_or(now);

    let mut new: Vec<Decision> = Vec::new();
    for asked in asked {
        let point = the_point(desk, via, &asked.point)?;
        if new.iter().any(|decision| decision.point == point.id) {
            return Err(format!("{} is named twice", point.id));
        }
        let what = judged(point, via, asked)?;
        if let Some(newer) = decisions[seen..].iter().rev().find(|decision| decision.point == point.id) {
            return Err(match newer.what {
                What::Withdrew => format!("{} was taken back after the desk was read: read it again", point.id),
                What::Chose { .. } => format!("{} was decided after the desk was read: {}", point.id, desk::said(case, newer)),
            });
        }
        if what == What::Withdrew && desk::standing_on(&decisions, &point.id).is_none() {
            return Err(format!("{}: nothing is decided, so nothing can be taken back", point.id));
        }
        new.push(Decision { at: at.clone(), point: point.id.clone(), via, words: asked.words.clone(), what });
    }
    decisions.extend(new);
    let rel = decisions_file(&case.id);
    blocks::write(root, &rel, &desk::decisions_text(&decisions)).map_err(|e| format!("{rel}: cannot be written ({e})"))?;
    Ok(decisions)
}

/// The file whose lock is a saver's turn: the case's `desk.json`. On Windows nobody else can read
/// a locked file, and the desk is read while another saves, so there it is a file of its own in the
/// folder for temporary files.
fn turn_file(root: &Path, id: &str) -> std::io::Result<File> {
    if cfg!(windows) {
        let path = std::env::temp_dir().join(format!("ea-{id}.lock"));
        return File::options().create(true).truncate(false).write(true).open(path);
    }
    File::open(root.join(format!("cases/{id}/desk.json")))
}

fn the_point<'a>(desk: &'a Desk, via: Via, named: &str) -> Result<&'a Point, String> {
    match via {
        // The point as it reads in the language of the question, so that the answer is looked for
        // in that language too, and the words kept are those the person saw.
        Via::Screen => {
            let mut points = desk.points.iter().chain(desk.ko.iter().flat_map(|ko| &ko.points));
            points.find(|point| point.say == named).ok_or_else(|| format!("no question {named:?} on this desk: read it again"))
        }
        Via::Chat => desk.points.iter().find(|point| point.id == named).ok_or_else(|| {
            let ids: Vec<&str> = desk.points.iter().map(|point| point.id.as_str()).collect();
            format!("no point {named:?} on this desk; it has {}", ids.join(", "))
        }),
    }
}

/// What is asked of a point, once it fits the point.
fn judged(point: &Point, via: Via, asked: &Asked) -> Result<What, String> {
    let id = &point.id;
    if asked.words.as_ref().is_some_and(|words| words.trim().is_empty()) {
        return Err(format!("{id}: words is blank: give what the person said"));
    }
    let named = match (&asked.choice, asked.withdraw) {
        (Some(named), false) => named,
        (None, true) if asked.line.is_none() => return Ok(What::Withdrew),
        (None, true) => return Err(format!("{id}: a decision taken back has no line")),
        _ => return Err(format!("{id}: give a choice, or withdraw")),
    };
    let choice = the_choice(point, via, named)?;
    let line = match (choice.takes_line.then_some(point.line).flatten(), asked.line) {
        (None, None) => None,
        (None, Some(_)) => return Err(format!("{id}: {} takes no line", choice.id)),
        (Some(line), None) => return Err(format!("{id}: {} needs a line, from {} to {}", choice.id, line.min, line.max)),
        (Some(line), Some(at)) if !(line.min..=line.max).contains(&at) => {
            return Err(format!("{id}: the line {at} does not lie from {} to {}", line.min, line.max));
        }
        (Some(_), at) => at,
    };
    Ok(What::Chose { choice: choice.id.clone(), say: point.say.clone(), title: choice.title.clone(), line })
}

fn the_choice<'a>(point: &'a Point, via: Via, named: &str) -> Result<&'a Choice, String> {
    let name = |choice: &'a Choice| match via {
        Via::Screen => choice.title.as_str(),
        Via::Chat => choice.id.as_str(),
    };
    point.choices.iter().find(|choice| name(choice) == named).ok_or_else(|| {
        let what = if via == Via::Screen { "answer" } else { "choice" };
        let names: Vec<&str> = point.choices.iter().map(name).collect();
        format!("{}: no {what} {named:?}; it has {}", point.id, names.join(", "))
    })
}
