//! `ea fetch --fill`: what a record does not have yet, written into it from the fetch.
//!
//! The fields are `bytes`, `sha256` and, for a file this fetch downloaded, `retrieved_at`, then
//! `md5_matches_source` and `sha256_matches_source` where the source gives a checksum. Each is
//! added at the end of the object it belongs to: the top level for the main file, the entry for
//! the others, and for the main file listed again in `all_files`, that entry too. A field the
//! record already has is never changed: what is there is checked against the file, and only what
//! is missing is added.
//!
//! The record is written only when it reads back the same: parsed with its key order kept and
//! written again as `serde_json` writes it, it must give the file's own bytes. Otherwise nothing
//! moves in it, and the values are printed for the author to write by hand.
//!
//! A file hashed in place (already there, with no checksum in the record) never gets a
//! `retrieved_at`: `ea` does not invent an arrival date. Where such a file has no `retrieved_at`
//! in the record, `fill` leaves it out and prints the places left to write it by hand.

use crate::clock;
use crate::datafiles::{self, RecordFiles};
use crate::text::{counted, line};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

/// What the fetch found a file to be, when it is in place and matches.
pub struct Found {
    pub bytes: u64,
    pub sha256: String,
    /// It was downloaded by this fetch, today; else it was there already.
    pub downloaded: bool,
    /// It was compared with the source's MD5, which the record did not yet say it matches, and
    /// matched; and the same for the source's SHA-256.
    pub md5_matched: bool,
    pub sha256_matched: bool,
}

/// The fields to add at one place of the record, in order.
type Fields = Vec<(&'static str, Value)>;

/// Writes into the record what it lacks, from `found`, one per file of the record, and then a
/// `provenance.json` beside the main file when this run filled its `sha256`. Gives the lines to
/// print, and whether all went well: false when the record could not be written.
pub fn write(root: &Path, data_root: &Path, record: &RecordFiles, found: &[Option<&Found>]) -> (String, bool) {
    let today = clock::utc_text(clock::now())[..10].to_string();
    let say = |text: &str| line("fill", &record.name, text);
    let mut wanted: Vec<(String, Fields)> = Vec::new();
    for (file, found) in record.files.iter().zip(found) {
        let Some(found) = found else { continue };
        if file.place == "manifest" {
            continue;
        }
        // Proposed whether or not the record gives them: those it gives are dropped below, where
        // the record's own keys are read.
        let sums = || vec![("bytes", json!(found.bytes)), ("sha256", json!(found.sha256))];
        let mut fields = sums();
        if file.sha256.is_none() && found.downloaded {
            fields.push(("retrieved_at", json!(today)));
        }
        add(&mut wanted, &file.place, fields);
        if let Some(again) = &file.listed_again {
            add(&mut wanted, again, sums());
        }
        if let Some(source) = file.md5_from_source.as_ref().filter(|_| found.md5_matched) {
            add(&mut wanted, &source.place, vec![("md5_matches_source", json!(true))]);
        }
        if let Some(source) = file.sha256_from_source.as_ref().filter(|_| found.sha256_matched) {
            add(&mut wanted, &source.place, vec![("sha256_matches_source", json!(true))]);
        }
    }
    if wanted.is_empty() {
        return (String::new(), true);
    }

    let rel = format!("datasets/{}.json", record.name);
    let text = fs::read_to_string(root.join(&rel)).ok();
    let Some(mut value) = text.as_deref().and_then(|text| serde_json::from_str::<Value>(text).ok()) else {
        return (say(&format!("{rel} cannot be read again, so it is not written")), false);
    };
    // The places hashed in place whose record gives no `retrieved_at`: `ea` does not invent an
    // arrival date, so these stay unwritten, and their places are said for the author to write.
    let mut missing_date: Vec<String> = Vec::new();
    for (file, found) in record.files.iter().zip(found) {
        let Some(found) = found else { continue };
        if file.place == "manifest" || file.sha256.is_some() || found.downloaded {
            continue;
        }
        if let Some(object) = object_at(&mut value, &file.place)
            && !object.contains_key("retrieved_at")
        {
            missing_date.push(file.place.clone());
        }
    }
    let notice = if missing_date.is_empty() {
        String::new()
    } else {
        say(&format!("retrieved_at left to write by hand (hashed in place): {}", missing_date.join(", ")))
    };
    for (place, fields) in &mut wanted {
        let there = object_at(&mut value, place).map(|object| object.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
        fields.retain(|(key, _)| !there.iter().any(|have| have == key));
    }
    wanted.retain(|(_, fields)| !fields.is_empty());
    if wanted.is_empty() {
        return (String::new(), true);
    }
    // provenance.json is a file of its own beside the data, so it is written even when the record
    // cannot be: its values come from this fetch either way.
    let main = &record.files[0];
    let filled_main = wanted.iter().any(|(place, fields)| *place == main.place && fields.iter().any(|(key, _)| *key == "sha256"));
    let provenance_of = |out: &mut String| {
        if let (true, Some(Some(found))) = (filled_main, found.first()) {
            out.push_str(&provenance(root, data_root, record, found, &today));
        }
    };
    let reads_back = serde_json::to_string_pretty(&value).ok().map(|again| again + "\n") == text;
    if !reads_back {
        let mut out = say(&format!("{rel} does not read back the same, so it is not written; write these by hand:"));
        for (place, fields) in &wanted {
            let values: Vec<String> = fields.iter().map(|(key, value)| format!("{key} {}", plain(value))).collect();
            out.push_str(&say(&format!("{place}: {}", values.join(", "))));
        }
        out.push_str(&notice);
        provenance_of(&mut out);
        return (out, false);
    }

    let mut n = 0;
    for (place, fields) in &wanted {
        if let Some(object) = object_at(&mut value, place) {
            for (key, field) in fields {
                object.insert(key.to_string(), field.clone());
                n += 1;
            }
        }
    }
    let again = serde_json::to_string_pretty(&value).unwrap_or_default() + "\n";
    if let Err(e) = fs::write(root.join(&rel), again) {
        return (say(&format!("{rel} cannot be written ({})", e.kind())), false);
    }
    let mut out = say(&format!("{rel}: {} written", counted(n, "field", "fields")));
    out.push_str(&notice);
    provenance_of(&mut out);
    (out, true)
}

/// Writes `provenance.json` beside the main file, or, when one is there, leaves it and says what
/// this fetch gave.
fn provenance(root: &Path, data_root: &Path, record: &RecordFiles, found: &Found, today: &str) -> String {
    let main = &record.files[0];
    let folder = main.rel.parent().unwrap_or(Path::new(""));
    let shown = format!("{}/provenance.json", datafiles::shown(folder, root, data_root));
    let path = data_root.join(folder).join("provenance.json");
    let retrieved_at = found.downloaded.then_some(today);
    let say = |text: &str| line("fill", &record.name, text);
    if path.exists() {
        let date = retrieved_at.map(|date| format!(", retrieved_at {date}")).unwrap_or_default();
        return say(&format!(
            "{shown} is there and is left as it is; this fetch gave bytes {}, sha256 {}{date}",
            found.bytes, found.sha256
        ));
    }
    let mut fields = Map::new();
    fields.insert("name".to_string(), json!(record.name));
    if let Some(address) = &main.address {
        fields.insert("address".to_string(), json!(address));
    }
    if let Some(date) = retrieved_at {
        fields.insert("retrieved_at".to_string(), json!(date));
    }
    fields.insert("bytes".to_string(), json!(found.bytes));
    fields.insert("sha256".to_string(), json!(found.sha256));
    let text = serde_json::to_string_pretty(&Value::Object(fields)).unwrap_or_default() + "\n";
    match fs::write(&path, text) {
        Ok(()) => say(&format!("wrote {shown}")),
        Err(e) => say(&format!("{shown} cannot be written ({})", e.kind())),
    }
}

/// Adds fields for a place, after those already wanted there.
fn add(wanted: &mut Vec<(String, Fields)>, place: &str, fields: Fields) {
    if fields.is_empty() {
        return;
    }
    match wanted.iter_mut().find(|(at, _)| at == place) {
        Some((_, have)) => have.extend(fields),
        None => wanted.push((place.to_string(), fields)),
    }
}

/// The object at a place of the record: `rel_path` is the top level, `all_files[2]` an entry.
fn object_at<'v>(value: &'v mut Value, place: &str) -> Option<&'v mut Map<String, Value>> {
    if place == "rel_path" {
        return value.as_object_mut();
    }
    let i: usize = place.strip_prefix("all_files[")?.strip_suffix(']')?.parse().ok()?;
    value.get_mut("all_files")?.get_mut(i)?.as_object_mut()
}

/// A value as a line for writing by hand shows it: text without its quotes.
fn plain(value: &Value) -> String {
    value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string())
}
