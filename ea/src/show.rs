//! One case written out: in full for `ea show`, and the parts that the look-up shares with it.
//!
//! The strict part of a case file is laid out by this module. The free part (`context`,
//! `inferred`, `actions`, `open_items`) is shown as it comes, whatever its shape: `free` writes
//! any JSON value as indented lines, so a case that words its context another way is still shown.

use crate::generate;
use crate::model::{Case, Item, Lists, Status, Tags, title_of};
use crate::{desk, text};
use serde_json::Value;

/// The columns before a value, at any depth: a value starts where the value of a tag starts.
const BEFORE_A_VALUE: usize = 16;

/// The free lists of a case file, with the head each is shown under.
const INFERRED: (&str, &str) = ("inferred", "Inferred");
const ADVISED_AND_OPEN: [(&str, &str); 2] = [("actions", "Actions"), ("open_items", "Open items")];

/// One done case in full: its head and title, its tags, its context, what was inferred, its
/// hypotheses with verdicts and deciding texts, its findings, what was advised and left open,
/// what a person decided on its desk, what review caught and the rules it added. A part with nothing in it is left out. Without
/// lists, ids are shown as written.
pub fn case(case: &Case, lists: Option<&Lists>) -> String {
    let tags = case.tags.as_ref();
    let mut head = case.id.clone();
    if let Some(short) = tags.map(|tags| tags.short.trim()).filter(|short| !short.is_empty()) {
        head.push_str("    ");
        head.push_str(short);
    }
    let mut parts = vec![format!("{head}    {}\n{}", Status::Done.word(), text::wrap(&case.title, "", "")), about(case, lists)];

    let free_part =
        |head: &str, value: Option<&Value>| value.filter(|value| !nothing(value)).map(|value| format!("{head}\n{}", free(value, 1)));
    let more = |key: &str| case.more.iter().find(|(name, _)| name == key).map(|(_, value)| value);
    parts.extend(free_part("Context", Some(&case.context)));
    parts.extend(free_part(INFERRED.1, more(INFERRED.0)));
    if !case.hypotheses.is_empty() {
        parts.push(format!("Hypotheses\n{}", hypotheses(case, true).concat()));
    }
    if !case.findings.is_empty() {
        let findings = case.findings.iter().map(|finding| {
            let first = format!("  {}  ", finding.id);
            text::wrap(&finding.statement, &first, &" ".repeat(first.chars().count()))
        });
        parts.push(format!("Findings\n{}", findings.collect::<String>()));
    }
    for (key, head) in ADVISED_AND_OPEN {
        parts.extend(free_part(head, more(key)));
    }
    parts.extend(desk::decided(case));
    if let Some(tags) = tags {
        let review: String =
            tags.review.iter().filter(|line| !line.trim().is_empty()).map(|line| text::wrap(line, "  - ", "    ")).collect();
        if !review.is_empty() {
            parts.push(format!("Review\n{review}"));
        }
        let rules: Vec<&str> = tags.rules_added.iter().map(|rule| rule.trim()).filter(|rule| !rule.is_empty()).collect();
        if !rules.is_empty() {
            parts.push(format!("Rules added\n{}", text::wrap(&rules.join(", "), "  ", "  ")));
        }
        let extended: Vec<&str> = tags.rules_extended.iter().map(|rule| rule.trim()).filter(|rule| !rule.is_empty()).collect();
        if !extended.is_empty() {
            parts.push(format!("Rules extended\n{}", text::wrap(&extended.join(", "), "  ", "  ")));
        }
    }
    parts.join("\n")
}

/// An unfinished case: its status, and why there is no more to show.
pub fn unfinished(id: &str, status: Status) -> String {
    format!("{id}    {}\nnot in the books yet: a case enters them when its status becomes done\n", status.word())
}

/// What the case was about, a labelled line each: its questions and records, and from its tags
/// its data, its machine, what goes wrong, where the faults came from, what was held back and
/// its methods. A case without tags says that it has none.
fn about(case: &Case, lists: Option<&Lists>) -> String {
    let questions: Vec<&str> = case.questions().into_iter().map(generate::question_name).collect();
    let mut lines = vec![text::labelled(if questions.len() == 1 { "question" } else { "questions" }, &questions.join(" "))];
    let records = text::labelled("records", &case.records_read().join(", "));
    let Some(tags) = case.tags.as_ref() else {
        lines.push(records);
        lines.push(text::labelled("tags", "none yet (bin/ea check says what a closed case owes)"));
        return lines.concat();
    };
    lines.extend(labelled("data", &tags.data));
    lines.push(records);

    // The machine kind by its title, with its group; one that is on no list stands as written.
    let mut machine = lists.map_or(tags.machine.as_str(), |lists| lists.kind_title(&tags.machine)).trim().to_string();
    let group = lists.and_then(|lists| lists.group_of(&tags.machine)).map(|group| group.title.trim());
    if let Some(group) = group.filter(|group| !group.is_empty()) {
        machine.push_str(&format!(" ({group})"));
    }
    if !tags.part.trim().is_empty() {
        machine.push_str(&format!(": {}", tags.part));
    }
    lines.extend(labelled("machine", &machine));
    // Each part by its title on lists/parts.json; one that is on no list stands as written.
    let parts: Vec<&str> = tags
        .parts
        .iter()
        .map(|id| {
            let part = lists.and_then(|lists| lists.parts.as_ref()).into_iter().flatten().find(|part| part.id == *id);
            part.map(|part| part.title.trim()).filter(|title| !title.is_empty()).unwrap_or(id.trim())
        })
        .filter(|title| !title.is_empty())
        .collect();
    lines.extend(labelled("parts", &parts.join(", ")));

    let titles = |list: fn(&Lists) -> &Option<Vec<Item>>, ids: &[String]| -> String {
        ids.iter().map(|id| lists.map_or(id.as_str(), |lists| title_of(list(lists), id))).collect::<Vec<&str>>().join(", ")
    };
    lines.extend(labelled("goes wrong", &titles(|lists| &lists.goes_wrong, &tags.goes_wrong)));
    lines.extend(labelled("faults", &titles(|lists| &lists.faults_from, &tags.faults_from)));
    lines.extend(labelled("held back", &titles(|lists| &lists.hold_back, &tags.hold_back)));
    lines.extend(labelled("methods", &methods_of(tags)));
    lines.concat()
}

/// A labelled line, or none when there is nothing to say.
pub fn labelled(label: &str, value: &str) -> Option<String> {
    (!value.trim().is_empty()).then(|| text::labelled(label, value))
}

/// The methods of a case in the order of its tags, each with the case's note on it.
pub fn methods_of(tags: &Tags) -> String {
    let methods = tags.methods.iter().map(|method| match tags.note(method) {
        Some(note) => format!("{method} ({note})"),
        None => method.clone(),
    });
    methods.collect::<Vec<String>>().join("; ")
}

/// The hypotheses of a case: each with its kind and its verdict on a labelled line, and its
/// statement under them. With `deciding`, the verdict is followed by its deciding text when
/// the case file gives one. A hypothesis whose tags name no kind goes by its id alone.
pub fn hypotheses(case: &Case, deciding: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for hypothesis in &case.hypotheses {
        let label = match case.kind_of(&hypothesis.id) {
            Some(kind) => format!("{} {kind}", hypothesis.id),
            None => hypothesis.id.clone(),
        };
        let entry = case.verdict_of(&hypothesis.id);
        let mut verdict = entry.map_or("no verdict", |entry| entry.verdict.plain()).to_string();
        let said = entry.and_then(|entry| entry.deciding_text.as_deref()).filter(|said| deciding && !said.trim().is_empty());
        if let Some(said) = said {
            verdict.push_str(&format!(": {said}"));
        }
        lines.push(text::labelled(&label, &verdict));
        if !hypothesis.statement.trim().is_empty() {
            lines.push(text::wrap(&hypothesis.statement, "      ", "      "));
        }
    }
    lines
}

/// Whether a free value holds nothing to show: no value, blank text, an empty list or object.
fn nothing(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(list) => list.is_empty(),
        Value::Object(map) => map.is_empty(),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

/// Any JSON value as indented lines, two spaces in for each step of `depth`. An object is a
/// line for each entry in the file's order; a list is a dash for each element; text is a wrapped
/// paragraph; anything else is written as JSON writes it.
pub fn free(value: &Value, depth: usize) -> String {
    let indent = "  ".repeat(depth);
    match value {
        Value::Object(map) if !map.is_empty() => map.iter().map(|(key, value)| entry(key, value, depth)).collect(),
        Value::Array(list) if !list.is_empty() => list.iter().map(|element| in_a_list(element, &indent)).collect(),
        other => text::wrap(&plain(other), &indent, &indent),
    }
}

/// One entry of an object. An object or a list that holds something has its key on a line and
/// its contents one step deeper. Anything else follows its key on the same line, in a label
/// column that narrows with the depth, so that values at every depth start in one column.
fn entry(key: &str, value: &Value, depth: usize) -> String {
    let indent = "  ".repeat(depth);
    let key = text::one_line(key);
    if matches!(value, Value::Object(_) | Value::Array(_)) && !nothing(value) {
        return text::wrap(&key, &indent, &indent) + &free(value, depth + 1);
    }
    let width = (BEFORE_A_VALUE - 1).saturating_sub(indent.len());
    let first = format!("{indent}{key:<width$} ");
    text::wrap(&plain(value), &first, &" ".repeat(first.chars().count()))
}

/// One element of a list, after a dash. An object that holds something is its `key: value`
/// pairs, joined by `; ` when that fits the line, and one pair to a line when it does not; a
/// pair that is too long goes on two spaces further in.
fn in_a_list(value: &Value, indent: &str) -> String {
    let first = format!("{indent}- ");
    let under = format!("{indent}  ");
    let Some(map) = value.as_object().filter(|map| !map.is_empty()) else {
        return text::wrap(&plain(value), &first, &under);
    };
    let pairs: Vec<String> = map.iter().map(|(key, value)| format!("{}: {}", text::one_line(key), text::one_line(&plain(value)))).collect();
    let joined = pairs.join("; ");
    if first.chars().count() + joined.chars().count() <= text::WIDTH {
        return text::wrap(&joined, &first, &under);
    }
    let further = format!("{under}  ");
    pairs.iter().enumerate().map(|(i, pair)| text::wrap(pair, if i == 0 { &first } else { &under }, &further)).collect()
}

/// A value on one line: text as it is, anything else as JSON writes it.
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
