//! `ea reproduce`: a case's data fetched from its origin, the case rebuilt from an empty cache with
//! its output kept in the scratch, and its results compared with the committed ones. The origin is
//! a `file://` address in the copy, so no test uses the network.

mod common;
use common::*;
use serde_json::json;
use std::fs;

const C: &str = "2026-03-01-fan-hum";
const FAN: &str = "files/example/fan-hum/fan-hum.csv";

/// A bench whose fan-hum file is served from its origin and named in `download_url`, committed.
fn served() -> Bench {
    let bench = bench("reproduce");
    let address = bench.serve(FAN);
    edit(&bench.books.root, "datasets/fan-hum.json", |record| record["download_url"] = json!(address));
    bench.commit_all();
    bench
}

/// `ea reproduce` with `env`: its exit code, its output, and its standard error. No absolute
/// path may be printed.
fn reproduce(bench: &Bench, env: &[(&str, &str)]) -> (i32, String, String) {
    let data = bench.data();
    let mut all: Vec<(&str, &str)> = vec![("EA_DATA_ROOT", &data)];
    all.extend_from_slice(env);
    let (code, out, err) = bench.ea(&["reproduce", C], &all);
    no_path_in(&(out.clone() + &err), &[&bench.books.root, &bench.tools.root]);
    (code, out, err)
}

/// The run log's last line, split into its fields.
fn last_logged(bench: &Bench) -> Vec<String> {
    let text = fs::read_to_string(bench.scratch_dir().join("runs.log")).unwrap();
    text.lines().last().unwrap().split('\t').map(String::from).collect()
}

fn key(bench: &Bench) -> String {
    bench.scratch_dir().file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn a_case_reproduces_exactly_from_its_origin() {
    let bench = served();
    let (code, out, err) = reproduce(&bench, &[]);
    assert_eq!(code, 0, "{out}{err}");
    let lines = squeezed(&out);
    assert_eq!(lines.len(), 6, "{lines:?}");
    assert_eq!(lines[0], "fetch fan-hum 1 file, 29 bytes: 1 downloaded");
    assert!(lines[1].starts_with("run 2026-03-01-fan-hum, empty cache: done in 0 min "), "{lines:?}");
    assert_eq!(
        lines[2..],
        [
            "compare verdicts 2 of 2 the same",
            "compare tables 6 files: 6 identical, 0 equal to 9 digits, 0 different, 0 missing, 0 new",
            "compare figures rebuilt, not compared",
            "reproduced exactly",
        ]
    );
    assert!(!out.contains("== made-up step"), "{out}");
    let log = fs::read_to_string(bench.scratch_dir().join("runs").join(format!("{C}-1.log"))).unwrap();
    assert!(log.contains("== made-up step"), "{log}");
    let logged = last_logged(&bench);
    assert_eq!(logged[3..], ["fresh", "0", "reproduced exactly"]);
    let fresh = bench.scratch_dir().join("fresh");
    assert!(!fresh.exists() || fs::read_dir(&fresh).unwrap().next().is_none(), "an empty cache is left");
}

#[test]
fn a_failed_fetch_stops_before_the_run() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "datasets/fan-hum.json", |record| {
        record.as_object_mut().unwrap().remove("download_url");
    });
    remove(&bench.books.root, &format!("data/{FAN}"));
    bench.commit_all();
    let (code, out, err) = reproduce(&bench, &[]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(squeezed(&out).last().unwrap(), "not reproduced");
    assert!(!out.contains("run "), "{out}");
    assert!(!bench.scratch_dir().join("runs.log").exists());
}

#[test]
fn only_the_last_20_lines_of_a_failed_run_are_shown() {
    let bench = served();
    let (code, out, err) = reproduce(&bench, &[("EA_TEST_MAKE", "longfail")]);
    assert_eq!(code, 1, "{out}{err}");
    let lines = squeezed(&out);
    assert!(lines.contains(&"== line 11".to_string()), "{lines:?}");
    assert!(lines.contains(&"== line 30".to_string()), "{lines:?}");
    assert!(!lines.contains(&"== line 10".to_string()), "{lines:?}");
    let key = key(&bench);
    let n = lines.len();
    assert_eq!(
        lines[n - 3..],
        [
            format!("run the whole output: $XDG_CACHE_HOME/ea/{key}/runs/{C}-1.log"),
            format!("run kept the empty cache: $XDG_CACHE_HOME/ea/{key}/fresh/{C}-1"),
            "not reproduced".to_string(),
        ]
    );
    assert_eq!(lines[n - 4], "== line 30");
    let logged = last_logged(&bench);
    assert_eq!(logged[3..], ["fresh", "7", "not reproduced"]);
}

#[test]
fn a_changed_verdict_is_not_reproduced() {
    let bench = served();
    let (code, out, err) = reproduce(&bench, &[("EA_TEST_MAKE", "verdict")]);
    assert_eq!(code, 1, "{out}{err}");
    let lines = squeezed(&out);
    assert!(lines.contains(&"compare verdicts 1 of 2 the same".to_string()), "{lines:?}");
    assert_eq!(lines.last().unwrap(), "not reproduced");
    assert_eq!(last_logged(&bench)[5], "not reproduced");
}

#[test]
fn a_new_table_is_verdicts_reproduced_tables_differ() {
    let bench = served();
    let (code, out, err) = reproduce(&bench, &[("EA_TEST_MAKE", "new")]);
    assert_eq!(code, 3, "{out}{err}");
    assert_eq!(squeezed(&out).last().unwrap(), "verdicts reproduced, tables differ");
}

#[test]
fn outside_git_nothing_is_fetched() {
    let bench = bench("reproduce");
    let address = bench.serve(FAN);
    edit(&bench.books.root, "datasets/fan-hum.json", |record| record["download_url"] = json!(address));
    let (code, out, err) = reproduce(&bench, &[]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(err, "ea: reproduce: git cannot read HEAD here, so the results could not be compared\n");
    assert!(!bench.books.root.join("data").join(FAN).exists());
    assert!(!bench.scratch_dir().join("runs.log").exists());
}

#[test]
fn a_case_with_no_run_script_is_refused_before_the_fetch() {
    let bench = served();
    remove(&bench.books.root, &format!("cases/{C}/run.R"));
    let (code, out, err) = reproduce(&bench, &[]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(err, format!("ea: reproduce: cases/{C}/run.R: missing\n"));
    assert!(!bench.books.root.join("data").join(FAN).exists());
}

#[test]
fn without_rscript_nothing_is_fetched() {
    let bench = served();
    remove(&bench.tools.root, STAND_IN);
    let path = bench.path_with_git_alone();
    let (code, out, err) = reproduce(&bench, &[("PATH", &path)]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(err, "ea: reproduce: Rscript is not on PATH\n");
    assert!(!bench.books.root.join("data").join(FAN).exists());
}

#[test]
fn a_failed_run_names_no_cache_or_temporary_folder_whole() {
    let bench = served();
    let tmp = bench.tools.root.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let tmp = tmp.display().to_string();
    let (code, out, err) = reproduce(&bench, &[("EA_TEST_MAKE", "cachefail"), ("TMPDIR", &tmp)]);
    assert_eq!(code, 1, "{out}{err}");
    let key = key(&bench);
    // The cache's base is written as `$XDG_CACHE_HOME`; the rest stays as the run wrote it.
    let s = std::path::MAIN_SEPARATOR;
    assert!(out.contains(&format!("cannot open file $XDG_CACHE_HOME{s}ea{s}{key}{s}fresh{s}{C}-1/x.rds\n")), "{out}");
    // Unix only: on Windows the sh that stands in for R turns TMPDIR into a path of its own
    // (`/tmp/...`), which no R prints.
    if cfg!(unix) {
        assert!(out.contains("temporary file $TMPDIR/Rtmp1/y\n"), "{out}");
    }
}

/// A Windows that sets no `HOME`: the scratch lies under `USERPROFILE`, and a failed run writes that
/// folder as `~`, never whole.
#[cfg(windows)]
#[test]
fn a_failed_run_without_home_names_no_user_profile_whole() {
    let bench = served();
    let profile = bench.tools.root.join("profile");
    fs::create_dir_all(&profile).unwrap();
    let profile = profile.display().to_string();
    let env = [("EA_TEST_MAKE", "cachefail"), ("HOME", ""), ("XDG_CACHE_HOME", ""), ("USERPROFILE", profile.as_str())];
    let (code, out, err) = reproduce(&bench, &env);
    assert_eq!(code, 1, "{out}{err}");
    let key = key(&bench);
    let s = std::path::MAIN_SEPARATOR;
    assert!(out.contains(&format!("cannot open file ~{s}.cache{s}ea{s}{key}{s}fresh{s}{C}-1/x.rds\n")), "{out}");
}

#[test]
fn after_a_reproduce_compare_finds_its_run_in_the_log() {
    let bench = served();
    let (code, out, err) = reproduce(&bench, &[]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = bench.ea(&["compare", C, "--against", "last"], &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("runs.log"), "{out}");
}

#[test]
fn a_name_that_is_no_case_is_refused() {
    let bench = bench("reproduce");
    let (code, _, err) = bench.ea(&["reproduce", "fan-hum"], &[]);
    assert_eq!(code, 2);
    assert_eq!(err, "ea: reproduce: no case cases/fan-hum/\n");
}

#[test]
fn a_wrong_ea_json_is_refused_before_the_fetch() {
    let bench = served();
    edit(&bench.books.root, "ea.json", |top| top["kept"] = json!(["../x"]));
    let (code, out, _) = reproduce(&bench, &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.starts_with("ea.json: kept"), "{out}");
    assert!(!bench.books.root.join("data").join(FAN).exists());
}
