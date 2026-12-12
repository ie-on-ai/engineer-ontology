//! The generated texts. The case table, the counts block and the index come from the done cases
//! alone, so they move when a case closes and at no other time. The method table and the
//! questions about a dataset's shape come from the name lists, and the method table from the
//! tags of the done cases too.

use crate::counts::Counts;
use crate::methods;
use crate::model::{Case, Lists, Repo, Verdict};
use crate::text;
use serde_json::{Value, json};

/// The five questions, as the table names them.
pub const QUESTIONS: [&str; 5] =
    ["1. Is it running?", "2. Is it running right?", "3. Same as its peers?", "4. Does it show in the product?", "5. Keep it running"];

/// A question by its number, as the table names it. A number that is none of the five is `?`.
pub fn question_name(number: u8) -> &'static str {
    QUESTIONS.get(usize::from(number).wrapping_sub(1)).copied().unwrap_or("?")
}

/// One row for each done case in id order, then a total row.
pub fn cases_table(repo: &Repo) -> String {
    let mut text = row(&["Case", "Question", "Data", "Hypotheses", "Supported", "Rejected", "Cannot tell"].map(String::from));
    text.push_str("|---|---|---|---|---|---|---|\n");
    let mut total = [0usize; 4];
    for case in &repo.cases {
        let tags = case.tags.as_ref();
        // Tags that are not filled show the case as a case without tags.
        let name = tags.map(|tags| tags.short.trim()).filter(|short| !short.is_empty()).unwrap_or(&case.id);
        let data = tags.map_or("", |tags| tags.data.as_str());
        let questions: Vec<&str> = case.questions().into_iter().map(question_name).collect();
        let numbers = [
            case.hypotheses.len(),
            verdicts(case, Verdict::Supported),
            verdicts(case, Verdict::Rejected),
            verdicts(case, Verdict::CannotTell),
        ];
        for (sum, number) in total.iter_mut().zip(numbers) {
            *sum += number;
        }
        let mut cells = vec![name.to_string(), questions.join(" "), data.to_string()];
        cells.extend(numbers.map(|number| number.to_string()));
        text.push_str(&row(&cells));
    }
    let mut cells = vec!["**Total**".to_string(), String::new(), String::new()];
    cells.extend(total.map(|number| format!("**{number}**")));
    text.push_str(&row(&cells));
    text
}

fn verdicts(case: &Case, word: Verdict) -> usize {
    case.verdicts.iter().filter(|entry| entry.verdict == word).count()
}

/// One table row. An empty cell is one space wide.
pub fn row(cells: &[String]) -> String {
    frame::table::row(cells, frame::table::PLAIN)
}

/// One row for each method in the order of the list: what the data must have, the method, the
/// questions it answers, and the closed cases that used it, each with its note. A method that no
/// case has used stands out in bold and says `not yet`.
pub fn methods_table(repo: &Repo, lists: &Lists) -> String {
    let mut text = row(&["If the data has…", "the method is…", "it answers question", "used here"].map(String::from));
    text.push_str("|---|---|---|---|\n");
    for method in lists.methods.iter().flatten() {
        let uses = methods::uses(repo, &method.id);
        let questions: Vec<String> = method.questions.iter().map(u8::to_string).collect();
        let stands_out = |cell: &str| {
            let cell = text::one_line(cell);
            if uses.is_empty() && !cell.is_empty() { format!("**{cell}**") } else { cell }
        };
        text.push_str(&row(&[stands_out(&method.when), stands_out(&method.title), questions.join(", "), methods::used_in(&uses)]));
    }
    text
}

/// The questions about a dataset's shape as a numbered list: the question in bold, then each of
/// its ticks, the id in backquotes before the title.
pub fn shape_questions(lists: &Lists) -> String {
    let questions = lists.data_shape.iter().flatten().enumerate();
    questions
        .map(|(i, question)| {
            let ticks: Vec<String> = question.ticks.iter().map(|(id, title)| format!("`{id}` {}", text::one_line(title))).collect();
            let ticks = if ticks.is_empty() { String::new() } else { format!(" {}.", ticks.join("; ")) };
            format!("{}. **{}**{ticks}\n", i + 1, text::one_line(&question.asks))
        })
        .collect()
}

/// What is counted over done cases, as a list. Rules, tests and the number of record files are
/// left out: they move whenever a file is added, and `ea counts` shows them.
pub fn counts_block(counts: &Counts) -> String {
    let n = |name: &str| counts.get(name).unwrap_or(0);
    let by_question: Vec<String> = (1..=5).map(|q| format!("{q}: {}", n(&format!("q{q}")))).collect();
    [
        format!("- Cases closed: {}.\n", n("cases_done")),
        format!("- By question: {}.\n", by_question.join(", ")),
        format!(
            "- Hypotheses: {} ({} supported, {} rejected, {} cannot tell).\n",
            n("hypotheses"),
            n("supported"),
            n("rejected"),
            n("cannot_tell")
        ),
        format!("- Findings: {}.\n", n("findings")),
        format!("- Dataset records read: {}.\n", n("records_read")),
    ]
    .concat()
}

/// `cases/index.json`: every done case in id order, with a two-space indent, text as typed and
/// a newline at the end.
pub fn index(repo: &Repo) -> String {
    let cases: Vec<Value> = repo
        .cases
        .iter()
        .map(|case| {
            let findings: Vec<Value> = case.findings.iter().map(|f| json!({"id": f.id, "statement": f.statement})).collect();
            json!({
                "id": case.id,
                "title": case.title,
                "question": case.question,
                "dataset": case.dataset,
                "status": "done",
                "findings": findings,
            })
        })
        .collect();
    format!("{:#}\n", json!({"cases": cases}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_kept_on_one_line_and_its_bars_are_escaped() {
        assert_eq!(row(&["  2 years | 3 shifts,\n  day and night ".to_string()]), "| 2 years \\| 3 shifts, day and night |\n");
    }

    #[test]
    fn an_empty_cell_is_one_space_wide() {
        assert_eq!(row(&["a".to_string(), String::new(), " ".to_string(), "b".to_string()]), "| a | | | b |\n");
    }
}
