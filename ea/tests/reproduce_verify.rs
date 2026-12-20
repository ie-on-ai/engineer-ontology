//! `ea verify`: a case's or a record's data files against the record, by size and SHA-256, with no
//! network. The fixture `reproduce` is a made-up repository with no lists; its data lies in
//! `data/` inside it.

mod common;
use common::*;
use serde_json::json;

const BELT: &str = "2026-03-02-belt-wear";

/// `ea verify` with `args`, the data root given as `data/` inside the copy: its exit code, its
/// lines squeezed, and its standard error. No absolute path may be printed.
fn verify(bench: &Bench, args: &[&str]) -> (i32, Vec<String>, String) {
    let data = bench.data();
    let mut all = vec!["verify"];
    all.extend_from_slice(args);
    let (code, out, err) = bench.ea(&all, &[("EA_DATA_ROOT", &data)]);
    no_path_in(&(out.clone() + &err), &[&bench.books.root, &bench.tools.root]);
    (code, squeezed(&out), err)
}

#[test]
fn verify_a_record_that_matches() {
    let bench = bench("reproduce");
    let (code, lines, err) = verify(&bench, &["fan-hum"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["verify fan-hum 1 file, 29 bytes: match"]);
}

#[test]
fn verify_a_case_checks_the_records_it_reads() {
    let bench = bench("reproduce");
    let (code, lines, err) = verify(&bench, &[BELT]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["verify belt-a 3 files, 51 bytes: match", "verify belt-b 2 files, 28 bytes: match"]);
}

#[test]
fn the_main_file_listed_again_is_checked_once() {
    let bench = bench("reproduce");
    put(&bench.books.root, "data/files/example/belt-a/belt-a.csv", "hour,wear\n1,0.10\n2,0.13\n");
    let (code, lines, _) = verify(&bench, &["belt-a"]);
    assert_eq!(code, 1);
    assert_eq!(lines, ["verify belt-a 3 files, 51 bytes: 1 of 3 differ"]);
}

#[test]
fn an_entry_in_a_subfolder_is_found() {
    let bench = bench("reproduce");
    remove(&bench.books.root, "data/files/example/belt-a/docs/belt-a-notes.csv");
    let (code, lines, _) = verify(&bench, &["belt-a"]);
    assert_eq!(code, 1);
    assert_eq!(lines, ["verify belt-a 3 files, 51 bytes: 1 of 3 missing"]);
}

#[test]
fn a_file_without_a_checksum_is_not_yet_filled() {
    let bench = bench("reproduce");
    let (code, lines, _) = verify(&bench, &["press-notes"]);
    assert_eq!(code, 1);
    assert_eq!(lines, ["verify press-notes 1 file, 13 bytes: 1 of 1 not yet filled; other files not named in the record: not checked"]);
}

#[test]
fn a_manifest_is_checked_and_its_list_is_not() {
    let bench = bench("reproduce");
    let (code, lines, err) = verify(&bench, &["drive-log"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["verify drive-log 2 files, 18 bytes: match; the files the manifest lists: not checked"]);
}

#[test]
fn every_record_without_a_name() {
    let bench = bench("reproduce");
    let (code, lines, _) = verify(&bench, &[]);
    assert_eq!(code, 1);
    assert_eq!(
        lines,
        [
            "verify belt-a 3 files, 51 bytes: match",
            "verify belt-b 2 files, 28 bytes: match",
            "verify drive-log 2 files, 18 bytes: match; the files the manifest lists: not checked",
            "verify fan-hum 1 file, 29 bytes: match",
            "verify press-notes 1 file, 13 bytes: 1 of 1 not yet filled; other files not named in the record: not checked",
        ]
    );
}

#[test]
fn names_are_printed_only_when_asked() {
    let bench = bench("reproduce");
    let (_, lines, _) = verify(&bench, &["belt-a"]);
    let text = lines.join("\n");
    assert!(!text.contains("data/") && !text.contains("belt-a.csv"), "{text}");
    let (code, lines, _) = verify(&bench, &["belt-a", "--names"]);
    assert_eq!(code, 0);
    assert_eq!(
        lines,
        [
            "verify belt-a 3 files, 51 bytes: match",
            "data/files/example/belt-a/belt-a.csv match",
            "data/files/example/belt-a/docs/belt-a-notes.csv match",
            "data/files/example/belt-a-extra/belt-a-extra.csv match",
        ]
    );
}

#[test]
fn a_listing_that_holds_the_outcome_names_places_only() {
    let bench = bench("reproduce");
    let (code, lines, err) = verify(&bench, &["belt-b", "--names"]);
    assert_eq!(code, 0);
    assert_eq!(lines, ["verify belt-b 2 files, 28 bytes: match", "rel_path match", "all_files[0] match"]);
    let text = lines.join("\n") + &err;
    assert!(!text.contains("belt-b-index") && !text.contains("worn"), "{text}");
}

#[test]
fn names_under_an_outside_data_root_start_with_the_variable() {
    let bench = bench("reproduce");
    let outside = bench.tools.root.join("data");
    std::fs::rename(bench.books.root.join("data"), &outside).unwrap();
    let outside = outside.display().to_string();
    let (code, out, err) = bench.ea(&["verify", "fan-hum", "--names"], &[("EA_DATA_ROOT", &outside)]);
    no_path_in(&(out.clone() + &err), &[&bench.books.root, &bench.tools.root]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(squeezed(&out), ["verify fan-hum 1 file, 29 bytes: match", "$EA_DATA_ROOT/files/example/fan-hum/fan-hum.csv match"]);
}

#[test]
fn a_relative_data_root_is_taken_from_the_root() {
    let bench = bench("reproduce");
    let (code, out, err) = bench.ea(&["verify", "fan-hum"], &[("EA_DATA_ROOT", "data")]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(squeezed(&out), ["verify fan-hum 1 file, 29 bytes: match"]);
}

#[test]
fn the_data_root_comes_from_r_paths_when_not_set() {
    let bench = bench("reproduce");
    let data = bench.data();
    let (code, out, err) = bench.ea(&["verify", "fan-hum"], &[("EA_TEST_DATA_ROOT", &data)]);
    no_path_in(&(out.clone() + &err), &[&bench.books.root, &bench.tools.root]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(squeezed(&out), ["verify fan-hum 1 file, 29 bytes: match"]);
}

#[test]
fn an_unknown_data_root_stops() {
    let bench = bench("reproduce");
    let (code, out, err) = bench.ea(&["verify", "fan-hum"], &[]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(out, "");
    assert_eq!(err, "ea: verify: the data root is not known: set EA_DATA_ROOT\n");
}

#[test]
fn a_malformed_record_stops_with_its_field() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "datasets/fan-hum.json", |v| v["sha256"] = json!("ABC"));
    let (code, lines, _) = verify(&bench, &["fan-hum"]);
    assert_eq!(code, 1);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("datasets/fan-hum.json: sha256: "), "{lines:?}");
}

#[test]
fn a_record_the_case_names_must_be_there() {
    let bench = bench("reproduce");
    put(&bench.books.root, &format!("cases/{BELT}/reads.json"), "{\"datasets\": [\"belt-a\", \"belt-c\"]}\n");
    let (code, lines, _) = verify(&bench, &[BELT]);
    assert_eq!(code, 1);
    assert_eq!(lines, [format!("cases/{BELT}/reads.json: datasets[1]: no record datasets/belt-c.json")]);
}

#[test]
fn a_name_that_is_nothing_is_a_wrong_command_line() {
    let bench = bench("reproduce");
    let (code, lines, err) = verify(&bench, &["no-such"]);
    assert_eq!(code, 2, "{lines:?}");
    assert_eq!(err, "ea: verify: no case cases/no-such/ and no record datasets/no-such.json\n");
}

#[test]
fn a_name_with_a_trailing_slash_is_the_case() {
    let bench = bench("reproduce");
    let (code, lines, err) = verify(&bench, &["2026-03-02-belt-wear/"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines.len(), 2);
}

#[test]
fn a_name_that_is_not_one_name_is_refused() {
    let bench = bench("reproduce");
    let (code, _, err) = verify(&bench, &["../datasets/fan-hum"]);
    assert_eq!(code, 2);
    assert_eq!(err, "ea: verify: ../datasets/fan-hum: a case or a record is named by one name, with no folder\n");
}

#[test]
fn a_path_that_leaves_the_data_root_is_refused() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "datasets/fan-hum.json", |v| v["rel_path"] = json!("../fan-hum.csv"));
    edit(&bench.books.root, "datasets/belt-a.json", |v| v["all_files"][2]["folder"] = json!("/elsewhere"));
    let (code, lines, _) = verify(&bench, &[]);
    assert_eq!(code, 1);
    assert_eq!(
        lines,
        [
            "datasets/belt-a.json: all_files[2].folder: must be a path inside the data root: no .. and not absolute",
            "datasets/fan-hum.json: rel_path: must be a path inside the data root: no .. and not absolute",
        ]
    );
}

#[test]
fn a_checksums_note_names_no_other_files() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "datasets/fan-hum.json", |record| {
        record["checksums"] = json!("md5 as given by the source; matches");
    });
    let (code, lines, err) = verify(&bench, &["fan-hum"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["verify fan-hum 1 file, 29 bytes: match"]);
}
