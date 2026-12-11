//! Marked blocks and expect lines in documents, and the plan of what `ea write` would change.
//!
//! A block that `ea write` owns lies between the lines `<!-- ea:begin NAME -->` and
//! `<!-- ea:end NAME -->`. There are four: `cases` and `counts` come from the done cases, and
//! `methods` and `shape` need the name lists as well. A number in a hand-written sentence is
//! pinned by a line `<!-- ea:expect name=number -->`. Each begins its line. None of them counts
//! inside fenced code or when it is indented, which is how documents quote them as examples.

use crate::counts::Counts;
use crate::generate;
use crate::model::Repo;
use crate::problem::Problem;
use frame::marks::{self, PinFault};
use std::path::Path;

const INDEX: &str = "cases/index.json";
const STALE: &str = "stale, run bin/ea write";

/// What `ea write` would do, and what there is to say about the generated text as it stands.
#[derive(Default)]
pub struct Plan {
    /// For each file whose generated text differs from what is on disk: its path and its new
    /// text, in path order.
    pub changes: Vec<(String, String)>,
    /// Markers that are broken. While there is one, nothing is written.
    pub broken: Vec<Problem>,
    /// Expect lines that do not hold. They stop no write: the sentence beside such a line is
    /// rewritten by hand, and the line with it.
    pub expect: Vec<Problem>,
    /// One problem for each generated text that is behind, for `ea check`.
    pub stale: Vec<Problem>,
}

pub fn plan(repo: &Repo, counts: &Counts) -> Plan {
    let mut plan = Plan::default();
    let index = generate::index(repo);
    if frame::plan::differs(&repo.root.join(INDEX), &index) {
        plan.stale.push(Problem::new(INDEX, "file", STALE));
        plan.changes.push((INDEX.to_string(), index));
    }
    // A block that needs the name lists has no text in a repository without them. The lists
    // are private to the repository that keeps them, so a copy of a document elsewhere keeps the
    // text it was given: such a block is neither written nor called stale.
    let lists = repo.lists.as_ref();
    let texts = [
        ("cases", Some(generate::cases_table(repo))),
        ("counts", Some(generate::counts_block(counts))),
        ("methods", lists.filter(|lists| lists.methods.is_some()).map(|lists| generate::methods_table(repo, lists))),
        ("shape", lists.filter(|lists| lists.data_shape.is_some()).map(generate::shape_questions)),
    ];
    for rel in documents(&repo.root) {
        match std::fs::read_to_string(repo.root.join(&rel)) {
            Ok(text) => document(&rel, &text, &texts, counts, &mut plan),
            Err(e) => plan.broken.push(Problem::new(rel, "file", format!("cannot be read ({})", e.kind()))),
        }
    }
    plan.changes.sort();
    plan
}

/// The Markdown files that may carry markers: those in the root, and those under `docs/` except
/// under `docs/superpowers/`, whose designs and plans quote markers as examples.
pub fn documents(root: &Path) -> Vec<String> {
    frame::plan::documents(root, &["docs/superpowers"])
}

/// One document: its markers, its expect lines, and its new text if `ea write` would change it.
fn document(rel: &str, text: &str, texts: &[(&str, Option<String>)], counts: &Counts, plan: &mut Plan) {
    let scan = marks::scan("ea", text);
    let mut broken: Vec<Problem> = scan
        .errors
        .iter()
        .filter(|e| !matches!(e, marks::MarkError::Duplicate { .. }))
        .map(|e| Problem::new(rel, format!("line {}", e.line() + 1), e.text("ea")))
        .collect();
    for block in &scan.blocks {
        if !texts.iter().any(|(known, _)| *known == block.name) {
            let known: Vec<&str> = texts.iter().map(|(known, _)| *known).collect();
            let what = format!("unknown block, the known ones are {}", all_of(&known));
            broken.push(Problem::new(rel, format!("ea:begin {}", block.name), what));
        }
    }
    // An expect line inside a block is generated text's to replace, so it is not asked.
    for pin in scan.pins.iter().filter(|pin| pin.within.is_none()) {
        expect(rel, pin, counts, &mut plan.expect);
    }
    if !broken.is_empty() {
        plan.broken.extend(broken);
        return;
    }

    // A known block with no text to give is left as it stands.
    let body = |name: &str| texts.iter().find(|(known, _)| *known == name).and_then(|(_, generated)| generated.clone());
    let lines = marks::lines_of(text);
    for block in &scan.blocks {
        if body(&block.name).is_some_and(|generated| marks::block_text(&lines, block) != generated) {
            plan.stale.push(Problem::new(rel, format!("ea:begin {}", block.name), STALE));
        }
    }
    let new = marks::replace_blocks(text, &scan.blocks, &body);
    if new != text {
        plan.changes.push((rel.to_string(), new));
    }
}

/// Names as a sentence lists them: `cases, counts, methods and shape`.
fn all_of(names: &[&str]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// The items of one expect line against the counts. A problem names the line, because a
/// document pins one count in several places and each sentence is mended by hand.
fn expect(rel: &str, pin: &marks::Pin, counts: &Counts, problems: &mut Vec<Problem>) {
    let count = |name: &str| counts.get(name).map(|number| number as u64);
    for fault in marks::check_pin(pin, &count) {
        let what = match fault {
            PinFault::NotNameNumber { item } => format!("ea:expect: {item:?} is not written as name=number"),
            PinFault::NotWholeNumber { name, number } => format!("ea:expect {name}: {number:?} is not a whole number"),
            PinFault::NoSuchCount { name, .. } => format!("ea:expect {name}: no such count"),
            PinFault::Moved { name, written, now } => {
                format!("ea:expect {name}: the text was written for {written}, the count is now {now}")
            }
        };
        problems.push(Problem::new(rel, format!("line {}", pin.line + 1), what));
    }
}

/// Writes one file of a plan: through a temporary file in the same folder, renamed into place,
/// so that a reader never meets half a file. The file keeps the permissions it had.
pub fn write(root: &Path, rel: &str, text: &str) -> std::io::Result<()> {
    frame::plan::write_atomic(&root.join(rel), text, &format!(".ea-{}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four texts are each empty or end in a line end, which `replace_blocks` relies on: it
    /// adds a line end to a body without one, and the stale test compares the raw text.
    #[test]
    fn the_four_texts_are_each_empty_or_end_in_a_line_end() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/books");
        let (repo, problems) = crate::load::load(&root);
        assert!(problems.is_empty(), "{problems:?}");
        let counts = Counts::of(&repo);
        let lists = repo.lists.as_ref().expect("the books have lists");
        let texts = [
            generate::cases_table(&repo),
            generate::counts_block(&counts),
            generate::methods_table(&repo, lists),
            generate::shape_questions(lists),
        ];
        for text in texts {
            assert!(text.is_empty() || text.ends_with('\n'), "{text:?}");
        }
    }
}
