//! `ea compare`: a case's results now against a reference, the verdicts first.
//!
//! The reference is the committed version (`head`, read through git) or the copy `ea run` made
//! before its last run of the case (`last`). What is compared is every file under the case's
//! `out/` except `session-info.txt`, and `case.json`, each named from the case's folder.
//!
//! Against `last` the files under the case's `figures/` are compared too, byte for byte: both
//! runs were made on this machine by this `ea`. A figure that is not the same is named and takes
//! away `exactly`, and no more, since the numbers it is drawn from are in the tables. Against
//! `head` figures are not compared: they may have been drawn on another machine.
//!
//! Since nothing clears `out/` before a rebuild, a table the rebuild failed to write would keep
//! its old bytes. So a file that the last run of the case did not write, by its modification
//! time against the run's start in the run log, counts as missing.
//!
//! A file the repository's `ea.json` lists under `kept` is a case's own and no run writes it, as
//! the look-up saved before a case's context. It is neither compared nor counted, only said. The
//! verdict files and `case.json` are compared whatever `kept` lists.

use crate::scratch;
use crate::text::line;
use clap::ValueEnum;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

#[derive(Clone, Copy, PartialEq, ValueEnum)]
pub enum Against {
    /// The version committed in git.
    Head,
    /// The copy made before the case's last `ea run`; the figures are compared too.
    Last,
}

/// What a compared file turned out to be.
enum Seen {
    Identical,
    Equal,
    Different(String),
    /// In the reference and not now, or (true) now but not written by the last run.
    Missing(bool),
    New,
}

/// The figures of the reference: none against `head`; against `last`, the copy's, unless the copy
/// was made before `ea run` kept figures.
enum Figures {
    NotCompared,
    NotInTheCopy,
    Compared(BTreeMap<String, Vec<u8>>),
}

/// Each compared file, by its path from the case's folder, and what it turned out to be.
type Judged = Vec<(String, Seen)>;

/// Why a comparison cannot be made.
pub enum Refused {
    /// The scratch is not known.
    Scratch(String),
    NoHead,
    NoLast(String),
    /// The path, and what git said, tidied.
    CannotShow(String, String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Refused::Scratch(what) => write!(f, "{what}"),
            Refused::NoHead => write!(f, "git cannot read HEAD here"),
            Refused::NoLast(case) => write!(f, "no copy from before a run of {case}"),
            Refused::CannotShow(path, said) => write!(f, "git cannot show {path}: {said}"),
        }
    }
}

/// What a comparison came to: the verdicts line, the tables line and a line for each file that
/// is not the same; the result; and its exit code.
pub struct Outcome {
    pub lines: String,
    pub result: &'static str,
    pub code: u8,
}

/// `ea compare CASE [--against head|last] [--digits N]`.
pub fn run(root: &Path, given: &str, against: Option<Against>, digits: u32) -> ExitCode {
    let Some(case) = crate::datafiles::one_name(given) else {
        eprintln!("ea: compare: {given}: a case is named by its folder under cases/, one name");
        return ExitCode::from(2);
    };
    if !root.join("cases").join(case).is_dir() {
        eprintln!("ea: compare: no case cases/{case}/");
        return ExitCode::from(2);
    }
    let mut problems = Vec::new();
    let kept = crate::eajson::read(root, &mut problems).kept;
    if !problems.is_empty() {
        return crate::report(problems);
    }
    let scratch = match scratch::of(root) {
        Ok(scratch) => scratch,
        Err(what) => {
            eprintln!("ea: compare: {what}");
            return ExitCode::from(1);
        }
    };
    let committed_out = head_files(root, case).is_some_and(|paths| paths.iter().any(|path| path.starts_with("out/")));
    let against = against.unwrap_or(if committed_out { Against::Head } else { Against::Last });
    let (started, said) = last_start(&scratch, case);
    let outcome = match outcome(root, case, against, digits, started, &kept) {
        Ok(outcome) => outcome,
        Err(refused) => {
            let hint = match &refused {
                Refused::NoHead => ": use --against last".to_string(),
                Refused::NoLast(case) => format!(": run ea run {case} first"),
                Refused::Scratch(_) | Refused::CannotShow(..) => String::new(),
            };
            eprintln!("ea: compare: {refused}{hint}");
            return ExitCode::from(1);
        }
    };
    let mut out = String::new();
    if let Some(said) = said {
        out.push_str(&line("compare", "runs.log", &said));
    }
    out.push_str(&outcome.lines);
    out.push_str(outcome.result);
    out.push('\n');
    crate::say(&out);
    ExitCode::from(outcome.code)
}

/// Compares a case's results now with the reference, and against `last` its figures too. A file
/// the run that started at `started` did not write counts as missing; with no start, nothing is
/// checked for being rewritten. A file that `kept` lists is left out on both sides, and said,
/// unless it is a verdict file or `case.json`.
pub fn outcome(root: &Path, case: &str, against: Against, digits: u32, started: Option<u64>, kept: &[String]) -> Result<Outcome, Refused> {
    let folder = root.join("cases").join(case);
    let (reference, figures_then): (BTreeMap<String, Vec<u8>>, Figures) = match against {
        Against::Head => {
            let paths = head_files(root, case).ok_or(Refused::NoHead)?;
            let mut files = BTreeMap::new();
            for path in paths {
                match committed(root, case, &path) {
                    Ok(bytes) => {
                        files.insert(path, bytes);
                    }
                    Err(said) => return Err(Refused::CannotShow(path, crate::datafiles::tidy(said.trim(), root, None))),
                }
            }
            (files, Figures::NotCompared)
        }
        Against::Last => {
            let last = scratch::of(root).map_err(Refused::Scratch)?.last(case);
            if !last.is_dir() {
                return Err(Refused::NoLast(case.to_string()));
            }
            let read = |files: BTreeMap<String, PathBuf>| -> BTreeMap<String, Vec<u8>> {
                files.into_iter().filter_map(|(key, path)| Some((key, fs::read(path).ok()?))).collect()
            };
            let figures =
                if last.join(crate::run::FIGURES).is_dir() { Figures::Compared(read(figures_under(&last))) } else { Figures::NotInTheCopy };
            (read(files_under(&last)), figures)
        }
    };
    let mut now = files_under(&folder);
    if against == Against::Head {
        let candidates: Vec<String> = now.keys().filter(|key| !reference.contains_key(*key)).cloned().collect();
        for key in ignored(root, case, &candidates) {
            now.remove(&key);
        }
    }
    let mut figures_now = if matches!(figures_then, Figures::Compared(_)) { figures_under(&folder) } else { BTreeMap::new() };

    let (mut reference, mut figures_then) = (reference, figures_then);
    let keeps = |key: &String| crate::eajson::is_kept(kept, key) && !is_verdict_file(key) && key != "case.json";
    let figure_keys: Vec<&String> = match &figures_then {
        Figures::Compared(files) => files.keys().chain(figures_now.keys()).collect(),
        Figures::NotCompared | Figures::NotInTheCopy => Vec::new(),
    };
    let kept_keys: BTreeSet<String> = reference.keys().chain(now.keys()).chain(figure_keys).filter(|key| keeps(key)).cloned().collect();
    for key in &kept_keys {
        reference.remove(key);
        now.remove(key);
        figures_now.remove(key);
        if let Figures::Compared(files) = &mut figures_then {
            files.remove(key);
        }
    }

    let mut out = String::new();
    let not_rewritten = |path: &Path| {
        started.is_some_and(|start| {
            let written = fs::metadata(path).and_then(|meta| meta.modified()).ok();
            let secs = written.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map(|since| since.as_secs());
            secs.is_some_and(|secs| secs < start)
        })
    };
    let (seen, now_bytes) = judge(&reference, &now, Some(digits), root, &not_rewritten);
    let figures_seen = match &figures_then {
        Figures::Compared(then) => Some(judge(then, &figures_now, None, root, &not_rewritten).0),
        Figures::NotCompared | Figures::NotInTheCopy => None,
    };

    let (same, all) = verdicts(&seen, &reference, &now_bytes);
    let identical = count(&seen, |s| matches!(s, Seen::Identical));
    let equal = count(&seen, |s| matches!(s, Seen::Equal));
    let different = count(&seen, |s| matches!(s, Seen::Different(_)));
    let missing = count(&seen, |s| matches!(s, Seen::Missing(_)));
    let new = count(&seen, |s| matches!(s, Seen::New));
    out.push_str(&line("compare", "verdicts", &format!("{same} of {all} the same")));
    out.push_str(&line(
        "compare",
        "tables",
        &format!(
            "{} files: {identical} identical, {equal} equal to {digits} digits, {different} different, {missing} missing, {new} new",
            seen.len()
        ),
    ));
    match (&figures_then, &figures_seen) {
        (Figures::NotInTheCopy, _) => out.push_str(&line("compare", "figures", "not in the copy from before the last run: not compared")),
        (_, Some(figures)) => {
            let files = crate::text::counted(figures.len(), "file", "files");
            let figure_count = |pick: fn(&Seen) -> bool| count(figures, pick);
            out.push_str(&line(
                "compare",
                "figures",
                &format!(
                    "{files}: {} identical, {} different, {} missing, {} new",
                    figure_count(|s| matches!(s, Seen::Identical)),
                    figure_count(|s| matches!(s, Seen::Different(_))),
                    figure_count(|s| matches!(s, Seen::Missing(_))),
                    figure_count(|s| matches!(s, Seen::New)),
                ),
            ));
        }
        _ => {}
    }
    if !kept_keys.is_empty() {
        let files = crate::text::counted(kept_keys.len(), "file", "files");
        out.push_str(&line("compare", "kept", &format!("{files} ea.json keeps: not rebuilt, not compared")));
    }
    for (key, judged) in seen.iter().chain(figures_seen.iter().flatten()) {
        match judged {
            Seen::Different(detail) => out.push_str(&line("different", key, detail)),
            Seen::Missing(false) => out.push_str(&line("missing", key, "")),
            Seen::Missing(true) => out.push_str(&line("missing", key, "not rewritten by the last run")),
            Seen::New => out.push_str(&line("new", key, "")),
            Seen::Identical | Seen::Equal => {}
        }
    }
    let figures_differ = figures_seen.iter().flatten().any(|(_, judged)| !matches!(judged, Seen::Identical));
    let (result, code) = if same < all || missing > 0 {
        ("not reproduced", 1)
    } else if identical == seen.len() && !figures_differ {
        ("reproduced exactly", 0)
    } else if different > 0 || new > 0 {
        ("verdicts reproduced, tables differ", 3)
    } else {
        ("reproduced", 0)
    };
    Ok(Outcome { lines: out, result, code })
}

/// When the case's last run started, and what to say of it. The start is the later of the run
/// log's last line for the case and the stamp `ea run` leaves when it replaces `last/<case>/`; a
/// stamp later than the log means a run that never reached it. None when neither is there, and
/// then nothing is checked for being rewritten.
fn last_start(scratch: &scratch::Scratch, case: &str) -> (Option<u64>, Option<String>) {
    let logged = scratch.last_run_of(case);
    let stamp = fs::read_to_string(scratch.last(case).join(crate::run::STARTED)).ok().and_then(|text| crate::clock::secs_of(text.trim()));
    match (logged, stamp) {
        (None, None) => (None, Some("no run of this case in the log: not checked for being rewritten".to_string())),
        (logged, Some(stamp)) if logged.as_ref().is_none_or(|run| stamp > run.start) => {
            (Some(stamp), Some("the last run of this case did not end: it has no line in the log".to_string()))
        }
        (Some(run), _) if run.exit != 0 => (Some(run.start), Some(format!("the last run of this case ended with exit code {}", run.exit))),
        (Some(run), _) => (Some(run.start), None),
        (None, Some(stamp)) => (Some(stamp), None),
    }
}

/// Each file on either side, judged: `identical`; `equal`, for a CSV table when `digits` is
/// given; `different`; `missing`, or not rewritten by the last run as `not_rewritten` says; or
/// `new`. With the bytes now of each file that could be read.
fn judge(
    reference: &BTreeMap<String, Vec<u8>>,
    now: &BTreeMap<String, PathBuf>,
    digits: Option<u32>,
    root: &Path,
    not_rewritten: &dyn Fn(&Path) -> bool,
) -> (Judged, BTreeMap<String, Vec<u8>>) {
    let keys: BTreeSet<&String> = reference.keys().chain(now.keys()).collect();
    let mut seen = Vec::new();
    let mut now_bytes = BTreeMap::new();
    for key in keys {
        let judged = match (reference.get(key), now.get(key)) {
            (Some(_), None) => Seen::Missing(false),
            (None, Some(path)) => {
                if let Ok(bytes) = fs::read(path) {
                    now_bytes.insert(key.clone(), bytes);
                }
                Seen::New
            }
            (Some(_), Some(path)) if not_rewritten(path) => Seen::Missing(true),
            (Some(then), Some(path)) => match fs::read(path) {
                Err(_) => Seen::Missing(false),
                Ok(bytes) => {
                    let judged = if bytes == *then {
                        Seen::Identical
                    } else if let Some(digits) = digits.filter(|_| key.ends_with(".csv")) {
                        match csv_equal(&bytes, then, digits) {
                            Ok(()) => Seen::Equal,
                            Err(detail) => Seen::Different(crate::datafiles::tidy(&detail, root, None)),
                        }
                    } else {
                        Seen::Different("the bytes differ".to_string())
                    };
                    now_bytes.insert(key.clone(), bytes);
                    judged
                }
            },
            (None, None) => continue,
        };
        seen.push((key.clone(), judged));
    }
    (seen, now_bytes)
}

/// How many of the judged files `pick` picks.
fn count(seen: &[(String, Seen)], pick: fn(&Seen) -> bool) -> usize {
    seen.iter().filter(|(_, judged)| pick(judged)).count()
}

/// The verdicts that are the same, and all verdicts, over every `out/verdict-*.csv` on either
/// side. A side gives no verdicts when the file is missing there, or has no `hypothesis` or
/// `verdict` column; a file that gives none on either side counts as one verdict that differs.
fn verdicts(seen: &[(String, Seen)], reference: &BTreeMap<String, Vec<u8>>, now: &BTreeMap<String, Vec<u8>>) -> (usize, usize) {
    let (mut same, mut all) = (0, 0);
    for (key, judged) in seen {
        if !is_verdict_file(key) {
            continue;
        }
        let then = reference.get(key).and_then(|bytes| verdicts_of(bytes));
        let here = if matches!(judged, Seen::Missing(_)) { None } else { now.get(key).and_then(|bytes| verdicts_of(bytes)) };
        if then.is_none() && here.is_none() {
            // Neither side reads as verdicts: the file is one verdict, the same when its bytes are.
            all += 1;
            same += usize::from(matches!(judged, Seen::Identical));
            continue;
        }
        let hypotheses: BTreeSet<&String> = then.iter().chain(here.iter()).flat_map(|side| side.keys()).collect();
        for hypothesis in hypotheses {
            all += 1;
            let said = |side: &Option<BTreeMap<String, String>>| side.as_ref().and_then(|side| side.get(hypothesis).cloned());
            if said(&then).is_some() && said(&then) == said(&here) {
                same += 1;
            }
        }
    }
    (same, all)
}

/// Whether a file, by its path from the case's folder, is one of the case's verdict files.
fn is_verdict_file(key: &str) -> bool {
    key.strip_prefix("out/verdict-").is_some_and(|rest| rest.ends_with(".csv") && !rest.contains('/'))
}

/// A verdict file's verdicts by hypothesis, or None when it has no `hypothesis` or `verdict`
/// column, or does not read as CSV.
fn verdicts_of(bytes: &[u8]) -> Option<BTreeMap<String, String>> {
    let mut reader = csv::ReaderBuilder::new().has_headers(true).flexible(true).from_reader(bytes);
    let header = reader.headers().ok()?.clone();
    let hypothesis = header.iter().position(|cell| cell == "hypothesis")?;
    let verdict = header.iter().position(|cell| cell == "verdict")?;
    let mut said = BTreeMap::new();
    for record in reader.records() {
        let record = record.ok()?;
        said.insert(record.get(hypothesis)?.to_string(), record.get(verdict)?.to_string());
    }
    Some(said)
}

/// The compared files under a case's folder, or under its copy in `last/`: every file under
/// `out/` but `out/session-info.txt`, and `case.json`, keyed by their path from the folder.
fn files_under(folder: &Path) -> BTreeMap<String, PathBuf> {
    let mut files = BTreeMap::new();
    walk(&folder.join("out"), "out", &mut files);
    files.remove("out/session-info.txt");
    let case_json = folder.join("case.json");
    if case_json.is_file() {
        files.insert("case.json".to_string(), case_json);
    }
    files
}

/// Every file under the `figures/` of a case's folder, or of its copy in `last/`, keyed by its
/// path from the folder.
fn figures_under(folder: &Path) -> BTreeMap<String, PathBuf> {
    let mut files = BTreeMap::new();
    walk(&folder.join(crate::run::FIGURES), crate::run::FIGURES, &mut files);
    files
}

fn walk(dir: &Path, key: &str, files: &mut BTreeMap<String, PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if path.is_dir() {
            walk(&path, &format!("{key}/{name}"), files);
        } else if path.is_file() {
            files.insert(format!("{key}/{name}"), path);
        }
    }
}

/// Whether git can read HEAD here, so that a case can be compared with its committed results.
pub fn can_read_head(root: &Path, case: &str) -> bool {
    head_files(root, case).is_some()
}

/// The case's compared files as git has them at HEAD, by their path from the case's folder.
/// None when git cannot read HEAD here.
fn head_files(root: &Path, case: &str) -> Option<Vec<String>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-tree", "-r", "-z", "--name-only", "HEAD", "--"])
        .arg(format!("cases/{case}/out"))
        .arg(format!("cases/{case}/case.json"))
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let prefix = format!("cases/{case}/");
    let paths = out
        .stdout
        .split(|byte| *byte == 0)
        .filter_map(|path| std::str::from_utf8(path).ok()?.strip_prefix(&prefix).map(str::to_string))
        .filter(|path| path != "out/session-info.txt")
        .collect();
    Some(paths)
}

/// The bytes of one compared file as committed at HEAD, or what git said.
fn committed(root: &Path, case: &str, path: &str) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .arg("show")
        .arg(format!("HEAD:./cases/{case}/{path}"))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(out.stdout) } else { Err(String::from_utf8_lossy(&out.stderr).into_owned()) }
}

/// Of `paths`, by their path from the case's folder, those git ignores.
fn ignored(root: &Path, case: &str, paths: &[String]) -> Vec<String> {
    if paths.is_empty() {
        return Vec::new();
    }
    let prefix = format!("cases/{case}/");
    let child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["check-ignore", "-z", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return Vec::new() };
    if let Some(mut input) = child.stdin.take() {
        let asked: Vec<u8> = paths.iter().flat_map(|path| format!("{prefix}{path}\0").into_bytes()).collect();
        let _ = input.write_all(&asked);
    }
    let Ok(out) = child.wait_with_output() else { return Vec::new() };
    out.stdout
        .split(|byte| *byte == 0)
        .filter_map(|path| std::str::from_utf8(path).ok()?.strip_prefix(&prefix).map(str::to_string))
        .collect()
}

/// Whether two CSV files are equal to `digits` digits. `Ok` is equal; the text says where they
/// first differ, for the `different` line. Two cells agree when they are the same text, or when
/// both read as finite numbers `a` and `b` with `|a - b| <= 10^-digits * max(|a|, |b|)`, or both
/// within `10^-digits` of zero: the floor near zero, where a relative difference says nothing.
pub fn csv_equal(now: &[u8], then: &[u8], digits: u32) -> Result<(), String> {
    let read = |bytes: &[u8]| -> Option<Vec<csv::StringRecord>> {
        csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(bytes).records().collect::<Result<Vec<_>, _>>().ok()
    };
    let (Some(now), Some(then)) = (read(now), read(then)) else { return Err("not read as CSV".to_string()) };
    if now.first() != then.first() {
        return Err("the header differs".to_string());
    }
    let Some(header) = now.first() else { return Ok(()) };
    if now.len() != then.len() {
        return Err(format!("{} rows against {}", now.len() - 1, then.len() - 1));
    }
    for (r, (a, b)) in now[1..].iter().zip(&then[1..]).enumerate() {
        if a.len() != b.len() {
            return Err(format!("row {} has {} cells against {}", r + 1, a.len(), b.len()));
        }
    }
    let tolerance = 10f64.powi(-(digits as i32));
    let finite = |cell: &str| cell.trim().parse::<f64>().ok().filter(|number| number.is_finite());
    let mut first: Option<String> = None;
    let mut largest: Option<f64> = None;
    for (r, (a, b)) in now[1..].iter().zip(&then[1..]).enumerate() {
        for (c, (x, y)) in a.iter().zip(b.iter()).enumerate() {
            if x == y {
                continue;
            }
            if let (Some(p), Some(q)) = (finite(x), finite(y)) {
                let scale = p.abs().max(q.abs());
                if (p - q).abs() <= tolerance * scale || scale <= tolerance {
                    continue;
                }
                let relative = (p - q).abs() / scale;
                largest = Some(largest.map_or(relative, |largest: f64| largest.max(relative)));
            }
            if first.is_none() {
                first = Some(format!("row {}, column {}: {x} against {y}", r + 1, header.get(c).unwrap_or("?")));
            }
        }
    }
    match (first, largest) {
        (None, _) => Ok(()),
        (Some(first), None) => Err(first),
        (Some(first), Some(largest)) => Err(format!("{first}; largest relative difference {largest:.1e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_last_digit_within_the_tolerance_is_equal() {
        assert_eq!(csv_equal(b"a,b\n1,2.5\n", b"a,b\n1,2.5000000001\n", 9), Ok(()));
    }

    #[test]
    fn a_last_digit_beyond_the_tolerance_differs() {
        let detail = csv_equal(b"a,b\n1,2.5\n", b"a,b\n1,2.5000000001\n", 11).unwrap_err();
        assert!(detail.starts_with("row 1, column b: 2.5 against 2.5000000001; largest relative difference "), "{detail}");
    }

    #[test]
    fn text_that_differs_has_no_relative_difference() {
        assert_eq!(csv_equal(b"a,b\n1,x\n", b"a,b\n1,y\n", 9), Err("row 1, column b: x against y".to_string()));
    }

    #[test]
    fn a_quoted_cell_with_a_comma_is_one_cell() {
        assert_eq!(csv_equal(b"a,b\n\"1, 2\",3\n", b"a,b\n\"1, 2\",3\n", 9), Ok(()));
        assert_eq!(
            csv_equal(b"a,b\n\"1, 2\",3\n", b"a,b\n\"1, 2\",4\n", 9).unwrap_err().split(';').next(),
            Some("row 1, column b: 3 against 4")
        );
    }

    #[test]
    fn a_different_header_or_shape_is_said() {
        assert_eq!(csv_equal(b"a\n1\n", b"b\n1\n", 9), Err("the header differs".to_string()));
        assert_eq!(csv_equal(b"a\n1\n2\n", b"a\n1\n", 9), Err("2 rows against 1".to_string()));
        assert_eq!(csv_equal(b"a,b\n1\n", b"a,b\n1,2\n", 9), Err("row 1 has 1 cells against 2".to_string()));
    }

    #[test]
    fn numbers_near_zero_on_both_sides_are_equal() {
        assert_eq!(csv_equal(b"a\n1e-17\n", b"a\n-2e-17\n", 9), Ok(()));
        assert_eq!(csv_equal(b"a\n3e-10\n", b"a\n0\n", 9), Ok(()));
        assert_eq!(
            csv_equal(b"a\n2e-9\n", b"a\n0\n", 9),
            Err("row 1, column a: 2e-9 against 0; largest relative difference 1.0e0".to_string())
        );
        assert!(csv_equal(b"a\n1e-12\n", b"a\n-1e-12\n", 15).is_err());
    }

    #[test]
    fn what_is_not_a_finite_number_is_text() {
        assert_eq!(csv_equal(b"a\nNaN\n", b"a\nNaN\n", 9), Ok(()));
        assert!(csv_equal(b"a\ninf\n", b"a\n1e400\n", 9).is_err());
    }
}
