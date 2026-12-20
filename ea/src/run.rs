//! `ea run`: a case rebuilt with `Rscript cases/<case>/run.R`, from the root. Before the run its
//! results and figures are copied to the scratch, as `last/<case>/`, so that `ea compare --against
//! last` can compare the run with the one before. The run's output passes through as it comes: it is the
//! author's own run. With `--fresh` the run gets an empty cache of its own.

use crate::clock;
use crate::scratch::{self, RunLine, Scratch, copy_tree};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

/// `ea run CASE [--fresh] [--keep]`. The exit code is the run's own, or 1 when the run could not
/// be made or was ended by a signal.
pub fn run(root: &Path, given: &str, fresh: bool, keep: bool) -> ExitCode {
    let Some(case) = crate::datafiles::one_name(given) else {
        eprintln!("ea: run: {given}: a case is named by its folder under cases/, one name");
        return ExitCode::from(2);
    };
    if !root.join("cases").join(case).is_dir() {
        eprintln!("ea: run: no case cases/{case}/");
        return ExitCode::from(2);
    }
    let scratch = match scratch::of(root) {
        Ok(scratch) => scratch,
        Err(what) => {
            eprintln!("ea: run: {what}");
            return ExitCode::from(1);
        }
    };
    let rebuilt = match rebuild(root, case, &scratch, fresh, keep, None) {
        Ok(rebuilt) => rebuilt,
        Err(what) => {
            eprintln!("ea: run: {what}");
            return ExitCode::from(1);
        }
    };
    let logged =
        RunLine { case: case.to_string(), start: rebuilt.start, seconds: rebuilt.seconds, fresh, exit: rebuilt.exit, result: None };
    if let Err(e) = scratch.append(&logged) {
        eprintln!("ea: run: the run log cannot be written ({})", e.kind());
    }
    crate::say(&(kept_line(&scratch, &rebuilt) + &done_line(case, fresh, &rebuilt)));
    ExitCode::from(u8::try_from(rebuilt.exit).unwrap_or(1))
}

/// A run that was made: when it started, the whole seconds it took, its exit code (1 when it was
/// ended by a signal), and the empty cache it was given, when that is kept.
pub struct Rebuilt {
    pub start: u64,
    pub seconds: u64,
    pub exit: i32,
    pub kept: Option<PathBuf>,
}

/// Rebuilds a case that is there: keeps its results from before as `last/<case>/`, gives the run
/// an empty cache of its own when `fresh`, and runs `Rscript cases/<case>/run.R` from the root,
/// its output passing through, or into `output` when given. The empty cache is removed after a
/// run that succeeds, unless `keep`. Err says why no run was made.
pub fn rebuild(root: &Path, case: &str, scratch: &Scratch, fresh: bool, keep: bool, output: Option<&Path>) -> Result<Rebuilt, String> {
    let script = format!("cases/{case}/run.R");
    if !root.join(&script).is_file() {
        return Err(format!("{script}: missing"));
    }
    keep_the_last(scratch, &root.join("cases").join(case), case)
        .map_err(|e| format!("the copy of the results from before cannot be made ({})", e.kind()))?;
    let cache = fresh.then(|| scratch.new_fresh(case)).transpose().map_err(|e| format!("the empty cache cannot be made ({})", e.kind()))?;
    let remove_cache = || {
        if let Some(cache) = &cache {
            let _ = fs::remove_dir_all(cache);
        }
    };

    let mut command = Command::new("Rscript");
    command.arg(&script).current_dir(root).stdin(Stdio::null());
    if let Some(cache) = &cache {
        command.env("EA_CACHE", cache);
    }
    if let Some(output) = output {
        let file = fs::File::create(output).and_then(|file| Ok((file.try_clone()?, file)));
        let (out, err) = match file {
            Ok(both) => both,
            Err(e) => {
                remove_cache();
                return Err(format!("the run's output cannot be kept ({})", e.kind()));
            }
        };
        command.stdout(out).stderr(err);
    }
    let start = clock::now();
    let status = match command.status() {
        Ok(status) => status,
        Err(e) => {
            remove_cache();
            return Err(format!("Rscript cannot be started ({e})"));
        }
    };
    let seconds = clock::now().saturating_sub(start);
    let exit = status.code().unwrap_or(1);
    let kept = if exit == 0 && !keep {
        remove_cache();
        None
    } else {
        cache
    };
    Ok(Rebuilt { start, seconds, exit, kept })
}

/// `run       <case>, empty cache: done in 1 min 5 s`, or `failed with exit code 7 after ...`.
pub fn done_line(case: &str, fresh: bool, rebuilt: &Rebuilt) -> String {
    let how = if fresh { "empty cache" } else { "cached" };
    let took = format!("{} min {} s", rebuilt.seconds / 60, rebuilt.seconds % 60);
    if rebuilt.exit == 0 {
        format!("{:<9} {case}, {how}: done in {took}\n", "run")
    } else {
        format!("{:<9} {case}, {how}: failed with exit code {} after {took}\n", "run", rebuilt.exit)
    }
}

/// `run       kept the empty cache: ...`, when the run's empty cache is kept; else nothing.
pub fn kept_line(scratch: &Scratch, rebuilt: &Rebuilt) -> String {
    match &rebuilt.kept {
        Some(cache) => format!("{:<9} kept the empty cache: {}\n", "run", scratch.shown(cache)),
        None => String::new(),
    }
}

/// Replaces `last/<case>/` with the case's `out/`, `figures/` and `case.json` as they are now,
/// and stamps it with the time, in `last/<case>/started`. The copy always has a `figures/`
/// folder, empty when the case has none, so that `ea compare` can tell it from a copy made
/// before figures were kept. A run that never reaches the log, because it could
/// not start or was ended with `ea`, still leaves the stamp, so `ea compare` checks what was
/// rewritten against this run and not the one before.
fn keep_the_last(scratch: &Scratch, folder: &Path, case: &str) -> std::io::Result<()> {
    let last: PathBuf = scratch.last(case);
    if last.exists() {
        fs::remove_dir_all(&last)?;
    }
    fs::create_dir_all(&last)?;
    let out = folder.join("out");
    if out.is_dir() {
        copy_tree(&out, &last.join("out"))?;
    }
    let figures = folder.join(FIGURES);
    if figures.is_dir() {
        copy_tree(&figures, &last.join(FIGURES))?;
    } else {
        fs::create_dir_all(last.join(FIGURES))?;
    }
    let case_json = folder.join("case.json");
    if case_json.is_file() {
        fs::copy(&case_json, last.join("case.json"))?;
    }
    fs::write(last.join(STARTED), clock::utc_text(clock::now()) + "\n")
}

/// The stamp `ea run` leaves in `last/<case>/` when it replaces the copy.
pub const STARTED: &str = "started";

/// A case's figures folder, and its copy in `last/<case>/`.
pub const FIGURES: &str = "figures";
