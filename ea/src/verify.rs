//! `ea verify`: each data file a record names, against the size and SHA-256 the record gives.
//! No network. One line per record; file names only when asked, and never for a record whose
//! listing holds the outcome.

use crate::datafiles::{self, DataFile, RecordFiles};
use crate::text::{counted, grouped, line};
use std::path::Path;
use std::process::ExitCode;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Match,
    Differs,
    Missing,
    NotFilled,
}

impl State {
    fn word(self) -> &'static str {
        match self {
            State::Match => "match",
            State::Differs => "differs",
            State::Missing => "missing",
            State::NotFilled => "not yet filled",
        }
    }
}

/// `ea verify [NAME] [--names]`. NAME is a case when `cases/NAME/` is a folder, else a record;
/// with none, every record. The exit code is 0 when every file matches.
pub fn run(root: &Path, given: Option<&str>, names: bool) -> ExitCode {
    let read = match given {
        Some(given) => datafiles::records_named(root, given, "verify"),
        None => datafiles::read_all(root, &datafiles::all_records(root), Vec::new()),
    };
    let records: Vec<RecordFiles> = match read {
        Ok(records) => records,
        Err(code) => return code,
    };
    let data_root = match datafiles::data_root(root) {
        Ok(data_root) => data_root,
        Err(what) => {
            eprintln!("ea: verify: {what}");
            return ExitCode::from(1);
        }
    };
    let mut all_match = true;
    for record in &records {
        // Each record is printed as soon as it is hashed: over every record that takes minutes.
        let mut out = String::new();
        let states: Vec<State> = record.files.iter().map(|file| state(&data_root.join(&file.rel), file)).collect();
        all_match &= states.iter().all(|state| *state == State::Match);
        out.push_str(&line("verify", &record.name, &record_line(record, &states)));
        if names {
            for (file, state) in record.files.iter().zip(&states) {
                let shown = if record.holds_outcome { file.place.clone() } else { datafiles::shown(&file.rel, root, &data_root) };
                out.push_str(&line("", &shown, state.word()));
            }
        }
        crate::say(&out);
    }
    if all_match { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

/// A file against the record: missing when it is not a file, not yet filled when the record
/// gives no checksum, else the size first and then the checksum. A file that is there but
/// cannot be read cannot be checked, and is taken as missing.
fn state(path: &Path, file: &DataFile) -> State {
    if !path.is_file() {
        return State::Missing;
    }
    let Some(want) = &file.sha256 else { return State::NotFilled };
    let size = std::fs::metadata(path).map(|meta| meta.len());
    if file.bytes.is_some_and(|bytes| size.as_ref().is_ok_and(|size| *size != bytes)) {
        return State::Differs;
    }
    match crate::hash::file_sha256(path) {
        Ok((_, got)) if got == *want => State::Match,
        Ok(_) => State::Differs,
        Err(_) => State::Missing,
    }
}

/// `3 files, 1,234 bytes: match`, or what differs, is missing or is not filled yet, then what
/// was not checked.
fn record_line(record: &RecordFiles, states: &[State]) -> String {
    let n = states.len();
    let bytes: u64 = record.files.iter().filter_map(|file| file.bytes).sum();
    let parts: Vec<String> = [(State::Differs, "differ"), (State::Missing, "missing"), (State::NotFilled, "not yet filled")]
        .iter()
        .map(|(state, said)| (states.iter().filter(|s| *s == state).count(), said))
        .filter(|(k, _)| *k > 0)
        .map(|(k, said)| format!("{k} of {n} {said}"))
        .collect();
    let mut text = format!(
        "{}, {} bytes: {}",
        counted(n, "file", "files"),
        grouped(bytes),
        if parts.is_empty() { "match".to_string() } else { parts.join(", ") }
    );
    if record.has_manifest {
        text.push_str("; the files the manifest lists: not checked");
    }
    if record.others_described {
        text.push_str("; other files not named in the record: not checked");
    }
    text
}
