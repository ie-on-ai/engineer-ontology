//! The desk of a closed case: the rows of its chart, whether it agrees with its case, and which
//! of its points a person has decided.
//!
//! The chart file is opened here and not in `load`, so only `ea check` and the desk itself read it.

use crate::load::desk::decisions_file;
use crate::model::{Axis, AxisKind, Case, Choice, Decision, Desk, Point, Repo, Via, What};
use crate::problem::Problem;
use crate::reader::{self, Sink};
use crate::{clock, text};
use frame::problem::Note;
use serde_json::{Map, Value, json};
use std::path::{Component, Path};

const ROWS_MAX: usize = 2000;
const KB_MAX: u64 = 200;

/// The chart's rows as its file has them, one value for each column.
pub struct Rows {
    /// x, y, the group, then each fact.
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

// ---- the chart file ----

/// The rows of the chart, with its numbers as numbers and the rest as text; or every problem of
/// the file, and of the desk's words about it.
pub fn rows(root: &Path, case: &Case, desk: &Desk) -> Result<Rows, Vec<Problem>> {
    let mut problems = Vec::new();
    let read = read_rows(root, case, desk, &mut problems);
    match read {
        Some(rows) if problems.is_empty() => Ok(rows),
        _ => Err(problems),
    }
}

fn read_rows(root: &Path, case: &Case, desk: &Desk, problems: &mut Vec<Problem>) -> Option<Rows> {
    let chart = &desk.chart;
    let desk_file = format!("cases/{}/desk.json", case.id);
    if let Some(what) = not_a_file_of(root, case, &chart.file) {
        problems.push(Problem::new(desk_file, "chart.file", what));
        return None;
    }
    let rel = format!("cases/{}/{}", case.id, chart.file);
    let records = records(root, &rel, problems)?;
    let (header, body) = records.split_first()?;

    let wanted: Vec<(String, &str)> = [
        ("chart.x.column".to_string(), chart.x.column.as_str()),
        ("chart.y.column".to_string(), chart.y.column.as_str()),
        ("chart.group.column".to_string(), chart.group_column.as_str()),
    ]
    .into_iter()
    .chain(chart.facts.iter().enumerate().map(|(i, fact)| (format!("chart.facts[{i}].column"), fact.column.as_str())))
    .collect();
    let mut places = Vec::new();
    for (field, column) in &wanted {
        match header.iter().position(|name| name == *column) {
            Some(place) => places.push(place),
            None => problems.push(Problem::new(&desk_file, field, format!("{column:?} is not a column of {}", chart.file))),
        }
    }
    if places.len() < wanted.len() {
        return None;
    }

    let mut sink = Sink::new(&rel, problems);
    let mut rows = Vec::new();
    for (i, record) in body.iter().enumerate() {
        let cell = |nth: usize| record[places[nth]].trim();
        let field = |nth: usize| format!("row {}, {}", i + 1, wanted[nth].1);
        let mut row = vec![
            value(cell(0), chart.x.kind, &field(0), &mut sink).unwrap_or_default(),
            value(cell(1), chart.y.kind, &field(1), &mut sink).unwrap_or_default(),
        ];
        if !chart.groups.iter().any(|group| group.id == cell(2)) {
            sink.add(field(2), format!("{:?} is not a group of the chart", cell(2)));
        }
        row.extend((2..places.len()).map(|nth| Value::from(cell(nth))));
        rows.push(row);
    }
    Some(Rows { columns: wanted.into_iter().map(|(_, column)| column.to_string()).collect(), rows })
}

/// The header and the rows of the file, within the limits and all of one length.
fn records(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Vec<csv::StringRecord>> {
    let mut sink = Sink::new(rel, problems);
    let path = root.join(rel);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => {
            sink.add("file", format!("cannot be read ({})", e.kind()));
            return None;
        }
    };
    let kb = (bytes.len() as u64).div_ceil(1024);
    if kb > KB_MAX {
        sink.add("file", format!("is {kb} KB, at most {KB_MAX}"));
        return None;
    }
    // A byte-order mark, as a spreadsheet writes it, is not a part of the first column's name.
    let body = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let mut records: Vec<csv::StringRecord> = Vec::new();
    for record in csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(body).records() {
        let what = match record {
            Ok(record) => match records.first().map(csv::StringRecord::len).filter(|len| *len != record.len()) {
                None => {
                    records.push(record);
                    continue;
                }
                Some(len) => format!("row {} has {} cells, the header has {len}", records.len(), record.len()),
            },
            Err(e) => e.to_string(),
        };
        sink.add("file", format!("not valid CSV ({what})"));
        return None;
    }
    match records.len().saturating_sub(1) {
        0 => sink.add("file", "has no rows"),
        n if n > ROWS_MAX => sink.add("file", format!("has {n} rows, at most {ROWS_MAX}")),
        _ => return Some(records),
    }
    None
}

/// One cell as a value of the axis.
fn value(cell: &str, kind: AxisKind, field: &str, sink: &mut Sink) -> Option<Value> {
    if cell.is_empty() {
        sink.add(field, "is blank");
        return None;
    }
    if kind == AxisKind::Date {
        return reader::as_date(&Value::from(cell), field, sink).map(Value::from);
    }
    let Some(number) = cell.parse::<f64>().ok().filter(|number| number.is_finite()) else {
        sink.add(field, format!("must be a number, found {cell:?}"));
        return None;
    };
    if kind == AxisKind::Share && !(0.0..=1.0).contains(&number) {
        sink.add(field, format!("must lie from 0 to 1, found {cell}"));
        return None;
    }
    Some(Value::from(number))
}

/// What is wrong with a path that should name a file of the case, or None.
fn not_a_file_of(root: &Path, case: &Case, file: &str) -> Option<String> {
    if file.contains('\\') || !Path::new(file).components().all(|part| matches!(part, Component::Normal(_))) {
        return Some("must be a path inside the case".to_string());
    }
    (!root.join("cases").join(&case.id).join(file).is_file()).then(|| format!("no file {file} in the case"))
}

// ---- what the check asks ----

/// Where the desk of a case does not agree with the case, its chart file or its decisions.
pub fn problems(root: &Path, case: &Case) -> Vec<Problem> {
    let Some(desk) = &case.desk else { return Vec::new() };
    let file = format!("cases/{}/desk.json", case.id);
    let mut problems = rows(root, case, desk).err().unwrap_or_default();
    for (i, point) in desk.points.iter().enumerate() {
        for (j, finding) in point.from.iter().enumerate() {
            if !case.findings.iter().any(|f| f.id == *finding) {
                problems.push(Problem::new(&file, format!("points[{i}].from[{j}]"), format!("{finding} is not a finding of this case")));
            }
        }
        for (j, source) in point.sources.iter().enumerate() {
            if let Some(what) = not_a_file_of(root, case, source) {
                problems.push(Problem::new(&file, format!("points[{i}].sources[{j}]"), what));
            }
        }
        for (j, choice) in point.choices.iter().enumerate() {
            for group in choice.show.iter().flat_map(|(from, to)| [from, to]) {
                if !desk.chart.groups.iter().any(|g| g.id == *group) {
                    let field = format!("points[{i}].choices[{j}].show");
                    problems.push(Problem::new(&file, field, format!("{group:?} is not a group of the chart")));
                }
            }
        }
        if let Some(What::Chose { say, .. }) = standing_on(&case.decisions, &point.id).map(|decision| &decision.what)
            && *say != point.say
            && desk.ko.as_ref().is_none_or(|ko| *say != ko.points[i].say)
        {
            let what = "the question changed after it was decided; give the point a new id";
            problems.push(Problem::new(&file, format!("points[{i}].say"), what));
        }
    }
    problems
}

/// The decisions that stand on a point the desk no longer has. They are kept, so this is no problem.
pub fn notes(repo: &Repo) -> Vec<Note> {
    let left_over = |case: &Case| -> Vec<Note> {
        standing(&case.decisions)
            .into_iter()
            .filter(|decision| !case.desk.iter().flat_map(|desk| &desk.points).any(|point| point.id == decision.point))
            .map(|decision| Note::new(decisions_file(&case.id), &decision.point, "decided, and no longer on the desk"))
            .collect()
    };
    repo.cases.iter().flat_map(left_over).collect()
}

// ---- what stands ----

/// The decisions that stand: the last entry of each point, where that is a choice. Oldest first.
pub fn standing(decisions: &[Decision]) -> Vec<&Decision> {
    let last = |i: usize, decision: &Decision| !decisions[i + 1..].iter().any(|later| later.point == decision.point);
    decisions
        .iter()
        .enumerate()
        .filter(|(i, decision)| decision.what != What::Withdrew && last(*i, decision))
        .map(|(_, decision)| decision)
        .collect()
}

/// The decision that stands on a point, or None when the point is open.
pub fn standing_on<'a>(decisions: &'a [Decision], point: &str) -> Option<&'a Decision> {
    decisions.iter().rev().find(|decision| decision.point == point).filter(|decision| decision.what != What::Withdrew)
}

/// The points of a case that no decision stands on.
pub fn open_points(case: &Case) -> Vec<&Point> {
    let points = case.desk.iter().flat_map(|desk| &desk.points);
    points.filter(|point| standing_on(&case.decisions, &point.id).is_none()).collect()
}

/// The done cases with an open point, the newest first.
fn cases_in_need(repo: &Repo) -> Vec<(&Case, &Desk, usize)> {
    let mut cases: Vec<(&Case, &Desk, usize)> = repo
        .cases
        .iter()
        .filter_map(|case| Some((case, case.desk.as_ref()?, open_points(case).len())))
        .filter(|(_, _, open)| *open > 0)
        .collect();
    cases.sort_by(|(a, ..), (b, ..)| b.id.cmp(&a.id));
    cases
}

// ---- in words ----

/// A value of the chart's upright axis, a share as a percentage.
fn shown(value: f64, kind: Option<AxisKind>) -> String {
    if kind != Some(AxisKind::Share) {
        return value.to_string();
    }
    let percent = format!("{:.2}", value * 100.0);
    format!("{}%", percent.trim_end_matches('0').trim_end_matches('.'))
}

/// What a decision chose, and the line it was saved with.
fn chosen(case: &Case, decision: &Decision) -> String {
    let What::Chose { title, line, .. } = &decision.what else { return String::new() };
    let kind = case.desk.as_ref().map(|desk| desk.chart.y.kind);
    line.map_or(title.clone(), |line| format!("{title}, line {}", shown(line, kind)))
}

/// What the person said, when the decision was made in the conversation.
fn said_in_chat(decision: &Decision) -> Option<String> {
    let words = decision.words.as_deref().filter(|_| decision.via == Via::Chat)?;
    Some(format!("said in chat: \"{}\"", text::one_line(words)))
}

/// What a decision chose, and the person's words for it.
pub fn said(case: &Case, decision: &Decision) -> String {
    let words = said_in_chat(decision).map(|words| format!("; {words}")).unwrap_or_default();
    chosen(case, decision) + &words
}

fn day_of(decision: &Decision) -> &str {
    decision.at.get(..10).unwrap_or(&decision.at)
}

/// The desk of a case in words: what it asks, the choices, and what is decided. The chart is
/// told by its groups alone: its rows may be thousands, and an agent reads this.
pub fn in_words(case: &Case, desk: &Desk, rows: &Rows) -> String {
    let chart = &desk.chart;
    let (open, all, entries) = (open_points(case).len(), desk.points.len(), case.decisions.len());
    let head = format!("{}    {open} open of {all}    entries in decisions.json: {entries}\n", case.id);
    let count = |id: &str| rows.rows.iter().filter(|row| row.get(2).and_then(Value::as_str) == Some(id)).count();
    let groups: Vec<String> = chart.groups.iter().map(|group| format!("{}: {}", group.title, count(&group.id))).collect();
    let mut parts = vec![
        head + &text::wrap(&desk.title, "", ""),
        text::labelled("chart", &format!("{}: {}", chart.file, chart.about)) + &text::labelled("groups", &groups.join("; ")),
    ];
    parts.extend(desk.points.iter().map(|point| point_in_words(case, desk, point)));
    parts.join("\n")
}

fn point_in_words(case: &Case, desk: &Desk, point: &Point) -> String {
    let state = match standing_on(&case.decisions, &point.id) {
        None => "open".to_string(),
        Some(decision) => format!("decided {}: {}", day_of(decision), said(case, decision)),
    };
    let mut out = text::wrap(&state, &format!("{}    ", point.id), "    ");
    out.push_str(&text::wrap(&point.say, "", ""));
    let width = point.choices.iter().map(|choice| choice.id.chars().count()).max().unwrap_or(0);
    let under = " ".repeat(width + 4);
    for choice in &point.choices {
        let remarks: Vec<&str> = [(choice.pick, "the pick"), (choice.takes_line, "saved with the line")]
            .into_iter()
            .filter(|(is, _)| *is)
            .map(|(_, what)| what)
            .collect();
        let remarks = if remarks.is_empty() { String::new() } else { format!(" ({})", remarks.join("; ")) };
        out.push_str(&text::wrap(&format!("{}{remarks}", choice.title), &format!("  {:<width$}  ", choice.id), &under));
        out.push_str(&text::wrap(&choice.why, &under, &under));
    }
    if let Some(line) = point.line {
        let at = |value: f64| shown(value, Some(desk.chart.y.kind));
        out.push_str(&format!("  the line goes from {} to {} and starts at {}\n", at(line.min), at(line.max), at(line.start)));
    }
    let from = format!("from {}; numbers from {}", point.from.join(", "), point.sources.join(", "));
    out + &text::wrap(&from, "  ", "  ")
}

/// The cases that need a person, a line each.
pub fn list_in_words(repo: &Repo) -> String {
    let line = |(case, desk, open): &(&Case, &Desk, usize)| {
        vec![case.id.clone(), format!("{open} open of {}", desk.points.len()), desk.title.clone()]
    };
    let lines: Vec<Vec<String>> = cases_in_need(repo).iter().map(line).collect();
    if lines.is_empty() { "no case needs you\n".to_string() } else { text::columns(&lines, "") }
}

/// What was decided on a case, for `ea show`: also on a point that is no longer on the desk.
/// None when nothing stands.
pub fn decided(case: &Case) -> Option<String> {
    let under = " ".repeat(14);
    let entry = |decision: &Decision| {
        let What::Chose { say, .. } = &decision.what else { return String::new() };
        let mut out = text::wrap(say, &format!("  {}  ", day_of(decision)), &under);
        out.push_str(&text::wrap(&chosen(case, decision), &under, &under));
        out.push_str(&said_in_chat(decision).map(|said| text::wrap(&said, &under, &under)).unwrap_or_default());
        out
    };
    let entries: String = standing(&case.decisions).into_iter().map(entry).collect();
    (!entries.is_empty()).then(|| format!("Decided\n{entries}"))
}

// ---- as data ----

/// The desk of a case as the page takes it: with `desk` null when nothing on the case needs a
/// person. Whether the page can save, what it holds unsaved, and that the books are not the
/// server's own, is the server's to say.
pub fn as_data(id: &str, case: Option<&Case>, rows: Option<Rows>) -> Value {
    let desk = case.and_then(|case| case.desk.as_ref());
    let decisions = case.map_or(&[][..], |case| &case.decisions);
    let open: Vec<&str> = case.map(open_points).unwrap_or_default().into_iter().map(|point| point.id.as_str()).collect();
    let (columns, rows) = rows.map_or((Vec::new(), Vec::new()), |rows| (rows.columns, rows.rows));
    json!({
        "case": id,
        "case_title": case.map(|case| &case.title),
        "read_at": clock::utc_text(clock::now()),
        "seen": decisions.len(),
        "can_save": false,
        "file": decisions_file(id),
        "desk": desk.map(desk_as_data),
        "desk_ko": desk.and_then(|desk| desk.ko.as_deref()).map(desk_as_data),
        "columns": columns,
        "rows": rows,
        "standing": standing(decisions).into_iter().map(entry_of).collect::<Vec<Value>>(),
        "open": open,
        "held": null,
        "root": null,
    })
}

/// The cases that need a person, as the page takes them.
pub fn list_as_data(repo: &Repo) -> Value {
    let entry = |(case, desk, open): &(&Case, &Desk, usize)| {
        let title_ko = desk.ko.as_ref().map(|ko| &ko.title);
        json!({"case": case.id, "title": desk.title, "title_ko": title_ko, "open": open, "points": desk.points.len()})
    };
    json!({
        "read_at": clock::utc_text(clock::now()),
        "can_save": false,
        "cases": cases_in_need(repo).iter().map(entry).collect::<Vec<Value>>(),
        "held": null,
        "root": null,
    })
}

/// An entry of `decisions.json` as the file holds it, without what it leaves out.
fn entry_of(decision: &Decision) -> Value {
    let mut entry = Map::new();
    let mut put = |key: &str, value: Value| entry.insert(key.to_string(), value);
    put("at", json!(decision.at));
    put("point", json!(decision.point));
    match &decision.what {
        What::Withdrew => {
            put("withdrawn", json!(true));
        }
        What::Chose { choice, say, title, line } => {
            put("choice", json!(choice));
            put("say", json!(say));
            put("title", json!(title));
            if let Some(line) = line {
                put("line", json!(line));
            }
        }
    }
    put("via", json!(decision.via.word()));
    if let Some(words) = &decision.words {
        put("words", json!(words));
    }
    Value::Object(entry)
}

/// The text of `decisions.json` with these entries.
pub fn decisions_text(decisions: &[Decision]) -> String {
    let file = json!({"version": 1, "decisions": decisions.iter().map(entry_of).collect::<Vec<Value>>()});
    serde_json::to_string_pretty(&file).unwrap_or_default() + "\n"
}

/// The desk as `desk.json` holds it, in one language and without its version.
fn desk_as_data(desk: &Desk) -> Value {
    let chart = &desk.chart;
    let axis = |axis: &Axis| {
        let mut out = json!({"column": axis.column, "type": axis.kind.word()});
        if let Some(title) = &axis.title {
            out["title"] = json!(title);
        }
        out
    };
    let groups: Vec<Value> = chart.groups.iter().map(|g| json!({"id": g.id, "title": g.title, "mark": g.mark})).collect();
    let facts: Vec<Value> = chart.facts.iter().map(|fact| json!({"column": fact.column, "title": fact.title})).collect();
    json!({
        "title": desk.title,
        "chart": {
            "file": chart.file, "about": chart.about, "x": axis(&chart.x), "y": axis(&chart.y),
            "group": {"column": chart.group_column, "values": groups}, "facts": facts,
        },
        "points": desk.points.iter().map(point_as_data).collect::<Vec<Value>>(),
    })
}

fn point_as_data(point: &Point) -> Value {
    let choice = |choice: &Choice| {
        let mut out = json!({"id": choice.id, "title": choice.title, "why": choice.why});
        if choice.pick {
            out["pick"] = json!(true);
        }
        if choice.takes_line {
            out["takes_line"] = json!(true);
        }
        if !choice.show.is_empty() {
            out["show"] = Value::Object(choice.show.iter().map(|(from, to)| (from.clone(), json!(to))).collect());
        }
        out
    };
    let mut out = json!({"id": point.id, "from": point.from, "sources": point.sources, "say": point.say});
    if let Some(line) = point.line {
        out["line"] = json!({"start": line.start, "min": line.min, "max": line.max});
    }
    out["choices"] = point.choices.iter().map(choice).collect();
    out
}
