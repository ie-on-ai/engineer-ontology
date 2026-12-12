//! `ea compare`: a case's results now against the committed ones (`head`) or against those from
//! before its last run (`last`), the verdicts first, with one of four results; against `last` the
//! figures too, byte for byte. The fixture's `run.R` writes exactly what is committed unless
//! `EA_TEST_MAKE` asks for a difference.

mod common;
use common::*;
use std::fs;

const C: &str = "2026-03-01-fan-hum";

/// The tables line, at 9 digits.
fn tables(n: usize, identical: usize, equal: usize, different: usize, missing: usize, new: usize) -> String {
    format!(
        "compare tables {n} files: {identical} identical, {equal} equal to 9 digits, {different} different, {missing} missing, {new} new"
    )
}

/// The figures line, against `last`.
fn figures(n: usize, identical: usize, different: usize, missing: usize, new: usize) -> String {
    let files = if n == 1 { "file" } else { "files" };
    format!("compare figures {n} {files}: {identical} identical, {different} different, {missing} missing, {new} new")
}

/// A bench whose copy is a git checkout with everything committed.
fn committed() -> Bench {
    let bench = bench("reproduce");
    bench.commit_all();
    bench
}

/// Runs `ea` with `args`; nothing it prints may hold an absolute path.
fn ea_on(bench: &Bench, args: &[&str], env: &[(&str, &str)]) -> (i32, Vec<String>, String) {
    let (code, out, err) = bench.ea(args, env);
    no_path_in(&(out.clone() + &err), &[&bench.books.root, &bench.tools.root]);
    (code, squeezed(&out), err)
}

/// `ea run C`, which must succeed, with `make` as `EA_TEST_MAKE` when given.
fn rebuild(bench: &Bench, make: Option<&str>) {
    let env: Vec<(&str, &str)> = make.map(|make| ("EA_TEST_MAKE", make)).into_iter().collect();
    let (code, out, err) = ea_on(bench, &["run", C], &env);
    assert_eq!(code, 0, "{out:?}{err}");
}

/// `ea compare C` with `args` after it.
fn compare(bench: &Bench, args: &[&str]) -> (i32, Vec<String>, String) {
    let mut all = vec!["compare", C];
    all.extend_from_slice(args);
    ea_on(bench, &all, &[])
}

fn case_file(bench: &Bench, rel: &str) -> std::path::PathBuf {
    bench.books.root.join("cases").join(C).join(rel)
}

#[test]
fn a_rebuild_that_matches_is_reproduced_exactly() {
    let bench = committed();
    rebuild(&bench, None);
    let (code, lines, err) = compare(&bench, &[]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines, ["compare verdicts 2 of 2 the same".to_string(), tables(6, 6, 0, 0, 0, 0), "reproduced exactly".to_string()]);
}

#[test]
fn without_a_run_in_the_log_rewriting_is_not_checked() {
    let bench = committed();
    let (code, lines, err) = compare(&bench, &[]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines[0], "compare runs.log no run of this case in the log: not checked for being rewritten");
    assert_eq!(lines.last().unwrap(), "reproduced exactly");
}

#[test]
fn a_last_digit_differs_at_9_and_is_equal_at_8() {
    let bench = committed();
    rebuild(&bench, Some("near"));
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 3, "{lines:?}");
    assert_eq!(
        lines,
        [
            "compare verdicts 2 of 2 the same".to_string(),
            tables(6, 5, 0, 1, 0, 0),
            "different out/means.csv row 2, column mean: 3.250000005 against 3.25; largest relative difference 1.5e-9".to_string(),
            "verdicts reproduced, tables differ".to_string(),
        ]
    );
    let (code, lines, _) = compare(&bench, &["--digits", "8"]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(lines[1], "compare tables 6 files: 5 identical, 1 equal to 8 digits, 0 different, 0 missing, 0 new");
    assert_eq!(lines.last().unwrap(), "reproduced");
}

#[test]
fn a_changed_verdict_is_not_reproduced() {
    let bench = committed();
    rebuild(&bench, Some("verdict"));
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 1, "{lines:?}");
    assert_eq!(lines[0], "compare verdicts 1 of 2 the same");
    assert!(lines.contains(&"different out/verdict-H2.csv row 1, column verdict: refuted against cannot_tell".to_string()), "{lines:?}");
    assert_eq!(lines.last().unwrap(), "not reproduced");
}

#[test]
fn a_file_the_run_did_not_write_is_missing() {
    let bench = committed();
    make_old(&bench.books.root, &format!("cases/{C}/out/means.csv"));
    rebuild(&bench, Some("skip"));
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 1, "{lines:?}");
    assert_eq!(
        lines,
        [
            "compare verdicts 2 of 2 the same".to_string(),
            tables(6, 5, 0, 0, 1, 0),
            "missing out/means.csv not rewritten by the last run".to_string(),
            "not reproduced".to_string(),
        ]
    );
}

#[test]
fn a_removed_file_is_missing() {
    let bench = committed();
    rebuild(&bench, None);
    fs::remove_file(case_file(&bench, "out/means.csv")).unwrap();
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 1, "{lines:?}");
    assert_eq!(lines[1], tables(6, 5, 0, 0, 1, 0));
    assert_eq!(lines[2], "missing out/means.csv");
    assert_eq!(lines.last().unwrap(), "not reproduced");
}

#[test]
fn a_removed_verdict_file_is_a_verdict_that_differs() {
    let bench = committed();
    rebuild(&bench, None);
    fs::remove_file(case_file(&bench, "out/verdict-H2.csv")).unwrap();
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 1, "{lines:?}");
    assert_eq!(lines[0], "compare verdicts 1 of 2 the same");
    assert_eq!(lines.last().unwrap(), "not reproduced");
}

#[test]
fn a_new_file_means_tables_differ() {
    let bench = committed();
    rebuild(&bench, Some("new"));
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 3, "{lines:?}");
    assert_eq!(lines[1], "compare tables 7 files: 6 identical, 0 equal to 9 digits, 0 different, 0 missing, 1 new");
    assert_eq!(lines[2], "new out/extra.csv");
    assert_eq!(lines.last().unwrap(), "verdicts reproduced, tables differ");
}

#[test]
fn a_file_git_ignores_is_left_out_against_head() {
    let bench = committed();
    rebuild(&bench, None);
    put(&bench.books.root, &format!("cases/{C}/out/scratch-1.txt"), "left by a script\n");
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(lines[1], tables(6, 6, 0, 0, 0, 0));
}

#[test]
fn case_json_is_compared() {
    let bench = committed();
    rebuild(&bench, None);
    let path = case_file(&bench, "case.json");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text + " ").unwrap();
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 3, "{lines:?}");
    assert!(lines.contains(&"different case.json the bytes differ".to_string()), "{lines:?}");
}

#[test]
fn a_table_in_a_subfolder_is_compared() {
    let bench = committed();
    rebuild(&bench, None);
    fs::write(case_file(&bench, "out/parts/b.csv"), "part,count\nb,41\n").unwrap();
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 3, "{lines:?}");
    assert!(
        lines.contains(&"different out/parts/b.csv row 1, column count: 41 against 40; largest relative difference 2.4e-2".to_string()),
        "{lines:?}"
    );
}

#[test]
fn a_verdict_file_without_its_columns_is_a_verdict_that_differs() {
    let bench = committed();
    rebuild(&bench, None);
    fs::write(case_file(&bench, "out/verdict-H1.csv"), "hyp,verdict\nH1,supported\n").unwrap();
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 1, "{lines:?}");
    assert_eq!(lines[0], "compare verdicts 1 of 2 the same");
    assert!(lines.contains(&"different out/verdict-H1.csv the header differs".to_string()), "{lines:?}");
    assert_eq!(lines.last().unwrap(), "not reproduced");
}

#[test]
fn two_runs_compared_against_last() {
    let bench = committed();
    rebuild(&bench, None);
    rebuild(&bench, Some("near"));
    let (code, lines, _) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 3, "{lines:?}");
    assert_eq!(lines.last().unwrap(), "verdicts reproduced, tables differ");
}

#[test]
fn against_last_the_figures_are_compared_byte_for_byte() {
    let bench = committed();
    rebuild(&bench, None);
    rebuild(&bench, None);
    let (code, lines, err) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(
        lines,
        [
            "compare verdicts 2 of 2 the same".to_string(),
            tables(6, 6, 0, 0, 0, 0),
            figures(2, 2, 0, 0, 0),
            "reproduced exactly".to_string()
        ]
    );
}

#[test]
fn a_figure_that_differs_from_the_last_run_is_named_and_takes_away_exactly() {
    let bench = committed();
    rebuild(&bench, None);
    rebuild(&bench, Some("legend"));
    let (code, lines, _) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(
        lines,
        [
            "compare verdicts 2 of 2 the same".to_string(),
            tables(6, 6, 0, 0, 0, 0),
            figures(2, 1, 1, 0, 0),
            "different figures/means.png the bytes differ".to_string(),
            "reproduced".to_string(),
        ]
    );
}

#[test]
fn a_figure_the_last_run_did_not_draw_is_missing_and_the_results_still_reproduce() {
    let bench = committed();
    rebuild(&bench, None);
    make_old(&bench.books.root, &format!("cases/{C}/figures/parts.png"));
    rebuild(&bench, Some("nofigure"));
    let (code, lines, _) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(
        lines[1..],
        [
            tables(6, 6, 0, 0, 0, 0),
            figures(2, 1, 0, 1, 0),
            "missing figures/parts.png not rewritten by the last run".to_string(),
            "reproduced".to_string(),
        ]
    );
}

#[test]
fn against_head_the_figures_are_not_compared() {
    let bench = committed();
    rebuild(&bench, Some("legend"));
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(lines, ["compare verdicts 2 of 2 the same".to_string(), tables(6, 6, 0, 0, 0, 0), "reproduced exactly".to_string()]);
}

#[test]
fn a_copy_made_before_figures_were_kept_does_not_compare_them() {
    let bench = committed();
    rebuild(&bench, None);
    rebuild(&bench, Some("legend"));
    fs::remove_dir_all(bench.scratch_dir().join("last").join(C).join("figures")).unwrap();
    let (code, lines, _) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(
        lines[1..],
        [
            tables(6, 6, 0, 0, 0, 0),
            "compare figures not in the copy from before the last run: not compared".to_string(),
            "reproduced exactly".to_string(),
        ]
    );
}

#[test]
fn a_figure_ea_json_keeps_is_left_out_against_last() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "ea.json", |top| top["kept"] = serde_json::json!(["figures/parts.png"]));
    bench.commit_all();
    rebuild(&bench, None);
    rebuild(&bench, Some("nofigure"));
    let (code, lines, _) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(
        lines[1..],
        [
            tables(6, 6, 0, 0, 0, 0),
            figures(1, 1, 0, 0, 0),
            "compare kept 1 file ea.json keeps: not rebuilt, not compared".to_string(),
            "reproduced exactly".to_string(),
        ]
    );
}

#[test]
fn outside_git_the_default_is_last() {
    let bench = bench("reproduce");
    rebuild(&bench, None);
    let (code, lines, err) = compare(&bench, &[]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(lines.last().unwrap(), "reproduced exactly");
}

#[test]
fn head_outside_git_stops() {
    let bench = bench("reproduce");
    let (code, lines, err) = compare(&bench, &["--against", "head"]);
    assert_eq!(code, 1, "{lines:?}");
    assert_eq!(err, "ea: compare: git cannot read HEAD here: use --against last\n");
}

#[test]
fn last_without_a_copy_stops() {
    let bench = committed();
    let (code, lines, err) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 1, "{lines:?}");
    assert!(err.starts_with("ea: compare: no copy from before a run"), "{err}");
}

#[test]
fn digits_out_of_range_is_a_wrong_command_line() {
    let bench = committed();
    let (code, _, _) = compare(&bench, &["--digits", "0"]);
    assert_eq!(code, 2);
}

#[test]
fn no_case_by_that_name_is_a_wrong_command_line() {
    let bench = committed();
    let (code, _, err) = ea_on(&bench, &["compare", "no-such"], &[]);
    assert_eq!(code, 2);
    assert_eq!(err, "ea: compare: no case cases/no-such/\n");
}

// Unix only: the fixture's run.R ends ea with `kill -KILL "$PPID"`, which the sh that stands in
// for R on Windows cannot do to a Windows process.
#[cfg(unix)]
#[test]
fn a_second_run_that_did_not_end_is_not_reproduced() {
    let bench = committed();
    rebuild(&bench, None);
    // The first run wrote its files after it started: its start goes back before their times.
    for rel in ["case.json", "out/means.csv", "out/notes.txt", "out/parts/b.csv", "out/verdict-H1.csv", "out/verdict-H2.csv"] {
        make_old(&bench.books.root, &format!("cases/{C}/{rel}"));
    }
    let log = bench.scratch_dir().join("runs.log");
    let text = fs::read_to_string(&log).unwrap();
    let mut fields: Vec<&str> = text.trim_end().split('\t').collect();
    fields[1] = "2001-01-01T00:00:00Z";
    fs::write(&log, fields.join("\t") + "\n").unwrap();
    // The second run is ended with ea itself, before it writes anything or logs a line.
    let (code, _, _) = bench.ea(&["run", C], &[("EA_TEST_MAKE", "killed")]);
    assert_ne!(code, 0);
    let (code, lines, _) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 1, "{lines:?}");
    assert_eq!(lines[0], "compare runs.log the last run of this case did not end: it has no line in the log");
    assert!(lines.contains(&"missing out/means.csv not rewritten by the last run".to_string()), "{lines:?}");
    assert_eq!(lines.last().unwrap(), "not reproduced");
}

#[test]
fn a_run_that_failed_is_said() {
    let bench = committed();
    let (code, _, _) = bench.ea(&["run", C], &[("EA_TEST_MAKE", "fail")]);
    assert_eq!(code, 7);
    let (_, lines, _) = compare(&bench, &[]);
    assert_eq!(lines[0], "compare runs.log the last run of this case ended with exit code 7");
}

#[test]
fn an_unchanged_verdict_file_without_its_columns_is_the_same() {
    let bench = committed();
    rebuild(&bench, None);
    let summary = "part,count\nb,40\n";
    put(&bench.books.root, &format!("cases/{C}/out/verdict-summary.csv"), summary);
    put(&bench.scratch_dir().join("last").join(C), "out/verdict-summary.csv", summary);
    let (code, lines, _) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(lines[0], "compare verdicts 3 of 3 the same");
    assert_eq!(lines.last().unwrap(), "reproduced exactly");
}

#[test]
fn a_cell_holding_a_path_is_not_printed_whole() {
    let bench = committed();
    rebuild(&bench, None);
    let cell = bench.books.root.join("data").display().to_string();
    fs::write(case_file(&bench, "out/parts/b.csv"), format!("part,count\nb,{cell}\n")).unwrap();
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 3, "{lines:?}");
    // The root is written as `.`; the rest of the cell stays as the run wrote it.
    let shown = format!("different out/parts/b.csv row 1, column count: .{}data against 40", std::path::MAIN_SEPARATOR);
    assert!(lines.contains(&shown), "{lines:?}");
}

#[test]
fn a_case_name_with_a_trailing_slash_is_the_case() {
    let bench = committed();
    let (code, lines, _) = ea_on(&bench, &["compare", "2026-03-01-fan-hum/"], &[]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(lines.last().unwrap(), "reproduced exactly");
}

#[test]
fn a_case_name_that_is_not_one_folder_is_refused() {
    let bench = committed();
    let (code, _, err) = ea_on(&bench, &["compare", "../cases/2026-03-01-fan-hum"], &[]);
    assert_eq!(code, 2);
    assert_eq!(err, "ea: compare: ../cases/2026-03-01-fan-hum: a case is named by its folder under cases/, one name\n");
}

/// A committed bench whose case holds a saved look-up, `out/lookup-like.txt`, that `run.R` never
/// writes, and whose `ea.json` keeps what `kept` lists.
fn with_a_saved_lookup(kept: Option<serde_json::Value>) -> Bench {
    let bench = bench("reproduce");
    let saved = format!("cases/{C}/out/lookup-like.txt");
    put(&bench.books.root, &saved, "made up: what the look-up showed before the context\n");
    make_old(&bench.books.root, &saved);
    if let Some(kept) = kept {
        edit(&bench.books.root, "ea.json", |top| top["kept"] = kept);
    }
    bench.commit_all();
    bench
}

#[test]
fn without_kept_a_saved_lookup_is_missing() {
    let bench = with_a_saved_lookup(None);
    rebuild(&bench, None);
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 1, "{lines:?}");
    assert_eq!(
        lines[1..],
        [tables(7, 6, 0, 0, 1, 0), "missing out/lookup-like.txt not rewritten by the last run".to_string(), "not reproduced".to_string()]
    );
}

#[test]
fn a_file_the_cases_keep_is_neither_compared_nor_missing() {
    let bench = with_a_saved_lookup(Some(serde_json::json!(["out/lookup-*.txt"])));
    let kept = "compare kept 1 file ea.json keeps: not rebuilt, not compared".to_string();
    rebuild(&bench, None);
    let (code, lines, err) = compare(&bench, &[]);
    assert_eq!(code, 0, "{lines:?}{err}");
    assert_eq!(
        lines,
        ["compare verdicts 2 of 2 the same".to_string(), tables(6, 6, 0, 0, 0, 0), kept.clone(), "reproduced exactly".to_string()]
    );
    rebuild(&bench, None);
    let (code, lines, _) = compare(&bench, &["--against", "last"]);
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(lines[1..], [tables(6, 6, 0, 0, 0, 0), figures(2, 2, 0, 0, 0), kept, "reproduced exactly".to_string()]);
}

#[test]
fn verdicts_and_case_json_are_compared_whatever_is_kept() {
    let bench = with_a_saved_lookup(Some(serde_json::json!(["out/verdict-*.csv", "case.json", "out/lookup-*.txt"])));
    rebuild(&bench, Some("verdict"));
    let (code, lines, _) = compare(&bench, &[]);
    assert_eq!(code, 1, "{lines:?}");
    assert_eq!(
        lines[..3],
        [
            "compare verdicts 1 of 2 the same".to_string(),
            tables(6, 5, 0, 1, 0, 0),
            "compare kept 1 file ea.json keeps: not rebuilt, not compared".to_string()
        ]
    );
}

#[test]
fn kept_lists_paths_inside_a_case() {
    for bad in [
        serde_json::json!(["../out/x.txt"]),
        serde_json::json!(["/out/x.txt"]),
        serde_json::json!(["out/x.txt", 3]),
        serde_json::json!("out/x.txt"),
    ] {
        let bench = with_a_saved_lookup(Some(bad.clone()));
        let (code, lines, err) = compare(&bench, &[]);
        assert_eq!((code, err.as_str()), (1, ""), "{bad}");
        assert_eq!(lines.len(), 1, "{bad}: {lines:?}");
        assert!(lines[0].starts_with("ea.json: kept"), "{bad}: {lines:?}");
    }
}
