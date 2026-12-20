//! `ea reproduce`: what a reader runs. A case's data is fetched from its origin and checked, the
//! case is rebuilt from an empty cache, and its results are compared with the committed ones.
//!
//! The run's output goes to the scratch, `runs/<case>-<n>.log`, not to the screen: a reader wants
//! the result. When the run fails, its last lines are shown, with where the whole output is. The
//! run is logged after the comparison, with the result it came to.

use crate::compare::{self, Against};
use crate::datafiles;
use crate::run;
use crate::scratch::{self, RunLine};
use crate::text::line;
use std::path::Path;
use std::process::ExitCode;

const NOT_REPRODUCED: &str = "not reproduced";

/// How many of a failed run's last lines are shown.
const TAIL: usize = 20;

/// `ea reproduce CASE`. The exit code is the comparison's: 0 when reproduced, 3 when the verdicts
/// are and the tables differ, else 1.
pub fn run(root: &Path, given: &str) -> ExitCode {
    let Some(case) = datafiles::one_name(given) else {
        eprintln!("ea: reproduce: {given}: a case is named by its folder under cases/, one name");
        return ExitCode::from(2);
    };
    if !root.join("cases").join(case).is_dir() {
        eprintln!("ea: reproduce: no case cases/{case}/");
        return ExitCode::from(2);
    }
    let mut problems = Vec::new();
    let names = datafiles::records_of_case(root, case, &mut problems).unwrap_or_default();
    let records = match datafiles::read_all(root, &names, problems) {
        Ok(records) => records,
        Err(code) => return code,
    };
    let (data_root, scratch) = match datafiles::data_root(root).and_then(|data_root| Ok((data_root, scratch::of(root)?))) {
        Ok(both) => both,
        Err(what) => {
            eprintln!("ea: reproduce: {what}");
            return ExitCode::from(1);
        }
    };

    // What would stop the run or the comparison is checked before gigabytes are fetched.
    let script = format!("cases/{case}/run.R");
    let stop = if !root.join(&script).is_file() {
        Some(format!("{script}: missing"))
    } else if !compare::can_read_head(root, case) {
        Some("git cannot read HEAD here, so the results could not be compared".to_string())
    } else if !on_path("Rscript") {
        Some("Rscript is not on PATH".to_string())
    } else {
        None
    };
    if let Some(what) = stop {
        eprintln!("ea: reproduce: {what}");
        return ExitCode::from(1);
    }
    let mut problems = Vec::new();
    let kept = crate::eajson::read(root, &mut problems).kept;
    if !problems.is_empty() {
        return crate::report(problems);
    }

    let mut fetched = true;
    for record in &records {
        fetched &= crate::fetch::record(root, &data_root, record, false, false);
    }
    if !fetched {
        return not_reproduced(String::new());
    }

    let rebuilt = scratch
        .new_run_log(case)
        .map_err(|e| format!("the run's output cannot be kept ({})", e.kind()))
        .and_then(|output| Ok((run::rebuild(root, case, &scratch, true, false, Some(&output))?, output)));
    let (rebuilt, output) = match rebuilt {
        Ok(both) => both,
        Err(what) => return not_reproduced(format!("{:<9} {what}\n", "run")),
    };
    let log = |result: &str| {
        let logged = RunLine {
            case: case.to_string(),
            start: rebuilt.start,
            seconds: rebuilt.seconds,
            fresh: true,
            exit: rebuilt.exit,
            result: Some(result.to_string()),
        };
        if let Err(e) = scratch.append(&logged) {
            eprintln!("ea: reproduce: the run log cannot be written ({})", e.kind());
        }
    };
    let mut out = run::done_line(case, true, &rebuilt);
    if rebuilt.exit != 0 {
        let said = std::fs::read(&output).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
        let lines: Vec<&str> = said.lines().collect();
        for one in &lines[lines.len().saturating_sub(TAIL)..] {
            out.push_str(&datafiles::tidy(one, root, Some(&data_root)));
            out.push('\n');
        }
        out.push_str(&line("run", "the whole output:", &scratch.shown(&output)));
        out.push_str(&run::kept_line(&scratch, &rebuilt));
        log(NOT_REPRODUCED);
        return not_reproduced(out);
    }
    crate::say(&out);

    match compare::outcome(root, case, Against::Head, 9, Some(rebuilt.start), &kept) {
        Err(refused) => {
            log(NOT_REPRODUCED);
            not_reproduced(format!("{:<9} {refused}\n", "compare"))
        }
        Ok(outcome) => {
            let mut out = outcome.lines;
            out.push_str(&line("compare", "figures", "rebuilt, not compared"));
            out.push_str(outcome.result);
            out.push('\n');
            crate::say(&out);
            log(outcome.result);
            ExitCode::from(outcome.code)
        }
    }
}

/// Whether a program of that name is an executable file in a folder of `PATH`.
#[cfg(unix)]
fn on_path(program: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders)
        .any(|folder| std::fs::metadata(folder.join(program)).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0))
}

/// Whether `<program>.exe` is a file in a folder of `PATH`: the file `Command` runs on Windows.
#[cfg(windows)]
fn on_path(program: &str) -> bool {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| folder.join(format!("{program}.exe")).is_file())
}

/// Prints `out`, then `not reproduced`. The exit code is 1.
fn not_reproduced(mut out: String) -> ExitCode {
    out.push_str(NOT_REPRODUCED);
    out.push('\n');
    crate::say(&out);
    ExitCode::from(1)
}
