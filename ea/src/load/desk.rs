//! `cases/<id>/desk.json` and `cases/<id>/decisions.json` of the done cases, both optional: what
//! on a closed case needs a person, and what the person decided. Those of an unfinished case are
//! not opened.
//!
//! Read here: the form of both files. Whether a desk agrees with its case and its chart file is
//! for the cross-checks, and the chart file itself is opened only by who needs its rows.

use crate::clock;
use crate::model::{Axis, AxisKind, Chart, Choice, Decision, Desk, DeskGroup, Fact, Line, Picture, Point, Repo, Via, What};
use crate::problem::Problem;
use crate::reader::{self, Object, Sink, at};
use serde_json::Value;
use std::path::Path;

pub const MARKS: [(&str, &str); 4] = [("dot", "dot"), ("diamond", "diamond"), ("ring", "ring"), ("faint", "faint")];
const X_KINDS: [(&str, AxisKind); 2] = [("date", AxisKind::Date), ("number", AxisKind::Number)];
const Y_KINDS: [(&str, AxisKind); 2] = [("number", AxisKind::Number), ("share", AxisKind::Share)];
const VIA: [(&str, Via); 2] = [("screen", Via::Screen), ("chat", Via::Chat)];

pub fn load(root: &Path, repo: &mut Repo, problems: &mut Vec<Problem>) {
    for case in &mut repo.cases {
        let rel = format!("cases/{}/desk.json", case.id);
        if root.join(&rel).is_file() {
            case.desk = read_desk(root, &rel, problems);
        }
        case.decisions = read_decisions(root, &case.id, problems).unwrap_or_default();
    }
}

fn read_desk(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Desk> {
    let top = reader::read_object(root, rel, problems)?;
    let mut sink = Sink::new(rel, problems);
    let sink = &mut sink;
    reader::no_other_fields(&top, &["version", "title", "ko", "chart", "points"], "", sink);
    version_is_1(&top, sink);
    let title = reader::text_not_blank(&top, "title", "", sink);
    let chart = reader::present(&top, "chart", "", sink).and_then(|v| read_chart(reader::as_object(v, "chart", sink)?, sink));
    let points = reader::entries(&top, "points", "", sink, read_point);
    if let Some(points) = &points {
        holds(points.len(), (1, 3), "points", "points", sink);
        each_once(points.iter().map(|p| p.id.as_str()), "points", "id", sink);
        asked_once(points, "say", sink);
    }
    if sink.added() > 0 {
        return None;
    }
    let mut desk = Desk { title: title?, chart: chart?, points: points?, ko: None };
    desk.ko = read_korean(&top, &desk, sink).map(Box::new);
    (sink.added() == 0).then_some(desk)
}

/// One problem for each question that an earlier point already asks.
fn asked_once(points: &[Point], key: &str, sink: &mut Sink) {
    for (i, point) in points.iter().enumerate() {
        if points[..i].iter().any(|before| before.say == point.say) {
            sink.add(format!("points[{i}].{key}"), "the question is asked twice");
        }
    }
}

// ---- the desk in Korean ----

/// The words of one thing on the desk: the key of each, and where it is kept.
type Words<'a> = Vec<(&'static str, &'a mut String)>;

/// The desk with its words in Korean: each thing with words for a person may have them again
/// under `ko`. The page is in one language, so one `ko` asks for all of them.
fn read_korean(top: &Object, english: &Desk, sink: &mut Sink) -> Option<Desk> {
    let mut desk = english.clone();
    let chart = &top["chart"];
    let mut places: Vec<(String, &Value, Words)> = vec![("chart".to_string(), chart, vec![("about", &mut desk.chart.about)])];
    for (key, axis) in [("x", &mut desk.chart.x), ("y", &mut desk.chart.y)] {
        places.push((format!("chart.{key}"), &chart[key], axis.title.iter_mut().map(|title| ("title", title)).collect()));
    }
    for (i, group) in desk.chart.groups.iter_mut().enumerate() {
        places.push((format!("chart.group.values[{i}]"), &chart["group"]["values"][i], vec![("title", &mut group.title)]));
    }
    for (i, fact) in desk.chart.facts.iter_mut().enumerate() {
        places.push((format!("chart.facts[{i}]"), &chart["facts"][i], vec![("title", &mut fact.title)]));
    }
    for (i, point) in desk.points.iter_mut().enumerate() {
        let (here, value) = (format!("points[{i}]"), &top["points"][i]);
        for (j, choice) in point.choices.iter_mut().enumerate() {
            let words = vec![("title", &mut choice.title), ("why", &mut choice.why)];
            places.push((format!("{here}.choices[{j}]"), &value["choices"][j], words));
        }
        if let Some(picture) = &mut point.picture {
            places.push((format!("{here}.picture"), &value["picture"], vec![("about", &mut picture.about)]));
        }
        let mut words = vec![("say", &mut point.say)];
        words.extend(point.needs.iter_mut().map(|needs| ("needs", needs)));
        places.push((here, value, words));
    }
    if !top.contains_key("ko") && places.iter().all(|(_, value, _)| value.get("ko").is_none()) {
        return None;
    }
    let before = sink.added();
    korean_of(top.get("ko"), "ko", vec![("title", &mut desk.title)], sink);
    for (here, value, words) in places {
        korean_of(value.get("ko"), &at(&here, "ko"), words, sink);
    }
    if sink.added() > before {
        return None;
    }
    // The page names a question and an answer by their words, so these must differ.
    asked_once(&desk.points, "ko.say", sink);
    for (i, point) in desk.points.iter().enumerate() {
        if english.points.iter().any(|other| other.say == point.say) {
            sink.add(format!("points[{i}].ko.say"), "reads as a question in English does");
        }
    }
    for (i, point) in desk.points.iter().enumerate() {
        each_once(point.choices.iter().map(|c| c.title.as_str()), &format!("points[{i}].choices"), "ko.title", sink);
    }
    Some(desk)
}

/// Puts the Korean under `ko` in place of each of `words`.
fn korean_of(ko: Option<&Value>, here: &str, words: Words, sink: &mut Sink) {
    let Some(ko) = ko else {
        if !words.is_empty() {
            sink.add(here, "missing: the desk has Korean elsewhere, and needs it everywhere");
        }
        return;
    };
    let Some(map) = reader::as_object(ko, here, sink) else { return };
    if words.is_empty() {
        sink.add(here, "there is no title to give in Korean");
        return;
    }
    let known: Vec<&str> = words.iter().map(|(key, _)| *key).collect();
    reader::no_other_fields(map, &known, here, sink);
    for (key, word) in words {
        if let Some(korean) = reader::text_not_blank(map, key, here, sink) {
            *word = korean;
        }
    }
}

fn read_chart(map: &Object, sink: &mut Sink) -> Option<Chart> {
    reader::no_other_fields(map, &["file", "about", "ko", "x", "y", "group", "facts"], "chart", sink);
    let file = reader::text_not_blank(map, "file", "chart", sink);
    let about = reader::text_not_blank(map, "about", "chart", sink);
    let x = read_axis(map, "x", &X_KINDS, sink);
    let y = read_axis(map, "y", &Y_KINDS, sink);
    let group = reader::present(map, "group", "chart", sink).and_then(|v| reader::as_object(v, "chart.group", sink));
    let group = group.and_then(|group| {
        reader::no_other_fields(group, &["column", "values"], "chart.group", sink);
        let column = reader::text_not_blank(group, "column", "chart.group", sink);
        let values = reader::entries(group, "values", "chart.group", sink, |entry, here, sink| {
            reader::no_other_fields(entry, &["id", "title", "ko", "mark"], here, sink);
            let id = reader::text_not_blank(entry, "id", here, sink);
            let title = reader::text_not_blank(entry, "title", here, sink);
            let mark = reader::word(entry, "mark", here, &MARKS, sink);
            Some(DeskGroup { id: id?, title: title?, mark: mark?.to_string() })
        });
        if let Some(values) = &values {
            holds(values.len(), (1, 4), "groups", "chart.group.values", sink);
            each_once(values.iter().map(|g| g.id.as_str()), "chart.group.values", "id", sink);
            each_once(values.iter().map(|g| g.mark.as_str()), "chart.group.values", "mark", sink);
        }
        Some((column?, values?))
    });
    let facts = match map.get("facts") {
        None => Some(Vec::new()),
        Some(value) => reader::as_list(value, "chart.facts", sink).and_then(|items| {
            reader::objects(items, "chart.facts", sink, |entry, here, sink| {
                reader::no_other_fields(entry, &["column", "title", "ko"], here, sink);
                let column = reader::text_not_blank(entry, "column", here, sink);
                let title = reader::text_not_blank(entry, "title", here, sink);
                Some(Fact { column: column?, title: title? })
            })
        }),
    };
    let (group_column, groups) = group?;
    Some(Chart { file: file?, about: about?, x: x?, y: y?, group_column, groups, facts: facts? })
}

fn read_axis(chart: &Object, key: &str, kinds: &[(&str, AxisKind)], sink: &mut Sink) -> Option<Axis> {
    let here = at("chart", key);
    let map = reader::as_object(reader::present(chart, key, "chart", sink)?, &here, sink)?;
    reader::no_other_fields(map, &["column", "type", "title", "ko"], &here, sink);
    let column = reader::text_not_blank(map, "column", &here, sink);
    let kind = reader::word(map, "type", &here, kinds, sink);
    let title = match map.get("title") {
        None => Some(None),
        Some(value) => reader::as_text_not_blank(value, &at(&here, "title"), sink).map(Some),
    };
    Some(Axis { column: column?, kind: kind?, title: title? })
}

fn read_point(map: &Object, here: &str, sink: &mut Sink) -> Option<Point> {
    reader::no_other_fields(map, &["id", "from", "sources", "say", "needs", "ko", "line", "choices", "picture"], here, sink);
    let id = reader::text_not_blank(map, "id", here, sink);
    let from = names(map, "from", here, sink);
    let sources = names(map, "sources", here, sink);
    let say = reader::text_not_blank(map, "say", here, sink);
    let line = match map.get("line") {
        None => Some(None),
        Some(value) => read_line(value, &at(here, "line"), sink).map(Some),
    };
    let needs = match map.get("needs") {
        None => Some(None),
        Some(value) => reader::as_text_not_blank(value, &at(here, "needs"), sink).map(Some),
    };
    let picture = match map.get("picture") {
        None => Some(None),
        Some(value) => read_picture(value, &at(here, "picture"), sink).map(Some),
    };
    let choices = reader::entries(map, "choices", here, sink, read_choice);
    if let Some(choices) = &choices {
        let list = at(here, "choices");
        holds(choices.len(), (2, 4), "choices", &list, sink);
        each_once(choices.iter().map(|c| c.id.as_str()), &list, "id", sink);
        each_once(choices.iter().map(|c| c.title.as_str()), &list, "title", sink);
        let picks = choices.iter().filter(|c| c.pick).count();
        if picks > 1 {
            sink.add(&list, format!("at most one pick, found {picks}"));
        }
        // With too few choices left, the missing pick is the same mistake.
        match (picks, map.contains_key("needs")) {
            (0, false) if choices.len() >= 2 => {
                sink.add(at(here, "needs"), "missing: a point with no pick says what the person has and the data has not");
            }
            (1.., true) => sink.add(at(here, "needs"), "a point with a pick is the agent's decision, and needs nothing from a person"),
            _ => {}
        }
        if map.contains_key("line") {
            if !choices.iter().any(|c| c.takes_line) {
                sink.add(at(here, "line"), "no choice takes it");
            }
        } else {
            for (i, _) in choices.iter().enumerate().filter(|(_, c)| c.takes_line) {
                sink.add(format!("{list}[{i}].takes_line"), "the point has no line");
            }
        }
    }
    Some(Point { id: id?, from: from?, sources: sources?, say: say?, needs: needs?, line: line?, choices: choices?, picture: picture? })
}

fn read_picture(value: &Value, here: &str, sink: &mut Sink) -> Option<Picture> {
    let map = reader::as_object(value, here, sink)?;
    reader::no_other_fields(map, &["file", "about", "ko"], here, sink);
    let file = reader::text_not_blank(map, "file", here, sink);
    let about = reader::text_not_blank(map, "about", here, sink);
    Some(Picture { file: file?, about: about? })
}

fn read_choice(map: &Object, here: &str, sink: &mut Sink) -> Option<Choice> {
    reader::no_other_fields(map, &["id", "title", "why", "ko", "pick", "takes_line", "show"], here, sink);
    let id = reader::text_not_blank(map, "id", here, sink);
    let title = reader::text_not_blank(map, "title", here, sink);
    let why = reader::text_not_blank(map, "why", here, sink);
    let mut flag = |key: &str| map.get(key).map_or(Some(false), |v| reader::as_true_or_false(v, &at(here, key), sink));
    let (pick, takes_line) = (flag("pick"), flag("takes_line"));
    let show = map.get("show").map_or(Some(Vec::new()), |v| reader::as_object_of_text(v, &at(here, "show"), sink));
    Some(Choice { id: id?, title: title?, why: why?, pick: pick?, takes_line: takes_line?, show: show? })
}

fn read_line(value: &Value, here: &str, sink: &mut Sink) -> Option<Line> {
    let map = reader::as_object(value, here, sink)?;
    reader::no_other_fields(map, &["start", "min", "max"], here, sink);
    let mut number = |key: &str| as_number(reader::present(map, key, here, sink)?, &at(here, key), sink);
    let (start, min, max) = (number("start"), number("min"), number("max"));
    let line = Line { start: start?, min: min?, max: max? };
    if line.min >= line.max {
        sink.add(here, "min must be less than max");
    } else if !(line.min..=line.max).contains(&line.start) {
        sink.add(here, "start must lie from min to max");
    }
    Some(line)
}

fn as_number(value: &Value, field: &str, sink: &mut Sink) -> Option<f64> {
    let number = value.as_f64();
    if number.is_none() {
        sink.add(field, format!("must be a number, found {}", reader::shown(value)));
    }
    number
}

/// The entries of a case's `decisions.json`, oldest first. A file that is not there gives none;
/// one that does not read gives its problems and None.
pub fn read_decisions(root: &Path, id: &str, problems: &mut Vec<Problem>) -> Option<Vec<Decision>> {
    let rel = decisions_file(id);
    if !root.join(&rel).is_file() {
        return Some(Vec::new());
    }
    let top = reader::read_object(root, &rel, problems)?;
    let mut sink = Sink::new(&rel, problems);
    let sink = &mut sink;
    reader::no_other_fields(&top, &["version", "decisions"], "", sink);
    version_is_1(&top, sink);
    let mut last = 0;
    let decisions = reader::entries(&top, "decisions", "", sink, |entry, here, sink| read_decision(entry, here, &mut last, sink));
    if sink.added() > 0 { None } else { decisions }
}

/// The path of a case's `decisions.json` from the root.
pub fn decisions_file(id: &str) -> String {
    format!("cases/{id}/decisions.json")
}

fn read_decision(map: &Object, here: &str, last: &mut u64, sink: &mut Sink) -> Option<Decision> {
    const FIELDS: [&str; 9] = ["at", "point", "choice", "say", "title", "line", "withdrawn", "via", "words"];
    reader::no_other_fields(map, &FIELDS, here, sink);
    let time = reader::text(map, "at", here, sink).and_then(|text| {
        let secs = clock::secs_of(&text);
        match secs {
            None => sink.add(at(here, "at"), format!("must be a time like 2026-12-17T09:30:00Z, found {text:?}")),
            Some(secs) if secs < *last => sink.add(at(here, "at"), "is earlier than the entry before it"),
            Some(secs) => *last = secs,
        }
        secs.map(|_| text)
    });
    let point = reader::text_not_blank(map, "point", here, sink);
    let via = reader::word(map, "via", here, &VIA, sink);
    let words = match map.get("words") {
        None => {
            if via == Some(Via::Chat) {
                sink.add(at(here, "words"), "missing, needed when via is chat");
            }
            Some(None)
        }
        Some(value) => reader::as_text_not_blank(value, &at(here, "words"), sink).map(Some),
    };
    let withdrawn = map.get("withdrawn").map_or(Some(false), |v| reader::as_true_or_false(v, &at(here, "withdrawn"), sink));
    let what = if withdrawn == Some(true) {
        if ["choice", "say", "title", "line"].iter().any(|key| map.contains_key(*key)) {
            sink.add(here, "withdraws and chooses at once");
        }
        Some(What::Withdrew)
    } else {
        let choice = reader::text_not_blank(map, "choice", here, sink);
        let say = reader::text_not_blank(map, "say", here, sink);
        let title = reader::text_not_blank(map, "title", here, sink);
        let line = map.get("line").map_or(Some(None), |v| as_number(v, &at(here, "line"), sink).map(Some));
        choice.zip(say).zip(title).zip(line).map(|(((choice, say), title), line)| What::Chose { choice, say, title, line })
    };
    Some(Decision { at: time?, point: point?, via: via?, words: words?, what: what? })
}

// ---- helpers ----

fn version_is_1(top: &Object, sink: &mut Sink) {
    if let Some(version) = reader::present(top, "version", "", sink)
        && version.as_u64() != Some(1)
    {
        sink.add("version", format!("must be 1, found {}", reader::shown(version)));
    }
}

/// A list of names, at least one.
fn names(map: &Object, key: &str, here: &str, sink: &mut Sink) -> Option<Vec<String>> {
    let items = reader::list(map, key, here, sink)?;
    if items.is_empty() {
        sink.add(at(here, key), "is empty");
    }
    reader::each(items, &at(here, key), sink, reader::as_text_not_blank)
}

fn holds(found: usize, (low, high): (usize, usize), what: &str, field: &str, sink: &mut Sink) {
    if !(low..=high).contains(&found) {
        sink.add(field, format!("must hold {low} to {high} {what}, found {found}"));
    }
}

/// One problem for each value that an earlier entry of the list already has.
fn each_once<'a>(values: impl Iterator<Item = &'a str>, list: &str, key: &str, sink: &mut Sink) {
    let mut seen: Vec<&str> = Vec::new();
    for (i, value) in values.enumerate() {
        if seen.contains(&value) {
            sink.add(format!("{list}[{i}].{key}"), format!("{value:?} is used twice"));
        } else {
            seen.push(value);
        }
    }
}
