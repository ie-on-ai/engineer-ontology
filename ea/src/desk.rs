//! The desk of a closed case: the rows of its chart, whether it agrees with its case, and who
//! has decided each of its points: the person, the agent, or nobody yet.
//!
//! The chart file is opened here and not in `load`, so only `ea check` and the desk itself read it.

use crate::load::desk::decisions_file;
use crate::model::{Axis, AxisKind, Case, Choice, Decision, Desk, Point, Repo, Via, What};
use crate::problem::Problem;
use crate::reader::{self, Sink};
use crate::{clock, text};
use frame::problem::Note;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Component, Path};

const ROWS_MAX: usize = 2000;
const KB_MAX: u64 = 200;
/// A picture is carried whole in the page's data, as text a third longer than the file.
const PICTURE_KB_MAX: usize = 170;
/// T3 Code gives a page nothing of a result over 256 KB. The rest is room for what goes beside
/// the page's data: the words for the agent, and the choices held but not saved.
const PAGE_KB_MAX: usize = 240;
const PNG_BEGINS: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The chart's rows as its file has them, one value for each column.
pub struct Rows {
    /// x, y, the group, then each fact.
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    /// Each picture of the desk's points, by its file, as a `data:` address.
    pub pictures: BTreeMap<String, String>,
}

// ---- the chart file ----

/// The rows of the chart, with its numbers as numbers and the rest as text, and the points'
/// pictures; or every problem of those files, and of the desk's words about them.
pub fn rows(root: &Path, case: &Case, desk: &Desk) -> Result<Rows, Vec<Problem>> {
    let mut problems = Vec::new();
    let read = read_rows(root, case, desk, &mut problems);
    let pictures = pictures(root, case, desk, &mut problems);
    match read {
        Some(rows) if problems.is_empty() => Ok(Rows { pictures, ..rows }),
        _ => Err(problems),
    }
}

/// Each point's picture as a `data:` address, by its file.
fn pictures(root: &Path, case: &Case, desk: &Desk, problems: &mut Vec<Problem>) -> BTreeMap<String, String> {
    let desk_file = format!("cases/{}/desk.json", case.id);
    let mut out = BTreeMap::new();
    for (i, point) in desk.points.iter().enumerate() {
        let Some(picture) = &point.picture else { continue };
        let field = format!("points[{i}].picture.file");
        let file = &picture.file;
        if let Some(what) = not_a_file_of(root, &case.id, file) {
            problems.push(Problem::new(&desk_file, field, what));
            continue;
        }
        let bytes = match std::fs::read(root.join("cases").join(&case.id).join(file)) {
            Ok(bytes) => bytes,
            Err(e) => {
                problems.push(Problem::new(&desk_file, field, format!("{file} does not read: {e}")));
                continue;
            }
        };
        let kb = bytes.len().div_ceil(1024);
        if !bytes.starts_with(PNG_BEGINS) {
            problems.push(Problem::new(&desk_file, field, format!("{file} is not a PNG file")));
        } else if kb > PICTURE_KB_MAX {
            let what = format!("{file} is {kb} KB, and a picture is at most {PICTURE_KB_MAX} KB");
            problems.push(Problem::new(&desk_file, field, what));
        } else {
            out.insert(file.clone(), format!("data:image/png;base64,{}", base64(&bytes)));
        }
    }
    out
}

/// The bytes in base64, as a `data:` address writes them.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let n = three.iter().enumerate().fold(0u32, |n, (i, &byte)| n | u32::from(byte) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= three.len() { char::from(LETTERS[(n >> (18 - 6 * i) & 63) as usize]) } else { '=' });
        }
    }
    out
}

fn read_rows(root: &Path, case: &Case, desk: &Desk, problems: &mut Vec<Problem>) -> Option<Rows> {
    let chart = &desk.chart;
    let desk_file = format!("cases/{}/desk.json", case.id);
    if let Some(what) = not_a_file_of(root, &case.id, &chart.file) {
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
    Some(Rows { columns: wanted.into_iter().map(|(_, column)| column.to_string()).collect(), rows, pictures: BTreeMap::new() })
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
pub fn not_a_file_of(root: &Path, case: &str, file: &str) -> Option<String> {
    if file.contains('\\') || !Path::new(file).components().all(|part| matches!(part, Component::Normal(_))) {
        return Some("must be a path inside the case".to_string());
    }
    (!root.join("cases").join(case).join(file).is_file()).then(|| format!("no file {file} in the case"))
}

// ---- what the check asks ----

/// The day an id begins with, written `YYYY-MM-DD`, when it begins with one: the whole id, or
/// the day and then `-`.
pub fn day_of_id(id: &str) -> Option<&str> {
    let day = id.get(..10)?;
    let rest = &id[10..];
    (reader::is_date(day) && (rest.is_empty() || rest.starts_with('-'))).then_some(day)
}

/// The problem of a done case that began on or after `desk_from` and has no `desk.json`. A
/// `desk.json` that is there and does not read has its own problem, and gets no second one here.
pub fn missing(root: &Path, case: &Case, desk_from: &str) -> Option<Problem> {
    let file = format!("cases/{}/desk.json", case.id);
    let due = day_of_id(&case.id).is_some_and(|day| day >= desk_from);
    (due && !root.join(&file).is_file())
        .then(|| Problem::new(&file, "file", format!("a case closed from {desk_from} on has a desk: write desk.json")))
}

/// Where the desk of a case does not agree with the case, its chart file or its decisions.
pub fn problems(root: &Path, case: &Case) -> Vec<Problem> {
    let Some(desk) = &case.desk else { return Vec::new() };
    let file = format!("cases/{}/desk.json", case.id);
    let mut problems = match rows(root, case, desk) {
        Ok(rows) => {
            let kb = as_data(&case.id, Some(case), Some(rows)).to_string().len().div_ceil(1024);
            let what = || format!("is {kb} KB with its rows and pictures, and a chat may drop one over {PAGE_KB_MAX} KB");
            (kb > PAGE_KB_MAX).then(|| Problem::new(&file, "page", what())).into_iter().collect()
        }
        Err(problems) => problems,
    };
    for (i, point) in desk.points.iter().enumerate() {
        for (j, finding) in point.from.iter().enumerate() {
            if !case.findings.iter().any(|f| f.id == *finding) {
                problems.push(Problem::new(&file, format!("points[{i}].from[{j}]"), format!("{finding} is not a finding of this case")));
            }
        }
        for (j, source) in point.sources.iter().enumerate() {
            if let Some(what) = not_a_file_of(root, &case.id, source) {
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

/// Who has decided a point, as things stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Nobody: it has no pick, and only the person can answer it.
    Asks,
    /// The agent, by its pick. The person may overrule it.
    Agents,
    /// The person, by a decision that stands.
    Yours,
}

impl Kind {
    const ALL: [Kind; 3] = [Kind::Asks, Kind::Agents, Kind::Yours];

    fn word(self) -> &'static str {
        match self {
            Kind::Asks => "asks",
            Kind::Agents => "agents",
            Kind::Yours => "yours",
        }
    }

    fn heading(self) -> &'static str {
        match self {
            Kind::Asks => "only you can answer",
            Kind::Agents => "decided by the agent",
            Kind::Yours => "decided by you",
        }
    }
}

fn pick_of(point: &Point) -> Option<&Choice> {
    point.choices.iter().find(|choice| choice.pick)
}

pub fn kind_of(case: &Case, point: &Point) -> Kind {
    match (standing_on(&case.decisions, &point.id), pick_of(point)) {
        (Some(_), _) => Kind::Yours,
        (None, Some(_)) => Kind::Agents,
        (None, None) => Kind::Asks,
    }
}

/// The points of a case of one kind, in the desk's order.
fn points_of(case: &Case, kind: Kind) -> Vec<&Point> {
    case.desk.iter().flat_map(|desk| &desk.points).filter(|point| kind_of(case, point) == kind).collect()
}

/// The done cases with a desk, the newest first.
fn cases_with_a_desk(repo: &Repo) -> Vec<(&Case, &Desk)> {
    let mut cases: Vec<(&Case, &Desk)> = repo.cases.iter().filter_map(|case| Some((case, case.desk.as_ref()?))).collect();
    cases.sort_by(|(a, _), (b, _)| b.id.cmp(&a.id));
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

/// What the agent decided on a point, and where it put the line.
fn picked(desk: &Desk, point: &Point) -> Option<String> {
    let pick = pick_of(point)?;
    let line = point.line.filter(|_| pick.takes_line).map(|line| shown(line.start, Some(desk.chart.y.kind)));
    Some(line.map_or(pick.title.clone(), |line| format!("{}, line {line}", pick.title)))
}

/// How many points of a case are of each kind.
fn counts(case: &Case) -> String {
    let count = |kind: Kind| format!("{}: {}", kind.heading(), points_of(case, kind).len());
    Kind::ALL.map(count).join(", ")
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
    let head = format!("{}    {}    entries in decisions.json: {}\n", case.id, counts(case), case.decisions.len());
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
        Some(decision) => format!("{} {}: {}", Kind::Yours.heading(), day_of(decision), said(case, decision)),
        None => match picked(desk, point) {
            Some(picked) => format!("{}: {picked}", Kind::Agents.heading()),
            None => Kind::Asks.heading().to_string(),
        },
    };
    let mut out = text::wrap(&state, &format!("{}    ", point.id), "    ");
    out.push_str(&text::wrap(&point.say, "", ""));
    if let Some(needs) = &point.needs {
        out.push_str(&text::wrap(&format!("needs: {needs}"), "  ", "  "));
    }
    let width = point.choices.iter().map(|choice| choice.id.chars().count()).max().unwrap_or(0);
    let under = " ".repeat(width + 4);
    for choice in &point.choices {
        let remarks: Vec<&str> = [(choice.pick, "the agent's pick"), (choice.takes_line, "saved with the line")]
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
    if let Some(picture) = &point.picture {
        out.push_str(&text::wrap(&format!("picture: {}: {}", picture.file, picture.about), "  ", "  "));
    }
    let from = format!("from {}; numbers from {}", point.from.join(", "), point.sources.join(", "));
    out + &text::wrap(&from, "  ", "  ")
}

/// Every point of every desk, a line each, under who has decided it.
pub fn list_in_words(repo: &Repo) -> String {
    let cases = cases_with_a_desk(repo);
    if cases.is_empty() {
        return "no case has a desk\n".to_string();
    }
    let line = |case: &Case, desk: &Desk, point: &Point| {
        let what = match standing_on(&case.decisions, &point.id) {
            Some(decision) => format!("{}, on {}", chosen(case, decision), day_of(decision)),
            None => picked(desk, point).unwrap_or_else(|| point.say.clone()),
        };
        vec![case.id.clone(), point.id.clone(), what]
    };
    let group = |kind: Kind| {
        let lines: Vec<Vec<String>> =
            cases.iter().flat_map(|(case, desk)| points_of(case, kind).into_iter().map(|point| line(case, desk, point))).collect();
        format!("{}: {}\n{}", kind.heading(), lines.len(), text::columns(&lines, "  "))
    };
    Kind::ALL.map(group).concat()
}

/// What was decided on a case, for `ea show`: by the agent and not overruled, and by the person,
/// also on a point that is no longer on the desk. None when nothing is decided.
pub fn decided(case: &Case) -> Option<String> {
    let under = " ".repeat(14);
    let entry = |decision: &Decision| {
        let What::Chose { say, .. } = &decision.what else { return String::new() };
        let mut out = text::wrap(say, &format!("  {}  ", day_of(decision)), &under);
        out.push_str(&text::wrap(&chosen(case, decision), &under, &under));
        out.push_str(&said_in_chat(decision).map(|said| text::wrap(&said, &under, &under)).unwrap_or_default());
        out
    };
    let agents = |point: &Point| {
        let picked = case.desk.as_ref().and_then(|desk| picked(desk, point)).unwrap_or_default();
        text::wrap(&point.say, "  the agent   ", &under) + &text::wrap(&picked, &under, &under)
    };
    let entries: String =
        points_of(case, Kind::Agents).into_iter().map(agents).chain(standing(&case.decisions).into_iter().map(entry)).collect();
    (!entries.is_empty()).then(|| format!("Decided\n{entries}"))
}

// ---- as data ----

/// The desk of a case as the page takes it: with `desk` null when nothing on the case needs a
/// person. Whether the page can save, what it holds unsaved, and that the books are not the
/// server's own, is the server's to say.
pub fn as_data(id: &str, case: Option<&Case>, rows: Option<Rows>) -> Value {
    let desk = case.and_then(|case| case.desk.as_ref());
    let decisions = case.map_or(&[][..], |case| &case.decisions);
    let ids = |kind: Kind| -> Vec<&str> {
        case.map(|case| points_of(case, kind)).unwrap_or_default().into_iter().map(|point| point.id.as_str()).collect()
    };
    let (asks, agents) = (ids(Kind::Asks), ids(Kind::Agents));
    let open = [asks.clone(), agents.clone()].concat();
    let (columns, rows, pictures) = rows.map_or_else(Default::default, |rows| (rows.columns, rows.rows, rows.pictures));
    json!({
        "case": id,
        "case_title": case.map(|case| &case.title),
        "read_at": clock::utc_text(clock::now()),
        "seen": decisions.len(),
        "can_save": false,
        "file": decisions_file(id),
        "desk": desk.map(desk_as_data),
        "desk_ko": desk.and_then(|desk| desk.ko.as_deref()).map(desk_as_data),
        "pictures": pictures,
        "columns": columns,
        "rows": rows,
        "standing": standing(decisions).into_iter().map(entry_of).collect::<Vec<Value>>(),
        "asks": asks,
        "agents": agents,
        "open": open,
        "held": null,
        "root": null,
    })
}

/// Every case with a desk, as the page's list takes it: each point with who has decided it and
/// what stands on it, in words that read without the case.
pub fn list_as_data(repo: &Repo) -> Value {
    let entry = |(case, desk): &(&Case, &Desk)| {
        let points: Vec<Value> = desk.points.iter().enumerate().map(|(i, point)| point_in_the_list(case, desk, i, point)).collect();
        let title_ko = desk.ko.as_ref().map(|ko| &ko.title);
        json!({"case": case.id, "title": desk.title, "title_ko": title_ko, "seen": case.decisions.len(), "points": points})
    };
    json!({
        "read_at": clock::utc_text(clock::now()),
        "can_save": false,
        "cases": cases_with_a_desk(repo).iter().map(entry).collect::<Vec<Value>>(),
        "held": null,
        "root": null,
    })
}

/// One point of the list: its kind, the question, and the choice that stands with its reason.
/// `picked` is the agent's pick where the person chose another. `ko` has the words in Korean.
fn point_in_the_list(case: &Case, desk: &Desk, i: usize, point: &Point) -> Value {
    let stands = standing_on(&case.decisions, &point.id);
    let chose = stands.and_then(|decision| match &decision.what {
        What::Chose { choice, title, line, .. } => Some((choice, title, line)),
        What::Withdrew => None,
    });
    // The words of one language: the question, what stands, its reason, and the agent's pick.
    let words = |point: &Point, out: &mut Map<String, Value>| {
        out.insert("say".to_string(), json!(point.say));
        if let Some(needs) = &point.needs {
            out.insert("needs".to_string(), json!(needs));
        }
        let pick = pick_of(point);
        let standing = match chose {
            Some((id, title, _)) => Some((point.choices.iter().find(|choice| choice.id == *id), Some(title))),
            None => pick.map(|pick| (Some(pick), None)),
        };
        if let Some((choice, saved)) = standing {
            // A decision reads as the desk has it now, while the desk still has its choice.
            let same = desk.points[i].choices.iter().chain(desk.ko.iter().flat_map(|ko| &ko.points[i].choices));
            let known = saved.is_none_or(|saved| same.clone().any(|choice| choice.title == *saved));
            let title = choice.filter(|_| known).map(|choice| &choice.title).or(saved);
            out.insert("title".to_string(), json!(title));
            if let Some(choice) = choice.filter(|_| known) {
                out.insert("why".to_string(), json!(choice.why));
            }
        }
        if let (Some((id, ..)), Some(pick)) = (chose, pick)
            && *id != pick.id
        {
            out.insert("picked".to_string(), json!(pick.title));
        }
    };
    let mut out = Map::new();
    out.insert("id".to_string(), json!(point.id));
    out.insert("kind".to_string(), json!(kind_of(case, point).word()));
    words(point, &mut out);
    let line = match chose {
        Some((.., line)) => *line,
        None => point.line.filter(|_| pick_of(point).is_some_and(|pick| pick.takes_line)).map(|line| line.start),
    };
    if let Some(line) = line {
        out.insert("line".to_string(), json!(line));
        out.insert("line_shown".to_string(), json!(shown(line, Some(desk.chart.y.kind))));
    }
    if let Some(decision) = stands {
        out.insert("at".to_string(), json!(decision.at));
    }
    if let Some(ko) = &desk.ko {
        let mut korean = Map::new();
        words(&ko.points[i], &mut korean);
        out.insert("ko".to_string(), Value::Object(korean));
    }
    Value::Object(out)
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
    if let Some(needs) = &point.needs {
        out["needs"] = json!(needs);
    }
    if let Some(line) = point.line {
        out["line"] = json!({"start": line.start, "min": line.min, "max": line.max});
    }
    out["choices"] = point.choices.iter().map(choice).collect();
    if let Some(picture) = &point.picture {
        out["picture"] = json!({"file": picture.file, "about": picture.about});
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{base64, day_of_id};

    #[test]
    fn base64_pads_as_a_data_address_does() {
        let cases = [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("\u{ff}\u{fe}", "w7/Dvg==")];
        for (given, wanted) in cases {
            assert_eq!(base64(given.as_bytes()), wanted, "{given:?}");
        }
        assert_eq!(base64(&[0xff, 0xff, 0xfe]), "///+");
    }

    #[test]
    fn day_of_id_is_the_day_an_id_begins_with() {
        assert_eq!(day_of_id("2026-01-12-press-drift"), Some("2026-01-12"));
        assert_eq!(day_of_id("2026-01-12"), Some("2026-01-12"));
        assert_eq!(day_of_id("press-drift"), None);
        assert_eq!(day_of_id("2026-13-01-x"), None);
        assert_eq!(day_of_id("2026-01-12x"), None);
        assert_eq!(day_of_id("2026-01-1é"), None);
    }
}
