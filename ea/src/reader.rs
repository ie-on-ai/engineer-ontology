//! Checked reading of JSON. Every accessor takes the field's path, pushes a problem when the
//! value is missing or of the wrong kind, and returns None. Nothing read from disk is unwrapped.
//!
//! The `as_` functions judge a value that is there. The functions named for a kind (`text`,
//! `word`, `list`) take a field that must be there. A field that may be absent is read with
//! `map.get(key)` and an `as_` function.

use crate::problem::Problem;
use serde_json::{Map, Value};
use std::path::Path;

pub type Object = Map<String, Value>;

/// The most characters of a value that a problem shows.
const SHOWN_MAX: usize = 60;

/// Collects the problems of one file.
pub struct Sink<'a> {
    file: &'a str,
    problems: &'a mut Vec<Problem>,
    added: usize,
}

impl<'a> Sink<'a> {
    pub fn new(file: &'a str, problems: &'a mut Vec<Problem>) -> Sink<'a> {
        Sink { file, problems, added: 0 }
    }

    pub fn add(&mut self, field: impl Into<String>, what: impl Into<String>) {
        self.problems.push(Problem::new(self.file, field, what));
        self.added += 1;
    }

    /// How many problems this file has given so far.
    pub fn added(&self) -> usize {
        self.added
    }
}

/// Reads a JSON file. `rel` is its path from the root.
pub fn read_json(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Value> {
    let text = match std::fs::read_to_string(root.join(rel)) {
        Ok(text) => text,
        Err(e) => {
            problems.push(Problem::new(rel, "file", format!("cannot be read ({})", e.kind())));
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(value) => Some(value),
        Err(e) => {
            problems.push(Problem::new(rel, "file", format!("not valid JSON ({e})")));
            None
        }
    }
}

/// Reads a JSON file whose top level must be an object.
pub fn read_object(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Object> {
    match read_json(root, rel, problems)? {
        Value::Object(map) => Some(map),
        _ => {
            problems.push(Problem::new(rel, "file", "must be a JSON object"));
            None
        }
    }
}

/// Reads a JSON file whose top level must be a list.
pub fn read_list(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Vec<Value>> {
    match read_json(root, rel, problems)? {
        Value::Array(items) => Some(items),
        _ => {
            problems.push(Problem::new(rel, "file", "must be a JSON list"));
            None
        }
    }
}

/// The path of a field inside an entry: `findings[1]` and `id` give `findings[1].id`.
pub fn at(prefix: &str, key: &str) -> String {
    if prefix.is_empty() { key.to_string() } else { format!("{prefix}.{key}") }
}

/// A value as a problem shows it: compact JSON, and of a long value only the start, so that a
/// whole object in the wrong place does not fill the screen.
pub fn shown(value: &Value) -> String {
    let text = serde_json::to_string(value).unwrap_or_else(|_| "a value that cannot be shown".to_string());
    if text.chars().count() <= SHOWN_MAX {
        return text;
    }
    let start: String = text.chars().take(SHOWN_MAX - 3).collect();
    format!("{start}...")
}

/// The value at `key`, or the problem `missing`.
pub fn present<'v>(map: &'v Object, key: &str, prefix: &str, sink: &mut Sink) -> Option<&'v Value> {
    let value = map.get(key);
    if value.is_none() {
        sink.add(at(prefix, key), "missing");
    }
    value
}

/// One problem for each field of `map` that is not among `known`.
pub fn no_other_fields(map: &Object, known: &[&str], prefix: &str, sink: &mut Sink) {
    for key in map.keys() {
        if !known.contains(&key.as_str()) {
            sink.add(at(prefix, key), "unknown field");
        }
    }
}

// ---- a value that is there ----

pub fn as_text(value: &Value, field: &str, sink: &mut Sink) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        other => {
            sink.add(field, format!("must be text, found {}", shown(other)));
            None
        }
    }
}

pub fn as_text_not_blank(value: &Value, field: &str, sink: &mut Sink) -> Option<String> {
    let s = as_text(value, field, sink)?;
    if s.trim().is_empty() {
        sink.add(field, "is blank");
        return None;
    }
    Some(s)
}

/// One of a fixed set of words, each standing for a value.
pub fn as_word<T: Copy>(value: &Value, field: &str, allowed: &[(&str, T)], sink: &mut Sink) -> Option<T> {
    let found = value.as_str().and_then(|s| allowed.iter().find(|(name, _)| *name == s));
    match found {
        Some((_, t)) => Some(*t),
        None => {
            let names: Vec<&str> = allowed.iter().map(|(name, _)| *name).collect();
            sink.add(field, format!("must be one of {}; found {}", names.join(", "), shown(value)));
            None
        }
    }
}

pub fn as_whole_number(value: &Value, field: &str, low: u8, high: u8, sink: &mut Sink) -> Option<u8> {
    match value.as_u64() {
        Some(n) if (u64::from(low)..=u64::from(high)).contains(&n) => u8::try_from(n).ok(),
        _ => {
            sink.add(field, format!("must be a whole number from {low} to {high}, found {}", shown(value)));
            None
        }
    }
}

/// A whole number of `low` or more, as large as 64 bits hold.
pub fn as_count(value: &Value, field: &str, low: u64, sink: &mut Sink) -> Option<u64> {
    match value.as_u64() {
        Some(n) if n >= low => Some(n),
        _ => {
            sink.add(field, format!("must be a whole number of {low} or more, found {}", shown(value)));
            None
        }
    }
}

/// A date written `YYYY-MM-DD`, month 01 to 12, day 01 to 31.
pub fn as_date(value: &Value, field: &str, sink: &mut Sink) -> Option<String> {
    let fits = value.as_str().filter(|s| is_date(s));
    if fits.is_none() {
        sink.add(field, format!("must be a date YYYY-MM-DD, found {}", shown(value)));
    }
    fits.map(str::to_string)
}

/// Whether `s` is a date written `YYYY-MM-DD`, month 01 to 12, day 01 to 31.
pub fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    let number = |from: usize, to: usize| s[from..to].parse::<u32>().unwrap_or(0);
    s.len() == 10
        && s.is_char_boundary(4)
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
        && (1..=12).contains(&number(5, 7))
        && (1..=31).contains(&number(8, 10))
}

pub fn as_true_or_false(value: &Value, field: &str, sink: &mut Sink) -> Option<bool> {
    let flag = value.as_bool();
    if flag.is_none() {
        sink.add(field, "must be true or false");
    }
    flag
}

pub fn as_list<'v>(value: &'v Value, field: &str, sink: &mut Sink) -> Option<&'v Vec<Value>> {
    match value {
        Value::Array(items) => Some(items),
        other => {
            sink.add(field, format!("must be a list, found {}", shown(other)));
            None
        }
    }
}

pub fn as_object<'v>(value: &'v Value, field: &str, sink: &mut Sink) -> Option<&'v Object> {
    match value {
        Value::Object(map) => Some(map),
        other => {
            sink.add(field, format!("must be an object, found {}", shown(other)));
            None
        }
    }
}

/// Reads every item of a list with `read`, which gets the item and its path (`findings[1]`, or
/// `[1]` when the list is the file itself). None when any item did not read; every item is
/// still read, so that all of a file's problems are named at once.
pub fn each<T>(
    items: &[Value],
    field: &str,
    sink: &mut Sink,
    mut read: impl FnMut(&Value, &str, &mut Sink) -> Option<T>,
) -> Option<Vec<T>> {
    let read: Vec<Option<T>> = items.iter().enumerate().map(|(i, item)| read(item, &format!("{field}[{i}]"), sink)).collect();
    read.into_iter().collect()
}

/// As `each`, for a list of objects.
pub fn objects<T>(
    items: &[Value],
    field: &str,
    sink: &mut Sink,
    mut read: impl FnMut(&Object, &str, &mut Sink) -> Option<T>,
) -> Option<Vec<T>> {
    each(items, field, sink, |item, here, sink| read(as_object(item, here, sink)?, here, sink))
}

/// A list whose every item is read with `read`, as in `each`.
pub fn as_list_of<T>(
    value: &Value,
    field: &str,
    sink: &mut Sink,
    read: impl FnMut(&Value, &str, &mut Sink) -> Option<T>,
) -> Option<Vec<T>> {
    each(as_list(value, field, sink)?, field, sink, read)
}

pub fn as_list_of_text(value: &Value, field: &str, sink: &mut Sink) -> Option<Vec<String>> {
    as_list_of(value, field, sink, as_text)
}

pub fn as_list_of_whole_numbers(value: &Value, field: &str, low: u8, high: u8, sink: &mut Sink) -> Option<Vec<u8>> {
    as_list_of(value, field, sink, |item, here, sink| as_whole_number(item, here, low, high, sink))
}

/// An object whose every value is text, as pairs of key and text in the order of the file.
pub fn as_object_of_text(value: &Value, field: &str, sink: &mut Sink) -> Option<Vec<(String, String)>> {
    let map = as_object(value, field, sink)?;
    let read: Vec<Option<(String, String)>> =
        map.iter().map(|(key, value)| Some((key.clone(), as_text(value, &at(field, key), sink)?))).collect();
    read.into_iter().collect()
}

// ---- a field that must be there ----

pub fn text(map: &Object, key: &str, prefix: &str, sink: &mut Sink) -> Option<String> {
    as_text(present(map, key, prefix, sink)?, &at(prefix, key), sink)
}

pub fn text_not_blank(map: &Object, key: &str, prefix: &str, sink: &mut Sink) -> Option<String> {
    as_text_not_blank(present(map, key, prefix, sink)?, &at(prefix, key), sink)
}

pub fn word<T: Copy>(map: &Object, key: &str, prefix: &str, allowed: &[(&str, T)], sink: &mut Sink) -> Option<T> {
    as_word(present(map, key, prefix, sink)?, &at(prefix, key), allowed, sink)
}

pub fn whole_number(map: &Object, key: &str, prefix: &str, low: u8, high: u8, sink: &mut Sink) -> Option<u8> {
    as_whole_number(present(map, key, prefix, sink)?, &at(prefix, key), low, high, sink)
}

/// A number, or null for none. The outer None means the field did not read.
pub fn number_or_null(map: &Object, key: &str, prefix: &str, sink: &mut Sink) -> Option<Option<f64>> {
    match present(map, key, prefix, sink)? {
        Value::Null => Some(None),
        Value::Number(n) => Some(n.as_f64()),
        other => {
            sink.add(at(prefix, key), format!("must be a number or null, found {}", shown(other)));
            None
        }
    }
}

pub fn list<'v>(map: &'v Object, key: &str, prefix: &str, sink: &mut Sink) -> Option<&'v Vec<Value>> {
    as_list(present(map, key, prefix, sink)?, &at(prefix, key), sink)
}

pub fn list_of_text(map: &Object, key: &str, prefix: &str, sink: &mut Sink) -> Option<Vec<String>> {
    as_list_of_text(present(map, key, prefix, sink)?, &at(prefix, key), sink)
}

pub fn list_of_whole_numbers(map: &Object, key: &str, prefix: &str, low: u8, high: u8, sink: &mut Sink) -> Option<Vec<u8>> {
    as_list_of_whole_numbers(present(map, key, prefix, sink)?, &at(prefix, key), low, high, sink)
}

pub fn object_of_text(map: &Object, key: &str, prefix: &str, sink: &mut Sink) -> Option<Vec<(String, String)>> {
    as_object_of_text(present(map, key, prefix, sink)?, &at(prefix, key), sink)
}

/// The list of objects at `key`, each read with `read` as in `objects`.
pub fn entries<T>(
    map: &Object,
    key: &str,
    prefix: &str,
    sink: &mut Sink,
    read: impl FnMut(&Object, &str, &mut Sink) -> Option<T>,
) -> Option<Vec<T>> {
    objects(list(map, key, prefix, sink)?, &at(prefix, key), sink, read)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_value_of_sixty_characters_is_shown_whole() {
        let text = "a".repeat(58); // with its two quotes, 60 characters
        assert_eq!(shown(&json!(text)), format!("\"{text}\""));
    }

    #[test]
    fn a_longer_value_is_cut_to_sixty_characters() {
        let text = "a".repeat(59); // with its two quotes, 61 characters
        assert_eq!(shown(&json!(text)), format!("\"{}...", "a".repeat(56)));
    }

    #[test]
    fn a_long_value_is_cut_between_characters() {
        // Seventy degree signs of two bytes each: a cut by bytes would split one.
        assert_eq!(shown(&json!("°".repeat(70))), format!("\"{}...", "°".repeat(56)));
    }
}
