//! `ea fetch`: a case's or a record's data files got from their origin with `curl`, each checked
//! by size and SHA-256 before it is put in place. The origin here is `file://` addresses of files
//! a test moves into `origin/` in the copy, so no test uses the network.

mod common;
use common::*;
use serde_json::json;
use std::fs;
use std::path::Path;

const BELT: &str = "2026-03-02-belt-wear";
const FAN: &str = "files/example/fan-hum/fan-hum.csv";

/// `ea fetch` with `args`, the data root given as `data/` inside the copy: its exit code, its
/// lines squeezed, and its standard error. No absolute path may be printed.
fn fetch(bench: &Bench, args: &[&str]) -> (i32, Vec<String>, String) {
    let data = bench.data();
    let mut all = vec!["fetch"];
    all.extend_from_slice(args);
    let (code, out, err) = bench.ea(&all, &[("EA_DATA_ROOT", &data)]);
    no_path_in(&(out.clone() + &err), &[&bench.books.root, &bench.tools.root]);
    (code, squeezed(&out), err)
}

fn data_path(bench: &Bench, rel: &str) -> std::path::PathBuf {
    bench.books.root.join("data").join(rel)
}

fn part_of(path: &Path) -> std::path::PathBuf {
    let mut name = path.file_name().unwrap().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

/// A `file://` address in the copy's `origin/` where nothing is.
fn nowhere(bench: &Bench) -> String {
    format!("file://{}/origin/nothing.csv", bench.books.root.canonicalize().unwrap().display())
}

fn set_download_url(bench: &Bench, record: &str, address: &str) {
    let address = address.to_string();
    edit(&bench.books.root, &format!("datasets/{record}.json"), |record| record["download_url"] = json!(address));
}

#[test]
fn a_matching_file_is_left_alone() {
    let bench = bench("reproduce");
    make_old(&bench.books.root, &format!("data/{FAN}"));
    let before = fs::metadata(data_path(&bench, FAN)).unwrap().modified().unwrap();
    let (code, lines, err) = fetch(&bench, &["fan-hum"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["fetch fan-hum 1 file, 29 bytes: 1 cached"]);
    assert_eq!(fs::metadata(data_path(&bench, FAN)).unwrap().modified().unwrap(), before);
}

#[test]
fn a_missing_file_is_downloaded_and_checked() {
    let bench = bench("reproduce");
    let bytes = fs::read(data_path(&bench, FAN)).unwrap();
    let address = bench.serve(FAN);
    set_download_url(&bench, "fan-hum", &address);
    let (code, lines, err) = fetch(&bench, &["fan-hum"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["fetch fan-hum 1 file, 29 bytes: 1 downloaded"]);
    assert_eq!(fs::read(data_path(&bench, FAN)).unwrap(), bytes);
    assert!(!part_of(&data_path(&bench, FAN)).exists());
}

#[test]
fn a_download_that_does_not_match_is_removed() {
    let bench = bench("reproduce");
    let address = bench.serve(FAN);
    set_download_url(&bench, "fan-hum", &address);
    put(&bench.books.root, &format!("origin/{FAN}"), "day,hum\n1,9.9\n2,9.9\n3,9.99\n");
    let (code, lines, err) = fetch(&bench, &["fan-hum"]);
    assert_eq!(code, 1, "{lines:?}{err}");
    assert_eq!(lines, ["fetch fan-hum 1 file, 29 bytes: 1 not matching, removed"]);
    assert!(!data_path(&bench, FAN).exists());
    assert!(!part_of(&data_path(&bench, FAN)).exists());
}

#[test]
fn a_present_file_that_does_not_match_is_left_in_place() {
    let bench = bench("reproduce");
    put(&bench.books.root, &format!("data/{FAN}"), "other bytes\n");
    let (code, lines, err) = fetch(&bench, &["fan-hum"]);
    assert_eq!(code, 1, "{lines:?}{err}");
    assert_eq!(
        lines,
        [
            "fetch fan-hum 1 file, 29 bytes: 1 there but not matching",
            "fetch fan-hum a file that is there does not match: it is left as it is; remove it by hand to fetch it again",
        ]
    );
    assert_eq!(fs::read_to_string(data_path(&bench, FAN)).unwrap(), "other bytes\n");
}

#[test]
fn a_failed_download_is_said_and_leaves_nothing() {
    let bench = bench("reproduce");
    set_download_url(&bench, "fan-hum", &nowhere(&bench));
    remove(&bench.books.root, &format!("data/{FAN}"));
    let (code, lines, err) = fetch(&bench, &["fan-hum"]);
    assert_eq!(code, 1, "{lines:?}{err}");
    assert_eq!(lines[0], "fetch fan-hum 1 file, 29 bytes: 1 failed to download");
    assert!(lines.iter().any(|line| line.starts_with("fetch fan-hum download failed (curl exit 37): curl: (37)")), "{lines:?}");
    assert!(!part_of(&data_path(&bench, FAN)).exists());
}

#[test]
fn a_listing_that_holds_the_outcome_hides_curl_s_message() {
    let bench = bench("reproduce");
    let nowhere = nowhere(&bench);
    edit(&bench.books.root, "datasets/belt-b.json", |record| {
        record["download_url"] = json!(nowhere);
        record["all_files"][0]["source_url"] = json!(nowhere);
    });
    remove(&bench.books.root, "data/files/example/belt-b/belt-b-index.csv");
    remove(&bench.books.root, "data/files/example/belt-b/belt-b-run-7-worn.csv");
    let data = bench.data();
    let (code, out, err) = bench.ea(&["fetch", "belt-b"], &[("EA_DATA_ROOT", &data)]);
    assert_eq!(code, 1, "{out}{err}");
    let lines = squeezed(&out);
    assert_eq!(lines.iter().filter(|line| *line == "fetch belt-b download failed (curl exit 37)").count(), 2, "{lines:?}");
    assert!(!(out + &err).contains("belt-b-run-7"));
}

#[test]
fn a_file_with_no_address_points_to_the_source_page() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "datasets/fan-hum.json", |record| {
        record.as_object_mut().unwrap().remove("download_url");
    });
    remove(&bench.books.root, &format!("data/{FAN}"));
    let (code, lines, _) = fetch(&bench, &["fan-hum"]);
    assert_eq!(code, 1);
    assert_eq!(
        lines,
        ["fetch fan-hum 1 file, 29 bytes: 1 with no address yet", "fetch fan-hum no address written yet: see https://example.org/fan-hum"]
    );
}

#[test]
fn a_record_fetched_by_hand_says_where_its_files_go_and_downloads_nothing() {
    let bench = bench("reproduce");
    let address = bench.serve(FAN);
    edit(&bench.books.root, "datasets/fan-hum.json", |record| {
        record["download_url"] = json!(address);
        record["access"] = json!("by-hand");
        record["fetch_note"] = json!("made up: ask the archive for a copy");
    });
    let (code, lines, _) = fetch(&bench, &["fan-hum"]);
    assert_eq!(code, 1);
    assert_eq!(
        lines,
        [
            "fetch fan-hum 1 file, 29 bytes: 1 to fetch by hand",
            "fetch fan-hum by hand: made up: ask the archive for a copy",
            "fetch fan-hum put the files under data/files/example/fan-hum",
        ]
    );
    assert!(!data_path(&bench, FAN).exists());
}

#[test]
fn the_main_file_listed_again_is_fetched_once() {
    let bench = bench("reproduce");
    let main = bench.serve("files/example/belt-a/belt-a.csv");
    let notes = bench.serve("files/example/belt-a/docs/belt-a-notes.csv");
    let extra = bench.serve("files/example/belt-a-extra/belt-a-extra.csv");
    remove(&bench.books.root, "data/files/example/belt-a");
    remove(&bench.books.root, "data/files/example/belt-a-extra");
    edit(&bench.books.root, "datasets/belt-a.json", |record| {
        record["download_url"] = json!(main);
        record["all_files"][0]["source_url"] = json!(main);
        record["all_files"][1]["source_url"] = json!(notes);
        record["all_files"][2]["source_url"] = json!(extra);
    });
    let (code, lines, err) = fetch(&bench, &["belt-a"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["fetch belt-a 3 files, 51 bytes: 3 downloaded"]);
}

#[test]
fn a_case_fetches_the_records_it_reads() {
    let bench = bench("reproduce");
    let (code, lines, err) = fetch(&bench, &[BELT]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["fetch belt-a 3 files, 51 bytes: 3 cached", "fetch belt-b 2 files, 28 bytes: 2 cached"]);
}

#[test]
fn names_are_printed_only_when_asked_and_never_under_holds_outcome() {
    let bench = bench("reproduce");
    let (_, lines, _) = fetch(&bench, &["belt-a"]);
    assert!(!lines.iter().any(|line| line.contains("belt-a-notes")), "{lines:?}");
    let (_, lines, _) = fetch(&bench, &["belt-a", "--names"]);
    assert!(lines.contains(&"data/files/example/belt-a/docs/belt-a-notes.csv cached".to_string()), "{lines:?}");
    let data = bench.data();
    let (_, out, err) = bench.ea(&["fetch", "belt-b", "--names"], &[("EA_DATA_ROOT", &data)]);
    let lines = squeezed(&out);
    assert!(lines.contains(&"rel_path cached".to_string()), "{lines:?}");
    assert!(lines.contains(&"all_files[0] cached".to_string()), "{lines:?}");
    assert!(!(out + &err).contains("belt-b-run-7"));
}

#[test]
fn a_file_from_an_archive_is_not_downloaded() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "datasets/belt-a.json", |record| record["all_files"][1]["from_zip"] = json!("belt-a.zip"));
    remove(&bench.books.root, "data/files/example/belt-a/docs/belt-a-notes.csv");
    let (code, lines, _) = fetch(&bench, &["belt-a"]);
    assert_eq!(code, 1);
    assert_eq!(
        lines,
        [
            "fetch belt-a 3 files, 51 bytes: 2 cached, 1 from an archive",
            "fetch belt-a a file from an archive is unpacked by hand: ea does not unpack",
        ]
    );
}

#[test]
fn a_file_with_no_sha256_is_not_fetched_without_fill() {
    let bench = bench("reproduce");
    let (code, lines, _) = fetch(&bench, &["press-notes"]);
    assert_eq!(code, 1);
    assert_eq!(
        lines,
        [
            "fetch press-notes 1 file, 13 bytes: 1 not yet filled",
            "fetch press-notes a file with no sha256 in the record is not fetched: use ea fetch press-notes --fill",
            "fetch press-notes other files not named in the record are not fetched: see https://example.org/press-notes",
        ]
    );
}

#[test]
fn a_part_left_from_before_is_written_over() {
    let bench = bench("reproduce");
    let bytes = fs::read(data_path(&bench, FAN)).unwrap();
    let address = bench.serve(FAN);
    set_download_url(&bench, "fan-hum", &address);
    fs::write(part_of(&data_path(&bench, FAN)), "junk from a download that was stopped, longer than the file\n").unwrap();
    let (code, lines, err) = fetch(&bench, &["fan-hum"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["fetch fan-hum 1 file, 29 bytes: 1 downloaded"]);
    assert_eq!(fs::read(data_path(&bench, FAN)).unwrap(), bytes);
    assert!(!part_of(&data_path(&bench, FAN)).exists());
}

#[test]
fn a_name_that_is_no_case_and_no_record_is_refused() {
    let bench = bench("reproduce");
    let (code, lines, err) = fetch(&bench, &["nothing-here"]);
    assert_eq!(code, 2, "{lines:?}");
    assert_eq!(err, "ea: fetch: no case cases/nothing-here/ and no record datasets/nothing-here.json\n");
}

#[test]
fn a_name_with_a_folder_is_refused() {
    let bench = bench("reproduce");
    let (code, lines, err) = fetch(&bench, &["cases/2026-03-01-fan-hum"]);
    assert_eq!(code, 2, "{lines:?}");
    assert_eq!(err, "ea: fetch: cases/2026-03-01-fan-hum: a case or a record is named by one name, with no folder\n");
}

#[test]
fn a_manifest_counts_as_verify_counts_it() {
    let bench = bench("reproduce");
    let (code, lines, err) = fetch(&bench, &["drive-log"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines[0], "fetch drive-log 2 files, 18 bytes: 2 cached");
}

#[test]
fn each_download_is_said_before_it_starts() {
    let bench = bench("reproduce");
    let address = bench.serve(FAN);
    set_download_url(&bench, "fan-hum", &address);
    let (code, lines, err) = fetch(&bench, &["fan-hum"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(squeezed(&err), ["fetch fan-hum downloading file 1 of 1, 29 bytes"]);
}
