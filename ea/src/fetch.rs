//! `ea fetch`: a case's or a record's data files, got from their origin with `curl`, one call per
//! file. A file already there is checked and left as it is, whether it matches or not. A download
//! goes to `<file>.part`, is checked by size and SHA-256, and only then is moved into place, so a
//! file that does not match the record never takes a data file's name.
//!
//! A file is not downloaded when the record gives no checksum to check it with, when it comes
//! from an archive, when the record is fetched by hand, or when the record gives no address for
//! it; each is said, with where to look.
//!
//! With `--fill`, a file with no checksum in the record is fetched all the same: hashed where it
//! lies, or downloaded with only a size the record gives to check it against. A checksum the
//! source gives is compared too. What the record lacks is then written into it by `fill`.

use crate::datafiles::{self, DataFile, FromSource, RecordFiles};
use crate::fill::{self, Found};
use crate::text::{counted, grouped, line};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

/// What became of one file.
#[derive(Clone, Copy, PartialEq)]
enum State {
    Cached,
    HashedInPlace,
    Downloaded,
    Removed,
    Mismatched,
    Failed,
    NoAddress,
    ByHand,
    FromArchive,
    NotFilled,
}

impl State {
    /// The order in which the record line counts them.
    const ORDER: [State; 10] = [
        State::Cached,
        State::HashedInPlace,
        State::Downloaded,
        State::Removed,
        State::Mismatched,
        State::Failed,
        State::NoAddress,
        State::ByHand,
        State::FromArchive,
        State::NotFilled,
    ];

    fn word(self) -> &'static str {
        match self {
            State::Cached => "cached",
            State::HashedInPlace => "hashed in place",
            State::Downloaded => "downloaded",
            State::Removed => "not matching, removed",
            State::Mismatched => "there but not matching",
            State::Failed => "failed to download",
            State::NoAddress => "with no address yet",
            State::ByHand => "to fetch by hand",
            State::FromArchive => "from an archive",
            State::NotFilled => "not yet filled",
        }
    }

    fn in_place(self) -> bool {
        matches!(self, State::Cached | State::HashedInPlace | State::Downloaded)
    }
}

/// One file's state; what to say of it, when it failed: the head, which names no file, and what
/// `curl` said, tidied, which may; and what it was found to be, when it is in place.
struct Fetched {
    state: State,
    said: Option<(String, Option<String>)>,
    found: Option<Found>,
}

impl From<State> for Fetched {
    fn from(state: State) -> Fetched {
        Fetched { state, said: None, found: None }
    }
}

/// Why a file does not match: against the record's own size or checksum, or against the
/// source's MD5 or SHA-256.
enum Mismatch {
    Record,
    Source(&'static str),
}

/// `ea fetch NAME [--names] [--fill]`. NAME is a case when `cases/NAME/` is a folder, else a
/// record. The exit code is 0 when every file of every record is in place and matches, and with
/// `--fill` what was missing is written.
pub fn run(root: &Path, given: &str, names: bool, fill: bool) -> ExitCode {
    let records = match datafiles::records_named(root, given, "fetch") {
        Ok(records) => records,
        Err(code) => return code,
    };
    let data_root = match datafiles::data_root(root) {
        Ok(data_root) => data_root,
        Err(what) => {
            eprintln!("ea: fetch: {what}");
            return ExitCode::from(1);
        }
    };
    let mut all = true;
    for one in &records {
        all &= record(root, &data_root, one, names, fill);
    }
    if all { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

/// Fetches one record's files and prints its lines: the record line, what to do about the files
/// that are not in place, and with `names` one line per file. With `fill`, when every file is in
/// place, what the record lacks is then written. True when every file is in place and matches
/// the record, and with `fill` what was missing is written.
pub fn record(root: &Path, data_root: &Path, record: &RecordFiles, names: bool, fill: bool) -> bool {
    let fetched: Vec<Fetched> = record.files.iter().enumerate().map(|(i, _)| one(root, data_root, record, i, fill)).collect();
    let has = |state: State| fetched.iter().any(|f| f.state == state);
    let mut out = line("fetch", &record.name, &record_line(record, &fetched, fill));
    let mut say = |text: &str| out.push_str(&line("fetch", &record.name, text));
    let see = record.source_page.as_ref().map(|page| format!(": see {page}")).unwrap_or_default();
    if has(State::NoAddress) {
        say(&match &record.source_page {
            Some(page) => format!("no address written yet: see {page}"),
            None => "no address written yet, and the record has no source_page".to_string(),
        });
    }
    if has(State::ByHand) {
        say(&format!("by hand: {}", record.fetch_note.as_deref().unwrap_or("the record has no fetch_note")));
        let folder = record.files[0].rel.parent().unwrap_or(Path::new(""));
        say(&format!("put the files under {}", datafiles::shown(folder, root, data_root)));
    }
    for (head, said) in fetched.iter().filter_map(|f| f.said.as_ref()) {
        match said {
            Some(said) if !record.holds_outcome => say(&format!("{head}: {said}")),
            _ => say(head),
        }
    }
    if has(State::Mismatched) {
        say("a file that is there does not match: it is left as it is; remove it by hand to fetch it again");
    }
    if has(State::FromArchive) {
        say("a file from an archive is unpacked by hand: ea does not unpack");
    }
    if has(State::NotFilled) {
        say(&format!("a file with no sha256 in the record is not fetched: use ea fetch {} --fill", record.name));
    }
    if record.has_manifest {
        say(&format!("the files the manifest lists are not fetched{see}"));
    }
    if record.others_described {
        say(&format!("other files not named in the record are not fetched{see}"));
    }
    if names {
        for (file, f) in record.files.iter().zip(&fetched) {
            let shown = if record.holds_outcome { file.place.clone() } else { datafiles::shown(&file.rel, root, data_root) };
            out.push_str(&line("", &shown, f.state.word()));
        }
    }
    crate::say(&out);
    if !fetched.iter().all(|f| f.state.in_place()) {
        return false;
    }
    if !fill {
        return true;
    }
    let found: Vec<Option<&Found>> = fetched.iter().map(|f| f.found.as_ref()).collect();
    let (said, written) = fill::write(root, data_root, record, &found);
    crate::say(&said);
    written
}

/// `3 files, 51 bytes: 2 cached, 1 downloaded`. The bytes are those the record gives, as `verify`
/// counts them; with `fill`, a file the record gives no size for counts with the size it was
/// found to have, but a manifest never does, since a record gives none for it.
fn record_line(record: &RecordFiles, fetched: &[Fetched], fill: bool) -> String {
    let found = |file: &DataFile, f: &Fetched| f.found.as_ref().filter(|_| fill && file.place != "manifest").map(|found| found.bytes);
    let bytes: u64 = record.files.iter().zip(fetched).filter_map(|(file, f)| file.bytes.or_else(|| found(file, f))).sum();
    let parts: Vec<String> = State::ORDER
        .iter()
        .map(|state| (fetched.iter().filter(|f| f.state == *state).count(), state.word()))
        .filter(|(k, _)| *k > 0)
        .map(|(k, word)| format!("{k} {word}"))
        .collect();
    format!("{}, {} bytes: {}", counted(fetched.len(), "file", "files"), grouped(bytes), parts.join(", "))
}

/// What becomes of one file, in this order: no checksum to check it with (without `fill`);
/// there, and matching or not; from an archive; fetched by hand; no address; else downloaded and
/// checked.
fn one(root: &Path, data_root: &Path, record: &RecordFiles, i: usize, fill: bool) -> Fetched {
    let file = &record.files[i];
    let path = data_root.join(&file.rel);
    if file.sha256.is_none() && !fill {
        return State::NotFilled.into();
    }
    if path.is_file() {
        return match check(&path, file, fill) {
            Ok(found) => {
                let state = if file.sha256.is_some() { State::Cached } else { State::HashedInPlace };
                Fetched { state, said: None, found: Some(found) }
            }
            Err(mismatch) => not_matching(State::Mismatched, file, mismatch),
        };
    }
    if file.from_zip.is_some() {
        return State::FromArchive.into();
    }
    if matches!(record.access.as_deref(), Some("sign-in" | "by-hand")) {
        return State::ByHand.into();
    }
    let Some(address) = &file.address else { return State::NoAddress.into() };
    // A large file takes minutes: say which is on its way, on standard error, with no name.
    let size = file.bytes.map(|bytes| format!(", {} bytes", grouped(bytes))).unwrap_or_default();
    eprint!("{}", line("fetch", &record.name, &format!("downloading file {} of {}{size}", i + 1, record.files.len())));
    let part = part_of(&path);
    if let Err(failure) = download(&part, address, root, data_root) {
        return failure;
    }
    let found = match check(&part, file, fill) {
        Ok(found) => found,
        Err(mismatch) => {
            let _ = fs::remove_file(&part);
            return not_matching(State::Removed, file, mismatch);
        }
    };
    match fs::rename(&part, &path) {
        Ok(()) => Fetched { state: State::Downloaded, said: None, found: Some(Found { downloaded: true, ..found }) },
        Err(e) => {
            let _ = fs::remove_file(&part);
            failed(format!("download failed: the file cannot be put in place ({})", e.kind()), None)
        }
    }
}

/// A file against the size and SHA-256 the record gives, when it gives them; with `fill`, also
/// against a checksum the source gives where the record does not yet say whether it matches. A
/// file that cannot be read does not match.
fn check(path: &Path, file: &DataFile, fill: bool) -> Result<Found, Mismatch> {
    if let Some(bytes) = file.bytes
        && fs::metadata(path).map(|meta| meta.len()).ok() != Some(bytes)
    {
        return Err(Mismatch::Record);
    }
    let to_check = |source: &Option<FromSource>| source.as_ref().filter(|source| fill && !source.said).map(|source| source.hex.clone());
    let (md5_wanted, sha256_wanted) = (to_check(&file.md5_from_source), to_check(&file.sha256_from_source));
    let (bytes, sha256, md5) = crate::hash::file_sums(path, md5_wanted.is_some()).map_err(|_| Mismatch::Record)?;
    if file.sha256.as_ref().is_some_and(|want| *want != sha256) {
        return Err(Mismatch::Record);
    }
    if md5_wanted.as_ref().is_some_and(|want| md5.as_ref() != Some(want)) {
        return Err(Mismatch::Source("md5"));
    }
    if sha256_wanted.as_ref().is_some_and(|want| *want != sha256) {
        return Err(Mismatch::Source("sha256"));
    }
    Ok(Found { bytes, sha256, downloaded: false, md5_matched: md5_wanted.is_some(), sha256_matched: sha256_wanted.is_some() })
}

/// A file that does not match, with the line that says which source checksum it fails.
fn not_matching(state: State, file: &DataFile, mismatch: Mismatch) -> Fetched {
    let said = match mismatch {
        Mismatch::Record => None,
        Mismatch::Source(which) => Some((format!("{}: the {which} the source gives does not match", file.place), None)),
    };
    Fetched { state, said, found: None }
}

/// `<file>.part`, beside the file.
fn part_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

fn failed(head: String, said: Option<String>) -> Fetched {
    Fetched { state: State::Failed, said: Some((head, said)), found: None }
}

/// Downloads `address` to `part` with `curl`, making its folders first. `curl` writes over a
/// `.part` left from before. When the download fails, the `.part` is removed.
fn download(part: &Path, address: &str, root: &Path, data_root: &Path) -> Result<(), Fetched> {
    if let Some(folder) = part.parent()
        && let Err(e) = fs::create_dir_all(folder)
    {
        return Err(failed(format!("download failed: the folder cannot be made ({})", e.kind()), None));
    }
    let out = Command::new("curl")
        .args(["--fail", "--location", "--silent", "--show-error", "-o"])
        .arg(part)
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output();
    let out = match out {
        Ok(out) => out,
        Err(e) => {
            let _ = fs::remove_file(part);
            return Err(failed(format!("download failed: curl cannot be started ({})", e.kind()), None));
        }
    };
    if out.status.success() {
        return Ok(());
    }
    let _ = fs::remove_file(part);
    let head = match out.status.code() {
        Some(code) => format!("download failed (curl exit {code})"),
        None => "download failed (curl was ended by a signal)".to_string(),
    };
    let stderr = String::from_utf8_lossy(&out.stderr);
    let said = stderr.lines().map(str::trim).find(|line| !line.is_empty()).map(|first| datafiles::tidy(first, root, Some(data_root)));
    Err(failed(head, said))
}
