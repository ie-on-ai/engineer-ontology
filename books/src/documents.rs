//! The declared documents: their blocks and pins, and the plan of what `onto write` would change.
//!
//! A block that `onto write` owns lies between the lines `<!-- P:begin NAME -->` and
//! `<!-- P:end NAME -->`, `P` being the declared prefix, and a number in a sentence is pinned by
//! `<!-- P:expect name=number -->`. The known blocks and their texts are `generate::bodies`.

use std::path::Path;

use frame::marks::{self, PinFault};
use frame::problem::{Problem, sort_dedup};

use crate::books::Books;
use crate::counts::Counts;
use crate::files;
use crate::generate;

const STALE: &str = "stale, run onto write";

/// What `onto write` would do, and what there is to say about the documents as they stand.
#[derive(Debug, Default)]
pub struct Plan {
    /// For each document whose generated text differs from what is on disk: its path and its new
    /// text, in path order.
    pub changes: Vec<(String, String)>,
    /// Documents that cannot be read, broken markers and unknown blocks. While there is one,
    /// nothing is written.
    pub broken: Vec<Problem>,
    /// Pins that do not hold. They stop no write: the sentence beside such a pin is rewritten by
    /// hand, and the pin with it.
    pub expect: Vec<Problem>,
    /// One problem for each block whose generated text is behind.
    pub stale: Vec<Problem>,
}

/// The plan over the declared documents.
pub fn plan(root: &Path, books: &Books, counts: &Counts) -> Plan {
    let mut plan = Plan::default();
    let prefix = books.decl.prefix.as_str();
    let texts = generate::bodies(books, counts);
    // An entry that names one file, without `*` and without a trailing `/`, must name a plain file.
    for entry in &books.decl.documents.include {
        let plain = std::fs::symlink_metadata(root.join(entry)).is_ok_and(|m| m.is_file());
        if !entry.contains('*') && !entry.ends_with('/') && !plain {
            plan.broken.push(Problem::new(entry, "document", "missing"));
        }
    }
    for rel in files::select(root, &books.decl.documents.include, &books.decl.documents.exclude) {
        match std::fs::read_to_string(root.join(&rel)) {
            Ok(text) => document(&rel, &text, prefix, &texts, counts, &mut plan),
            Err(e) => plan.broken.push(Problem::new(rel, "file", format!("cannot be read ({:?})", e.kind()))),
        }
    }
    plan.changes.sort();
    plan
}

/// Every problem `onto check` gives: the books' and the counts', and, when every file read, the
/// documents'. Sorted, without repeats.
pub fn all_problems(root: &Path, books: &Books, counts: &Counts) -> Vec<Problem> {
    let mut problems = books.problems.clone();
    problems.extend(counts.problems.iter().cloned());
    if !books.unread {
        let plan = plan(root, books, counts);
        problems.extend(plan.broken);
        problems.extend(plan.expect);
        problems.extend(plan.stale);
    }
    sort_dedup(&mut problems);
    problems
}

/// One document: its markers, its pins, and its new text if `onto write` would change it.
fn document(rel: &str, text: &str, prefix: &str, texts: &[(String, String)], counts: &Counts, plan: &mut Plan) {
    let scan = marks::scan(prefix, text);
    // A block used twice is written twice, as in `ea`: it is not a broken marker.
    let mut broken: Vec<Problem> = scan
        .errors
        .iter()
        .filter(|e| !matches!(e, marks::MarkError::Duplicate { .. }))
        .map(|e| Problem::new(rel, format!("line {}", e.line() + 1), scan.error_text(e)))
        .collect();
    let body = |name: &str| texts.iter().find(|(known, _)| known == name).map(|(_, generated)| generated.clone());
    for block in &scan.blocks {
        if body(&block.name).is_none() {
            let known: Vec<&str> = texts.iter().map(|(known, _)| known.as_str()).collect();
            let what = format!("unknown block, the known ones are {}", all_of(&known));
            broken.push(Problem::new(rel, format!("{prefix}:begin {}", block.name), what));
        }
    }
    // A pin inside a block is generated text's to replace, so it is not asked.
    for pin in scan.pins.iter().filter(|pin| pin.within.is_none()) {
        expect(rel, prefix, pin, counts, &mut plan.expect);
    }
    if !broken.is_empty() {
        plan.broken.extend(broken);
        return;
    }

    let lines = marks::lines_of(text);
    for block in &scan.blocks {
        if body(&block.name).is_some_and(|generated| marks::block_text(&lines, block) != generated) {
            plan.stale.push(Problem::new(rel, format!("{prefix}:begin {}", block.name), STALE));
        }
    }
    let new = marks::replace_blocks(text, &scan.blocks, &body);
    if new != text {
        plan.changes.push((rel.to_string(), new));
    }
}

/// Names as a sentence lists them: `a, b and c`.
fn all_of(names: &[&str]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// The items of one pin against the counts. A problem names the line, because a document pins
/// one count in several places and each sentence is mended by hand.
fn expect(rel: &str, prefix: &str, pin: &marks::Pin, counts: &Counts, problems: &mut Vec<Problem>) {
    let count = |name: &str| counts.values.get(name).copied();
    for fault in marks::check_pin(pin, &count) {
        let what = match fault {
            PinFault::NotNameNumber { item } => format!("{prefix}:expect: {item:?} is not written as name=number"),
            PinFault::NotWholeNumber { name, number } => format!("{prefix}:expect {name}: {number:?} is not a whole number"),
            PinFault::NoSuchCount { name, .. } => format!("{prefix}:expect {name}: no such count"),
            PinFault::Moved { name, written, now } => {
                format!("{prefix}:expect {name}: the text was written for {written}, the count is now {now}")
            }
        };
        problems.push(Problem::new(rel, format!("line {}", pin.line + 1), what));
    }
}

/// Writes one document of a plan through a temporary file in the same folder, renamed into
/// place, so that a reader never meets half a file.
pub fn write(root: &Path, rel: &str, text: &str) -> std::io::Result<()> {
    frame::files::write_atomic(&root.join(rel), text, &format!(".onto-{}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_as_a_sentence_lists_them() {
        assert_eq!(all_of(&[]), "");
        assert_eq!(all_of(&["a"]), "a");
        assert_eq!(all_of(&["a", "b"]), "a and b");
        assert_eq!(all_of(&["a", "b", "c"]), "a, b and c");
    }
}
