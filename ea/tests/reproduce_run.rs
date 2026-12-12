//! `ea run`: a case rebuilt with `Rscript cases/<id>/run.R` from the root. The stand-in `Rscript`
//! runs the fixture's `run.R` with `sh`; `EA_TEST_MAKE` picks what that rebuild does differently.
//! `ea` keeps the results from before in its scratch, under `last/`, and logs each run.

mod common;
use common::*;
use std::fs;
use std::path::Path;

const C: &str = "2026-03-01-fan-hum";

/// `ea run` with `args` and `env`. No absolute path may be printed.
fn run(bench: &Bench, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let mut all = vec!["run"];
    all.extend_from_slice(args);
    let (code, out, err) = bench.ea(&all, env);
    no_path_in(&(out.clone() + &err), &[&bench.books.root, &bench.tools.root]);
    (code, out, err)
}

/// The run log's lines, each split into its fields.
fn log_lines(bench: &Bench) -> Vec<Vec<String>> {
    let text = fs::read_to_string(bench.scratch_dir().join("runs.log")).unwrap();
    text.lines().map(|line| line.split('\t').map(String::from).collect()).collect()
}

/// The last line printed, squeezed.
fn last_line(out: &str) -> String {
    squeezed(out).last().cloned().unwrap_or_default()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn run_passes_the_output_through_and_logs_the_run() {
    let bench = bench("reproduce");
    let (code, out, err) = run(&bench, &[C], &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("== made-up step"), "{out}");
    assert!(last_line(&out).starts_with("run 2026-03-01-fan-hum, cached: done in 0 min"), "{out}");
    let log = log_lines(&bench);
    assert_eq!(log.len(), 1, "{log:?}");
    let line = &log[0];
    assert_eq!(line.len(), 5, "{line:?}");
    assert_eq!(line[0], C);
    assert!(line[1].len() == 20 && line[1].ends_with('Z') && line[1].as_bytes()[10] == b'T', "{line:?}");
    assert!(line[2].parse::<u64>().is_ok(), "{line:?}");
    assert_eq!((line[3].as_str(), line[4].as_str()), ("cached", "0"));
}

#[test]
fn run_keeps_the_results_from_before_in_last() {
    let bench = bench("reproduce");
    let last = bench.scratch_dir().join("last").join(C);
    put(&last, "out/stale.csv", "x\n1\n");
    let committed = read(&bench.books.root.join(format!("cases/{C}/out/means.csv")));
    let (code, out, err) = run(&bench, &[C], &[("EA_TEST_MAKE", "near")]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(read(&last.join("out/means.csv")), committed);
    assert!(last.join("case.json").is_file());
    assert!(last.join("out/parts/b.csv").is_file());
    assert!(last.join("figures/means.png").is_file());
    assert!(!last.join("out/stale.csv").exists());
    let (code, _, _) = run(&bench, &[C], &[]);
    assert_eq!(code, 0);
    assert!(read(&last.join("out/means.csv")).contains("3.250000005"));
}

#[test]
fn a_fresh_run_gets_an_empty_cache_of_its_own_and_removes_it() {
    let bench = bench("reproduce");
    let seen = bench.tools.root.join("seen");
    let seen_text = seen.display().to_string();
    let (code, out, err) = run(&bench, &[C, "--fresh"], &[("EA_TEST_SEEN", &seen_text)]);
    assert_eq!(code, 0, "{out}{err}");
    let fresh = bench.scratch_dir().join("fresh").join(format!("{C}-1"));
    assert_eq!(read(&seen), fresh.display().to_string());
    assert!(!fresh.exists());
    assert_eq!(log_lines(&bench)[0][3], "fresh");
    assert!(last_line(&out).starts_with("run 2026-03-01-fan-hum, empty cache: done in"), "{out}");
}

#[test]
fn a_failed_fresh_run_keeps_its_cache_and_the_next_takes_a_new_one() {
    let bench = bench("reproduce");
    let (code, out, _) = run(&bench, &[C, "--fresh"], &[("EA_TEST_MAKE", "fail")]);
    assert_eq!(code, 7, "{out}");
    let fresh = bench.scratch_dir().join("fresh");
    assert!(fresh.join(format!("{C}-1")).is_dir());
    let key = bench.scratch_dir().file_name().unwrap().to_string_lossy().into_owned();
    let kept = format!("kept the empty cache: $XDG_CACHE_HOME/ea/{key}/fresh/2026-03-01-fan-hum-1");
    assert!(squeezed(&out).iter().any(|line| line.ends_with(&kept)), "{out}");
    assert!(last_line(&out).starts_with("run 2026-03-01-fan-hum, empty cache: failed with exit code 7 after 0 min"), "{out}");
    let seen = bench.tools.root.join("seen");
    let seen_text = seen.display().to_string();
    let (code, out, _) = run(&bench, &[C, "--fresh"], &[("EA_TEST_SEEN", &seen_text)]);
    assert_eq!(code, 0, "{out}");
    // The run is given its cache as a path of the system, with its own separator.
    let tail = format!("fresh{}2026-03-01-fan-hum-2", std::path::MAIN_SEPARATOR);
    assert!(read(&seen).ends_with(&tail), "{}", read(&seen));
    assert!(fresh.join(format!("{C}-1")).is_dir());
    assert!(!fresh.join(format!("{C}-2")).exists());
    let log = log_lines(&bench);
    assert_eq!((log[0][3].as_str(), log[0][4].as_str()), ("fresh", "7"));
    assert_eq!((log[1][3].as_str(), log[1][4].as_str()), ("fresh", "0"));
}

#[test]
fn keep_keeps_the_cache_after_success() {
    let bench = bench("reproduce");
    let (code, out, _) = run(&bench, &[C, "--fresh", "--keep"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(bench.scratch_dir().join("fresh").join(format!("{C}-1")).is_dir());
}

#[test]
fn keep_without_fresh_is_a_wrong_command_line() {
    let bench = bench("reproduce");
    let (code, _, _) = run(&bench, &[C, "--keep"], &[]);
    assert_eq!(code, 2);
}

#[test]
fn a_case_without_run_r_is_refused() {
    let bench = bench("reproduce");
    let (code, _, err) = run(&bench, &["2026-03-02-belt-wear"], &[]);
    assert_eq!(code, 1);
    assert_eq!(err, "ea: run: cases/2026-03-02-belt-wear/run.R: missing\n");
}

#[test]
fn no_case_by_that_name_is_a_wrong_command_line() {
    let bench = bench("reproduce");
    let (code, _, err) = run(&bench, &["no-such"], &[]);
    assert_eq!(code, 2);
    assert_eq!(err, "ea: run: no case cases/no-such/\n");
}

#[test]
fn rscript_that_cannot_start_writes_no_log_line() {
    let bench = bench("reproduce");
    let empty = bench.tools.root.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let (code, _, err) = run(&bench, &[C, "--fresh"], &[("PATH", &empty.display().to_string())]);
    assert_eq!(code, 1);
    assert!(err.starts_with("ea: run: Rscript cannot be started"), "{err}");
    assert!(!bench.scratch_dir().join("runs.log").exists());
    assert!(!bench.scratch_dir().join("fresh").join(format!("{C}-1")).exists());
}

#[test]
fn the_scratch_is_named_by_the_root() {
    let bench = bench("reproduce");
    let (code, _, _) = run(&bench, &[C], &[]);
    assert_eq!(code, 0);
    assert!(bench.scratch_dir().join("runs.log").is_file());
    let folders: Vec<_> = fs::read_dir(bench.tools.root.join("cache/ea")).unwrap().collect();
    assert_eq!(folders.len(), 1);
}

#[test]
fn a_case_name_with_a_trailing_slash_is_the_case() {
    let bench = bench("reproduce");
    let (code, out, err) = run(&bench, &["2026-03-01-fan-hum/"], &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(log_lines(&bench)[0][0], C);
}

#[test]
fn a_case_name_that_is_not_one_folder_is_refused_and_touches_nothing() {
    let bench = bench("reproduce");
    let case_json = bench.books.root.join(format!("cases/{C}/case.json"));
    let before = read(&case_json);
    for name in ["../cases/2026-03-01-fan-hum", "x/../2026-03-01-fan-hum", "./2026-03-01-fan-hum"] {
        let (code, _, err) = run(&bench, &[name], &[]);
        assert_eq!(code, 2, "{name}");
        assert_eq!(err, format!("ea: run: {name}: a case is named by its folder under cases/, one name\n"));
    }
    assert_eq!(read(&case_json), before);
    assert!(!bench.scratch_dir().exists());
}
