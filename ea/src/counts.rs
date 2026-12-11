//! The counts of the books, from the files as they stand. What is counted over cases is counted
//! over done cases only, so a case that is still open moves none of it.

use crate::model::{Repo, Verdict};

/// An ordered list of names and whole numbers.
pub struct Counts {
    entries: Vec<(String, usize)>,
}

impl Counts {
    pub fn of(repo: &Repo) -> Counts {
        let mut entries: Vec<(String, usize)> = Vec::new();
        let mut add = |name: &str, number: usize| entries.push((name.to_string(), number));

        add("cases_done", repo.cases.len());
        add("cases_in_progress", repo.in_progress.len());
        for q in 1..=5u8 {
            add(&format!("q{q}"), repo.cases.iter().filter(|case| case.question == q).count());
        }
        for q in 1..=5u8 {
            add(&format!("q{q}_tagged"), repo.cases.iter().filter(|case| case.questions().contains(&q)).count());
        }

        let verdicts = |word: Verdict| repo.cases.iter().flat_map(|case| &case.verdicts).filter(|entry| entry.verdict == word).count();
        add("hypotheses", repo.cases.iter().map(|case| case.hypotheses.len()).sum());
        add("supported", verdicts(Verdict::Supported));
        add("rejected", verdicts(Verdict::Rejected));
        add("cannot_tell", verdicts(Verdict::CannotTell));
        add("findings", repo.cases.iter().map(|case| case.findings.len()).sum());

        // The rule files, the largest first and by name among equals.
        let mut files: Vec<(&str, usize)> = Vec::new();
        for rule in &repo.rules {
            match files.iter_mut().find(|(file, _)| *file == rule.file) {
                Some((_, rules)) => *rules += 1,
                None => files.push((&rule.file, 1)),
            }
        }
        files.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        add("rules", repo.rules.len());
        for (file, rules) in files {
            add(&format!("rules_{file}"), rules);
        }

        add("tests", repo.shared_tests + repo.cases.iter().map(|case| case.tests).sum::<usize>());
        add("records", repo.record_files.len());
        add("records_read", repo.records.len());
        Counts { entries }
    }

    pub fn get(&self, name: &str) -> Option<usize> {
        self.entries.iter().find(|(known, _)| known == name).map(|(_, number)| *number)
    }

    /// Seven lines: a label in 13 columns, then the numbers.
    pub fn to_text(&self) -> String {
        let n = |name: &str| self.get(name).unwrap_or(0);
        let by_question: Vec<String> = (1..=5).map(|q| format!("{q}: {}", n(&format!("q{q}")))).collect();
        let verdicts =
            [format!("supported {}", n("supported")), format!("rejected {}", n("rejected")), format!("cannot tell {}", n("cannot_tell"))];
        let rule_files: Vec<String> =
            self.entries.iter().filter_map(|(name, rules)| Some(format!("{} {rules}", name.strip_prefix("rules_")?))).collect();
        let lines = [
            format!("{:<13}{} done, {} in progress", "cases", n("cases_done"), n("cases_in_progress")),
            format!("{:<13}{}", "by question", by_question.join("    ")),
            line("hypotheses", n("hypotheses"), &verdicts),
            line("findings", n("findings"), &[]),
            line("rules", n("rules"), &rule_files),
            line("tests", n("tests"), &[]),
            line("records", n("records"), &[format!("read by a done case {}", n("records_read"))]),
        ];
        lines.iter().map(|line| format!("{line}\n")).collect()
    }

    /// One object, a name to a line, in the order of the names.
    pub fn to_json(&self) -> String {
        let lines: Vec<String> =
            self.entries.iter().map(|(name, number)| format!("  {}: {number}", serde_json::Value::from(name.as_str()))).collect();
        format!("{{\n{}\n}}\n", lines.join(",\n"))
    }
}

/// A label in 13 columns and a number, which takes 8 columns when parts follow it. The parts are
/// four spaces apart, and no line ends in a space.
fn line(label: &str, number: usize, parts: &[String]) -> String {
    if parts.is_empty() { format!("{label:<13}{number}") } else { format!("{label:<13}{number:<8}{}", parts.join("    ")) }
}
