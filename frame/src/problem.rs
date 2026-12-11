//! Problems, notes and the report: what a check says about the books.

use std::fmt;

/// A fault in the books: the file it is in, the field or place in it, and what is wrong.
/// Problems sort by file, then field, then what.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problem {
    pub file: String,
    pub field: String,
    pub what: String,
}

impl Problem {
    /// A problem in `file`, at `field`, saying `what`.
    pub fn new(file: impl Into<String>, field: impl Into<String>, what: impl Into<String>) -> Problem {
        Problem { file: file.into(), field: field.into(), what: what.into() }
    }
}

impl fmt::Display for Problem {
    /// Reads `file: field: what`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}: {}", self.file, self.field, self.what)
    }
}

/// Something worth saying that does not make the books wrong. It has the shape of a problem and
/// does not count toward the exit code.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Note {
    pub file: String,
    pub field: String,
    pub what: String,
}

impl Note {
    /// A note about `file`, at `field`, saying `what`.
    pub fn new(file: impl Into<String>, field: impl Into<String>, what: impl Into<String>) -> Note {
        Note { file: file.into(), field: field.into(), what: what.into() }
    }
}

impl fmt::Display for Note {
    /// Reads `file: field: what`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}: {}", self.file, self.field, self.what)
    }
}

/// What a check found: the problems, and the notes.
#[derive(Debug, Default)]
pub struct Report {
    pub problems: Vec<Problem>,
    pub notes: Vec<Note>,
}

impl Report {
    /// 0 when there is no problem, 1 when there is one or more. Notes do not count.
    pub fn exit_code(&self) -> i32 {
        i32::from(!self.problems.is_empty())
    }
}

/// Puts the problems in order (file, field, what) and drops each repeat.
pub fn sort_dedup(problems: &mut Vec<Problem>) {
    problems.sort();
    problems.dedup();
}

/// The words for an id that is not on a name list: the id in quotes, as Rust writes a string
/// with `{:?}`, then the list's file.
pub fn not_on(id: &str, list_file: &str) -> String {
    format!("{id:?} is not on {list_file}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_on_quotes_as_debug() {
        assert_eq!(not_on("le\"ak", "lists/goes-wrong.json"), "\"le\\\"ak\" is not on lists/goes-wrong.json");
        assert_eq!(not_on("leak", "catalog/lists/verdicts.json"), "\"leak\" is not on catalog/lists/verdicts.json");
    }

    #[test]
    fn not_on_escapes_a_backslash_and_keeps_a_letter_with_an_accent() {
        assert_eq!(not_on("a\\b", "l.json"), "\"a\\\\b\" is not on l.json");
        assert_eq!(not_on("é", "l.json"), "\"é\" is not on l.json");
    }

    #[test]
    fn report_exit_code() {
        let mut report = Report::default();
        assert_eq!(report.exit_code(), 0);
        report.notes.push(Note::new("f", "g", "h"));
        assert_eq!(report.exit_code(), 0);
        report.problems.push(Problem::new("f", "g", "h"));
        assert_eq!(report.exit_code(), 1);
    }

    #[test]
    fn a_problem_and_a_note_read_file_field_what() {
        assert_eq!(Problem::new("a.json", "id", "is odd").to_string(), "a.json: id: is odd");
        assert_eq!(Note::new("a.json", "id", "is odd").to_string(), "a.json: id: is odd");
    }

    #[test]
    fn sort_dedup_sorts_by_file_field_what_and_drops_repeats() {
        let mut problems = vec![
            Problem::new("b", "x", "1"),
            Problem::new("a", "z", "1"),
            Problem::new("a", "y", "2"),
            Problem::new("a", "y", "1"),
            Problem::new("a", "y", "1"),
        ];
        sort_dedup(&mut problems);
        assert_eq!(
            problems,
            vec![Problem::new("a", "y", "1"), Problem::new("a", "y", "2"), Problem::new("a", "z", "1"), Problem::new("b", "x", "1"),]
        );
    }
}
