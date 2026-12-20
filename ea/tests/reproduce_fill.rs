//! `ea fetch --fill`: the sizes, checksums and date a record does not have yet, written from the
//! fetch, and a `provenance.json` beside a new main file. A filled field is never changed.
//!
//! The fixture's records do not read back the same through `serde_json` (their `publish` is on
//! one line), so a test that expects a write first rewrites the record with `edit`.

mod common;
use common::*;
use serde_json::{Value, json};
use std::fs;

const FAN: &str = "files/example/fan-hum/fan-hum.csv";
const FAN_SHA: &str = "31c7f8eb62619e9df155f9d99959adbb788a8d23eccfaca1bd97ff876075ec83";
const PRESS_SHA: &str = "acfa6ecf9aa0322d6074d6b60e2abdd821b0d93e76b14c363dd71016de0c4b16";
const PRESS_FOLDER: &str = "data/files/example/press-notes";

/// `ea fetch NAME --fill`: its exit code, its lines squeezed, and its standard error. No absolute
/// path may be printed.
fn fill(bench: &Bench, name: &str) -> (i32, Vec<String>, String) {
    let data = bench.data();
    let (code, out, err) = bench.ea(&["fetch", name, "--fill"], &[("EA_DATA_ROOT", &data)]);
    no_path_in(&(out.clone() + &err), &[&bench.books.root, &bench.tools.root]);
    (code, squeezed(&out), err)
}

fn record_text(bench: &Bench, name: &str) -> String {
    fs::read_to_string(bench.books.root.join(format!("datasets/{name}.json"))).unwrap()
}

/// The record rewritten as `serde_json` writes it, so that it reads back the same.
fn normalised(bench: &Bench, name: &str) -> String {
    edit(&bench.books.root, &format!("datasets/{name}.json"), |_| {});
    record_text(bench, name)
}

/// `text` with `fields` added at the end of its top level, as pretty JSON with a final newline.
fn with_added(text: &str, fields: &[(&str, Value)]) -> String {
    let mut value: Value = serde_json::from_str(text).unwrap();
    for (key, field) in fields {
        value.as_object_mut().unwrap().insert(key.to_string(), field.clone());
    }
    serde_json::to_string_pretty(&value).unwrap() + "\n"
}

fn without(bench: &Bench, name: &str, keys: &[&str]) {
    edit(&bench.books.root, &format!("datasets/{name}.json"), |record| {
        for key in keys {
            record.as_object_mut().unwrap().remove(*key);
        }
    });
}

fn today() -> String {
    let out = std::process::Command::new("date").args(["-u", "+%F"]).output().unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn fill_writes_only_the_missing_fields() {
    let bench = bench("reproduce");
    let before = normalised(&bench, "press-notes");
    let (code, lines, err) = fill(&bench, "press-notes");
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(record_text(&bench, "press-notes"), with_added(&before, &[("sha256", json!(PRESS_SHA))]));
    assert_eq!(lines[0], "fetch press-notes 1 file, 13 bytes: 1 hashed in place");
    assert!(lines.contains(&"fill press-notes datasets/press-notes.json: 1 field written".to_string()), "{lines:?}");
    assert!(lines.contains(&format!("fill press-notes wrote {PRESS_FOLDER}/provenance.json")), "{lines:?}");
    let provenance: Value =
        serde_json::from_str(&fs::read_to_string(bench.books.root.join(PRESS_FOLDER).join("provenance.json")).unwrap()).unwrap();
    assert_eq!(
        provenance,
        json!({"name": "press-notes", "address": "https://example.org/files/press-notes.csv", "bytes": 13, "sha256": PRESS_SHA})
    );
}

#[test]
fn a_downloaded_file_gets_today_s_date() {
    let bench = bench("reproduce");
    let address = bench.serve(FAN);
    edit(&bench.books.root, "datasets/fan-hum.json", |record| record["download_url"] = json!(address));
    without(&bench, "fan-hum", &["bytes", "sha256", "retrieved_at"]);
    let before = record_text(&bench, "fan-hum");
    let (code, lines, err) = fill(&bench, "fan-hum");
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(
        record_text(&bench, "fan-hum"),
        with_added(&before, &[("bytes", json!(29)), ("sha256", json!(FAN_SHA)), ("retrieved_at", json!(today()))])
    );
    assert!(bench.books.root.join("data").join(FAN).is_file());
}

#[test]
fn a_file_already_there_gets_no_date() {
    let bench = bench("reproduce");
    without(&bench, "fan-hum", &["bytes", "sha256", "retrieved_at"]);
    let before = record_text(&bench, "fan-hum");
    let (code, lines, err) = fill(&bench, "fan-hum");
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(record_text(&bench, "fan-hum"), with_added(&before, &[("bytes", json!(29)), ("sha256", json!(FAN_SHA))]));
    assert!(lines.contains(&"fill fan-hum retrieved_at left to write by hand (hashed in place): rel_path".to_string()), "{lines:?}");
}

#[test]
fn a_size_the_record_gives_is_never_changed() {
    let bench = bench("reproduce");
    let address = bench.serve("files/example/press-notes/press-notes.csv");
    edit(&bench.books.root, "datasets/press-notes.json", |record| record["download_url"] = json!(address));
    put(&bench.books.root, "origin/files/example/press-notes/press-notes.csv", "other bytes, longer\n");
    let before = record_text(&bench, "press-notes");
    let (code, lines, err) = fill(&bench, "press-notes");
    assert_eq!(code, 1, "{lines:?}{err}");
    assert_eq!(lines[0], "fetch press-notes 1 file, 13 bytes: 1 not matching, removed");
    assert_eq!(record_text(&bench, "press-notes"), before);
    assert!(!bench.books.root.join(PRESS_FOLDER).join("provenance.json").exists());
}

#[test]
fn a_source_checksum_that_does_not_match_writes_nothing() {
    let bench = bench("reproduce");
    let address = bench.serve(FAN);
    edit(&bench.books.root, "datasets/fan-hum.json", |record| {
        record["download_url"] = json!(address);
        record["md5_from_source"] = json!("0".repeat(32));
    });
    without(&bench, "fan-hum", &["bytes", "sha256"]);
    let before = record_text(&bench, "fan-hum");
    let (code, lines, err) = fill(&bench, "fan-hum");
    assert_eq!(code, 1, "{lines:?}{err}");
    assert!(lines.contains(&"fetch fan-hum rel_path: the md5 the source gives does not match".to_string()), "{lines:?}");
    assert_eq!(record_text(&bench, "fan-hum"), before);
    assert!(!bench.books.root.join("data").join(FAN).exists());
}

#[test]
fn a_source_checksum_that_matches_is_marked() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "datasets/fan-hum.json", |record| record["md5_from_source"] = json!("1a7459c5fd5442f5a8f04fc45958354b"));
    let before = record_text(&bench, "fan-hum");
    let (code, lines, err) = fill(&bench, "fan-hum");
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(record_text(&bench, "fan-hum"), with_added(&before, &[("md5_matches_source", json!(true))]));
    assert!(lines.contains(&"fill fan-hum datasets/fan-hum.json: 1 field written".to_string()), "{lines:?}");
}

#[test]
fn a_record_that_does_not_read_back_the_same_is_not_written_and_its_provenance_is() {
    let bench = bench("reproduce");
    let before = record_text(&bench, "press-notes");
    let (code, lines, err) = fill(&bench, "press-notes");
    assert_eq!(code, 1, "{lines:?}{err}");
    assert_eq!(
        lines[lines.len() - 3..],
        [
            "fill press-notes datasets/press-notes.json does not read back the same, so it is not written; write these by hand:"
                .to_string(),
            format!("fill press-notes rel_path: sha256 {PRESS_SHA}"),
            format!("fill press-notes wrote {PRESS_FOLDER}/provenance.json"),
        ]
    );
    assert_eq!(record_text(&bench, "press-notes"), before);
    assert!(bench.books.root.join(PRESS_FOLDER).join("provenance.json").is_file());
}

#[test]
fn a_provenance_already_there_is_left_and_its_values_printed() {
    let bench = bench("reproduce");
    normalised(&bench, "press-notes");
    put(&bench.books.root, &format!("{PRESS_FOLDER}/provenance.json"), "{\"name\": \"by hand\"}\n");
    let (code, lines, err) = fill(&bench, "press-notes");
    assert_eq!(code, 0, "{lines:?}{err}");
    assert!(
        lines.contains(&format!(
            "fill press-notes {PRESS_FOLDER}/provenance.json is there and is left as it is; this fetch gave bytes 13, sha256 {PRESS_SHA}"
        )),
        "{lines:?}"
    );
    assert_eq!(fs::read_to_string(bench.books.root.join(PRESS_FOLDER).join("provenance.json")).unwrap(), "{\"name\": \"by hand\"}\n");
}

#[test]
fn fill_leaves_a_complete_record_as_it_is() {
    let bench = bench("reproduce");
    let before = record_text(&bench, "fan-hum");
    let (code, lines, err) = fill(&bench, "fan-hum");
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["fetch fan-hum 1 file, 29 bytes: 1 cached"]);
    assert_eq!(record_text(&bench, "fan-hum"), before);
    assert!(!bench.books.root.join("data/files/example/fan-hum/provenance.json").exists());
}

#[test]
fn the_main_file_listed_again_gets_its_fields_in_its_entry_too() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "datasets/fan-hum.json", |record| {
        record["all_files"] = json!([{"name": "fan-hum.csv", "source_url": "https://example.org/files/fan-hum.csv"}]);
    });
    without(&bench, "fan-hum", &["bytes", "sha256"]);
    let (code, lines, err) = fill(&bench, "fan-hum");
    assert_eq!(code, 0, "{lines:?}{err}");
    let record: Value = serde_json::from_str(&record_text(&bench, "fan-hum")).unwrap();
    assert_eq!((&record["bytes"], &record["sha256"]), (&json!(29), &json!(FAN_SHA)));
    assert_eq!((&record["all_files"][0]["bytes"], &record["all_files"][0]["sha256"]), (&json!(29), &json!(FAN_SHA)));
    assert!(lines.contains(&"fill fan-hum datasets/fan-hum.json: 4 fields written".to_string()), "{lines:?}");
}

#[test]
fn a_mixed_retry_says_which_places_still_need_a_date() {
    let bench = bench("reproduce");
    let address = bench.serve("files/example/belt-a-extra/belt-a-extra.csv");
    edit(&bench.books.root, "datasets/belt-a.json", |record| {
        record.as_object_mut().unwrap().remove("bytes");
        record.as_object_mut().unwrap().remove("sha256");
        record.as_object_mut().unwrap().remove("retrieved_at");
        for entry in record["all_files"].as_array_mut().unwrap() {
            entry.as_object_mut().unwrap().remove("bytes");
            entry.as_object_mut().unwrap().remove("sha256");
        }
        record["all_files"][2]["source_url"] = json!(address);
    });
    let (code, lines, err) = fill(&bench, "belt-a");
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines[0], "fetch belt-a 3 files, 51 bytes: 2 hashed in place, 1 downloaded");
    let record: Value = serde_json::from_str(&record_text(&bench, "belt-a")).unwrap();
    assert_eq!(record["all_files"][2]["retrieved_at"], json!(today()));
    assert!(record.get("retrieved_at").is_none(), "{record}");
    assert!(record["all_files"][1].get("retrieved_at").is_none(), "{record}");
    assert!(
        lines.contains(&"fill belt-a retrieved_at left to write by hand (hashed in place): rel_path, all_files[1]".to_string()),
        "{lines:?}"
    );
}

#[test]
fn a_record_that_does_not_read_back_says_the_date_is_left_to_write() {
    let bench = bench("reproduce");
    let path = bench.books.root.join("datasets/press-notes.json");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("\"retrieved_at\": \"2026-03-04\",\n", "")).unwrap();
    let before = record_text(&bench, "press-notes");
    let (code, lines, err) = fill(&bench, "press-notes");
    assert_eq!(code, 1, "{lines:?}{err}");
    assert!(lines.iter().any(|line| line.contains("write these by hand:")), "{lines:?}");
    assert!(lines.contains(&"fill press-notes retrieved_at left to write by hand (hashed in place): rel_path".to_string()), "{lines:?}");
    assert_eq!(record_text(&bench, "press-notes"), before);
    assert!(bench.books.root.join(PRESS_FOLDER).join("provenance.json").is_file());
}

#[test]
fn a_record_that_has_a_date_says_nothing_about_writing_one() {
    let bench = bench("reproduce");
    normalised(&bench, "press-notes");
    let (code, lines, err) = fill(&bench, "press-notes");
    assert_eq!(code, 0, "{lines:?}{err}");
    assert!(!lines.iter().any(|line| line.contains("retrieved_at left to write by hand")), "{lines:?}");
}
