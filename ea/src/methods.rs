//! The methods on the list: which of them a record's ticks allow, and which closed cases used
//! each. A case counts as a use when its tags list the method.

use crate::model::{Case, Lists, Method, Record, Repo};
use crate::text;
use serde_json::{Map, Value, json};

/// A closed case that used a method, and its note on the method when it has one.
pub type Use<'a> = (&'a Case, Option<&'a str>);

/// What `ea methods` is asked for.
pub struct Ask<'a> {
    /// Only the methods that this record's ticks allow.
    pub record: Option<&'a Record>,
    /// Only the methods that no closed case has used.
    pub not_yet: bool,
}

/// Whether the ticks allow the method: each of its needs has one of its ticks among them.
pub fn fits(method: &Method, ticks: &[String]) -> bool {
    method.needs.iter().all(|need| need.iter().any(|tick| ticks.contains(tick)))
}

/// The done cases whose tags list the method, in id order, each with its note.
pub fn uses<'a>(repo: &'a Repo, method: &str) -> Vec<Use<'a>> {
    uses_in(repo.cases.iter(), method)
}

/// The cases whose tags list the method, in id order, each with its note. Shared by `ea methods`
/// (all done cases) and `ea export` (only the exported cases).
pub(crate) fn uses_in<'a, I: IntoIterator<Item = &'a Case>>(cases: I, method: &str) -> Vec<Use<'a>> {
    cases
        .into_iter()
        .filter_map(|case| {
            let tags = case.tags.as_ref()?;
            tags.methods.iter().any(|used| used == method).then_some((case, tags.note(method)))
        })
        .collect()
}

/// The cases by their short names, each with its note in brackets, or `not yet` for none.
pub fn used_in(uses: &[Use]) -> String {
    if uses.is_empty() {
        return "not yet".to_string();
    }
    let named: Vec<String> = uses
        .iter()
        .map(|(case, note)| match note {
            Some(note) => format!("{} ({note})", short(case)),
            None => short(case).to_string(),
        })
        .collect();
    named.join("; ")
}

/// A case's short name. A case whose short name is not filled goes by its id, as in the case
/// table; so would a case without tags, which is no use of a method.
pub fn short(case: &Case) -> &str {
    case.tags.as_ref().map(|tags| tags.short.trim()).filter(|short| !short.is_empty()).unwrap_or(&case.id)
}

/// The methods asked for, in the order of the list, each with its uses.
fn chosen<'a>(repo: &'a Repo, lists: &'a Lists, ask: &Ask) -> Vec<(&'a Method, Vec<Use<'a>>)> {
    let ticks = ask.record.and_then(|record| record.shape.as_deref());
    lists
        .methods
        .iter()
        .flatten()
        .filter(|method| ticks.is_none_or(|ticks| fits(method, ticks)))
        .map(|method| (method, uses(repo, &method.id)))
        .filter(|(_, uses)| !ask.not_yet || uses.is_empty())
        .collect()
}

/// `ea methods` as text: the record's ticks when one is named, an entry for each method, and a
/// line that counts them, a blank line between each.
pub fn text(repo: &Repo, lists: &Lists, ask: &Ask) -> String {
    let chosen = chosen(repo, lists, ask);
    let mut parts: Vec<String> = Vec::new();
    if let Some(record) = ask.record {
        let ticks = record.shape.as_deref().unwrap_or_default().join(", ");
        parts.push(text::wrap(&ticks, &format!("{}: ", record.name), "    "));
    }
    parts.extend(chosen.iter().map(|(method, uses)| entry(method, uses)));
    let unused = chosen.iter().filter(|(_, uses)| uses.is_empty()).count();
    parts.push(closing(ask, chosen.len(), unused, lists.methods.as_ref().map_or(0, Vec::len)));
    parts.join("\n")
}

/// One method: its id and title, then when it applies, what it needs, the questions it answers
/// and the cases that used it.
fn entry(method: &Method, uses: &[Use]) -> String {
    let needs: Vec<String> = method.needs.iter().map(|need| need.join(" or ")).collect();
    let questions: Vec<String> = method.questions.iter().map(u8::to_string).collect();
    let used = if uses.is_empty() { used_in(uses) } else { format!("{}: {}", text::counted(uses.len(), "case", "cases"), used_in(uses)) };
    [
        text::wrap(&method.title, &format!("{}: ", method.id), "    "),
        text::labelled("when", &method.when),
        text::labelled("needs", &needs.join("; ")),
        text::labelled("questions", &questions.join(", ")),
        text::labelled("used in", &used),
    ]
    .concat()
}

/// The line that counts: how many of all the methods were asked for, and how.
fn closing(ask: &Ask, chosen: usize, unused: usize, all: usize) -> String {
    let methods = if all == 1 { "method" } else { "methods" };
    let (fit, are) = if chosen == 1 { ("fits", "is") } else { ("fit", "are") };
    match (ask.record.is_some(), ask.not_yet) {
        (false, false) => format!("{all} {methods}, {unused} not yet used\n"),
        (false, true) => format!("{chosen} of {all} {methods} not yet used\n"),
        (true, false) => format!("{chosen} of {all} {methods} {fit} these ticks\n"),
        (true, true) => format!("{chosen} of {all} {methods} {fit} these ticks and {are} not yet used\n"),
    }
}

/// `ea methods --json`: a list, a method to an entry, with its uses under `cases`.
pub fn json(repo: &Repo, lists: &Lists, ask: &Ask) -> String {
    let list: Vec<Value> = chosen(repo, lists, ask).iter().map(|(method, uses)| method_value(method, uses)).collect();
    format!("{:#}\n", Value::Array(list))
}

/// One method as JSON: the same entry `ea methods --json` prints, shared with `ea export`.
pub(crate) fn method_value(method: &Method, uses: &[Use]) -> Value {
    let cases: Vec<Value> = uses
        .iter()
        .map(|(case, note)| {
            let mut entry = Map::new();
            entry.insert("id".to_string(), case.id.as_str().into());
            entry.insert("short".to_string(), short(case).into());
            if let Some(note) = note {
                entry.insert("note".to_string(), (*note).into());
            }
            Value::Object(entry)
        })
        .collect();
    json!({
        "id": method.id,
        "title": method.title,
        "when": method.when,
        "questions": method.questions,
        "needs": method.needs,
        "cases": cases,
    })
}
