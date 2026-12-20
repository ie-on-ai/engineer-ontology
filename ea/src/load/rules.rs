//! `rules/*.md`: the headings (each rule's id and title) and the "Last used" lines.
//!
//! A rule is a line beginning `## `, outside fenced code. Its id is the text between `## ` and
//! the first colon, and its title is the text after that colon. Its "Last used" text is what
//! follows `**Last used:**` on the first such line before the next rule.

use super::file_names;
use crate::model::{Repo, Rule};
use crate::problem::Problem;
use std::path::Path;

const LAST_USED: &str = "**Last used:**";

pub fn load(root: &Path, repo: &mut Repo, problems: &mut Vec<Problem>) {
    let dir = root.join("rules");
    for name in file_names(&dir) {
        let Some(file) = name.strip_suffix(".md") else { continue };
        match std::fs::read_to_string(dir.join(&name)) {
            Ok(text) => repo.rules.extend(rules_in(file, &text)),
            Err(e) => problems.push(Problem::new(format!("rules/{name}"), "file", format!("cannot be read ({})", e.kind()))),
        }
    }
}

fn rules_in(file: &str, text: &str) -> Vec<Rule> {
    let lines: Vec<&str> = text.lines().collect();
    let fenced = frame::markdown::in_fences(&lines);
    let mut rules: Vec<Rule> = Vec::new();
    for (line, fenced) in lines.iter().zip(fenced) {
        if fenced {
            continue;
        }
        if let Some(heading) = line.strip_prefix("## ") {
            let (id, title) = heading.split_once(':').unwrap_or((heading, ""));
            rules.push(Rule { file: file.to_string(), id: id.trim().to_string(), title: title.trim().to_string(), last_used: None });
        } else if let Some(rest) = line.strip_prefix(LAST_USED)
            && let Some(rule) = rules.last_mut().filter(|rule| rule.last_used.is_none())
        {
            rule.last_used = Some(rest.trim().to_string());
        }
    }
    rules
}
