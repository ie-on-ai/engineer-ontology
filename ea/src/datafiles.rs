//! The data files a record names, where they lie, and how a path to one is shown.
//!
//! A record names its main file (`rel_path`), the files in `all_files`, and a manifest. The main
//! file lies at `<data root>/<rel_path>`. An `all_files` entry lies in the main file's folder; one
//! with `folder` lies in that folder, beside the main file's folder. An entry that lies where the
//! main file lies is the main file listed again, and is checked once.
//!
//! These are read from the record alone: the commands that use them run where there are no lists.

use crate::load::{self, file_names};
use crate::problem::Problem;
use crate::reader::{self, Object, Sink};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// One file of a record: its place in the record (`rel_path`, `all_files[2]`, `manifest`), its
/// path from the data root, and the size and checksum the record gives for it.
pub struct DataFile {
    pub place: String,
    pub rel: PathBuf,
    pub bytes: Option<u64>,
    pub sha256: Option<String>,
    /// Where it is downloaded from: `download_url` for the main file, `source_url` for an entry.
    pub address: Option<String>,
    /// The archive it is unpacked from (`from_zip` of its entry): it is not downloaded itself.
    pub from_zip: Option<String>,
    /// The MD5 the source gives for it (`md5_from_source`).
    pub md5_from_source: Option<FromSource>,
    /// The SHA-256 the source gives for it (`sha256_from_source`).
    pub sha256_from_source: Option<FromSource>,
    /// For the main file, the place of the `all_files` entry that lists it again, when one does.
    pub listed_again: Option<String>,
}

/// A checksum the source gives for a file: where it stands in the record (`rel_path` for the top
/// level, `all_files[2]` for an entry), and whether the record already says, beside it, whether
/// the file matches it.
pub struct FromSource {
    pub hex: String,
    pub place: String,
    pub said: bool,
}

/// The files of one record: the main file first, then the other files of `all_files`, then the
/// manifest.
pub struct RecordFiles {
    pub name: String,
    pub holds_outcome: bool,
    pub files: Vec<DataFile>,
    pub has_manifest: bool,
    /// The record has no `all_files`, but a field that describes more files than it names.
    pub others_described: bool,
    /// How the data is got: `open`, or `sign-in` and `by-hand`, whose files are fetched by hand.
    pub access: Option<String>,
    /// How to fetch the files by hand.
    pub fetch_note: Option<String>,
    /// The page that describes the data at its origin.
    pub source_page: Option<String>,
    pub title: Option<String>,
    pub licence: Option<String>,
    pub citation: Option<String>,
    /// `publish.decision`: `yes` when the record may be named in what is published.
    pub publish: Option<String>,
}

/// One `all_files` entry as the record gives it.
struct Entry {
    name: String,
    folder: Option<String>,
    bytes: Option<u64>,
    sha256: Option<String>,
    address: Option<String>,
    from_zip: Option<String>,
    md5_from_source: Option<FromSource>,
    sha256_from_source: Option<FromSource>,
}

/// The fields of a record that describe files it does not name one by one. `checksums` is not one:
/// where the books use it, it is a note on the checksum the source gives for the named file.
const OTHERS: [&str; 2] = ["files_note", "all_files_note"];

const NOT_A_SHA256: &str = "must be 64 lowercase hex characters";
const NOT_AN_MD5: &str = "must be 32 lowercase hex characters";
const NOT_INSIDE: &str = "must be a path inside the data root: no .. and not absolute";

/// A name typed for a case or a record, when it is one plain name: one trailing `/`, as a
/// shell's completion adds, is taken off. None for a name with a folder in it, `..` or `.`.
pub fn one_name(given: &str) -> Option<&str> {
    let name = given.strip_suffix('/').unwrap_or(given);
    let mut parts = Path::new(name).components();
    match (parts.next(), parts.next()) {
        (Some(std::path::Component::Normal(part)), None) if part == name => Some(name),
        _ => None,
    }
}

/// A path from the data root that stays inside it: relative, and made of names only.
fn inside(path: &str, field: &str, sink: &mut Sink) -> Option<String> {
    let plain = !path.is_empty() && Path::new(path).components().all(|part| matches!(part, std::path::Component::Normal(_)));
    if plain {
        Some(path.to_string())
    } else {
        sink.add(field, NOT_INSIDE);
        None
    }
}

/// The files of `datasets/<name>.json`. None, with the problems pushed, when it does not read.
pub fn record(root: &Path, name: &str, problems: &mut Vec<Problem>) -> Option<RecordFiles> {
    let rel = format!("datasets/{name}.json");
    let top = reader::read_object(root, &rel, problems)?;
    let mut sink = Sink::new(&rel, problems);
    let sink = &mut sink;

    let main = reader::text_not_blank(&top, "rel_path", "", sink).and_then(|path| inside(&path, "rel_path", sink)).map(PathBuf::from);
    let bytes = top.get("bytes").and_then(|v| reader::as_count(v, "bytes", 0, sink));
    let sha256 = top.get("sha256").and_then(|v| checksum(v, "sha256", sink));
    let holds_outcome = top.get("listing_holds_outcome").and_then(|v| reader::as_true_or_false(v, "listing_holds_outcome", sink));
    let address = optional_text(&top, "download_url", "", sink);
    let access = optional_text(&top, "access", "", sink);
    let fetch_note = optional_text(&top, "fetch_note", "", sink);
    let source_page = optional_text(&top, "source_page", "", sink);
    let title = optional_text(&top, "title", "", sink);
    let licence = optional_text(&top, "licence", "", sink);
    let citation = optional_text(&top, "citation", "", sink);
    let publish = top
        .get("publish")
        .and_then(|v| reader::as_object(v, "publish", sink))
        .and_then(|publish| optional_text(publish, "decision", "publish", sink));
    let (md5_from_source, sha256_from_source) = from_source(&top, "", "rel_path", sink);
    let entries = top.get("all_files").and_then(|v| reader::as_list(v, "all_files", sink)).map(|items| {
        reader::objects(items, "all_files", sink, |entry, here, sink| {
            let name = reader::text_not_blank(entry, "name", here, sink).and_then(|name| inside(&name, &reader::at(here, "name"), sink));
            let folder = entry.get("folder").and_then(|v| {
                let field = reader::at(here, "folder");
                reader::as_text_not_blank(v, &field, sink).and_then(|folder| inside(&folder, &field, sink))
            });
            let (bytes, sha256) = size_and_checksum(entry, here, sink);
            let address = optional_text(entry, "source_url", here, sink);
            let from_zip = optional_text(entry, "from_zip", here, sink);
            let (md5_from_source, sha256_from_source) = from_source(entry, here, here, sink);
            Some(Entry { name: name?, folder, bytes, sha256, address, from_zip, md5_from_source, sha256_from_source })
        })
    });
    let manifest = top.get("manifest").and_then(|v| reader::as_object(v, "manifest", sink)).map(|manifest| {
        let rel_path =
            reader::text_not_blank(manifest, "rel_path", "manifest", sink).and_then(|path| inside(&path, "manifest.rel_path", sink));
        let sha256 = reader::present(manifest, "sha256", "manifest", sink).and_then(|v| checksum(v, "manifest.sha256", sink));
        Some(DataFile {
            place: "manifest".to_string(),
            rel: PathBuf::from(rel_path?),
            bytes: None,
            sha256: Some(sha256?),
            address: None,
            from_zip: None,
            md5_from_source: None,
            sha256_from_source: None,
            listed_again: None,
        })
    });
    if sink.added() > 0 {
        return None;
    }

    let main = main?;
    let folder = main.parent().unwrap_or(Path::new("")).to_path_buf();
    let mut first = DataFile {
        place: "rel_path".to_string(),
        rel: main.clone(),
        bytes,
        sha256,
        address,
        from_zip: None,
        md5_from_source,
        sha256_from_source,
        listed_again: None,
    };
    let mut others = Vec::new();
    for (i, entry) in entries.flatten().unwrap_or_default().into_iter().enumerate() {
        let rel = match &entry.folder {
            Some(beside) => folder.parent().unwrap_or(Path::new("")).join(beside).join(&entry.name),
            None => folder.join(&entry.name),
        };
        if rel == main {
            first.bytes = first.bytes.or(entry.bytes);
            first.sha256 = first.sha256.or(entry.sha256);
            first.address = first.address.or(entry.address);
            first.from_zip = first.from_zip.or(entry.from_zip);
            first.md5_from_source = first.md5_from_source.or(entry.md5_from_source);
            first.sha256_from_source = first.sha256_from_source.or(entry.sha256_from_source);
            first.listed_again = Some(format!("all_files[{i}]"));
        } else {
            let Entry { bytes, sha256, address, from_zip, md5_from_source, sha256_from_source, .. } = entry;
            let place = format!("all_files[{i}]");
            let listed_again = None;
            others.push(DataFile { place, rel, bytes, sha256, address, from_zip, md5_from_source, sha256_from_source, listed_again });
        }
    }
    let has_manifest = matches!(manifest, Some(Some(_)));
    let mut files = vec![first];
    files.extend(others);
    files.extend(manifest.flatten());
    Some(RecordFiles {
        name: name.to_string(),
        holds_outcome: holds_outcome.unwrap_or(false),
        files,
        has_manifest,
        others_described: !top.contains_key("all_files") && OTHERS.iter().any(|key| top.contains_key(*key)),
        access,
        fetch_note,
        source_page,
        title,
        licence,
        citation,
        publish,
    })
}

/// The MD5 and the SHA-256 the source gives, in an object that stands at `place` in the record.
fn from_source(map: &Object, here: &str, place: &str, sink: &mut Sink) -> (Option<FromSource>, Option<FromSource>) {
    let mut one = |key: &str, said: &str, good: fn(&str) -> bool, wrong: &str| {
        let field = reader::at(here, key);
        let hex = map.get(key).and_then(|v| reader::as_text(v, &field, sink))?;
        if !good(&hex) {
            sink.add(field, wrong);
            return None;
        }
        Some(FromSource { hex, place: place.to_string(), said: map.contains_key(said) })
    };
    let md5 = one("md5_from_source", "md5_matches_source", crate::hash::is_md5, NOT_AN_MD5);
    let sha256 = one("sha256_from_source", "sha256_matches_source", crate::hash::is_sha256, NOT_A_SHA256);
    (md5, sha256)
}

/// A field that is text when it is there.
fn optional_text(map: &Object, key: &str, here: &str, sink: &mut Sink) -> Option<String> {
    map.get(key).and_then(|v| reader::as_text(v, &reader::at(here, key), sink))
}

/// The records a name given on the command line stands for, read: a case's when `cases/<name>/`
/// is a folder, else `datasets/<name>.json`. When it stands for none or they do not read, this
/// says why, and gives the exit code: 2 for a name that is not one plain name or names nothing,
/// 1 for records with problems.
pub fn records_named(root: &Path, given: &str, command: &str) -> Result<Vec<RecordFiles>, ExitCode> {
    let Some(name) = one_name(given) else {
        eprintln!("ea: {command}: {given}: a case or a record is named by one name, with no folder");
        return Err(ExitCode::from(2));
    };
    let mut problems = Vec::new();
    let names = if root.join("cases").join(name).is_dir() {
        records_of_case(root, name, &mut problems).unwrap_or_default()
    } else if root.join("datasets").join(format!("{name}.json")).is_file() {
        vec![name.to_string()]
    } else {
        eprintln!("ea: {command}: no case cases/{name}/ and no record datasets/{name}.json");
        return Err(ExitCode::from(2));
    };
    read_all(root, &names, problems)
}

/// The records named, or the exit code once their problems, and those already found, are said.
pub fn read_all(root: &Path, names: &[String], mut problems: Vec<Problem>) -> Result<Vec<RecordFiles>, ExitCode> {
    let records: Vec<RecordFiles> = names.iter().filter_map(|name| record(root, name, &mut problems)).collect();
    if problems.is_empty() { Ok(records) } else { Err(crate::report(problems)) }
}

/// An entry's `bytes` and `sha256`, each when present.
fn size_and_checksum(entry: &Object, here: &str, sink: &mut Sink) -> (Option<u64>, Option<String>) {
    let bytes = entry.get("bytes").and_then(|v| reader::as_count(v, &reader::at(here, "bytes"), 0, sink));
    let sha256 = entry.get("sha256").and_then(|v| checksum(v, &reader::at(here, "sha256"), sink));
    (bytes, sha256)
}

/// A SHA-256 as the books write it, or a problem.
fn checksum(value: &Value, field: &str, sink: &mut Sink) -> Option<String> {
    let text = reader::as_text(value, field, sink)?;
    if crate::hash::is_sha256(&text) {
        Some(text)
    } else {
        sink.add(field, NOT_A_SHA256);
        None
    }
}

/// The records a case reads: those in its `reads.json` when it has one, else the one its
/// `case.json` names in `dataset`. A name with no record file is a problem of the file that
/// names it.
pub fn records_of_case(root: &Path, case: &str, problems: &mut Vec<Problem>) -> Option<Vec<String>> {
    let reads = format!("cases/{case}/reads.json");
    let (rel, names, field): (String, Vec<String>, fn(usize) -> String) = if root.join(&reads).is_file() {
        (reads, load::cases::read_reads(root, case, problems)?, |i| format!("datasets[{i}]"))
    } else {
        let rel = format!("cases/{case}/case.json");
        let top = reader::read_object(root, &rel, problems)?;
        let mut sink = Sink::new(&rel, problems);
        let name = reader::text_not_blank(&top, "dataset", "", &mut sink)?;
        (rel, vec![name], |_| "dataset".to_string())
    };
    let before = problems.len();
    for (i, name) in names.iter().enumerate() {
        if !root.join("datasets").join(format!("{name}.json")).is_file() {
            problems.push(Problem::new(&rel, field(i), format!("no record datasets/{name}.json")));
        }
    }
    if problems.len() > before { None } else { Some(names) }
}

/// Every record under `datasets/`, in name order. A signal dictionary is not a record.
pub fn all_records(root: &Path) -> Vec<String> {
    file_names(&root.join("datasets"))
        .iter()
        .filter(|name| !name.ends_with(load::signals::SUFFIX))
        .filter_map(|name| name.strip_suffix(".json"))
        .map(str::to_string)
        .collect()
}

/// Where the data lies. `EA_DATA_ROOT` when it is set; else what `R/paths.R` says, asked
/// through `Rscript` from the root. A relative answer is taken from the root, as R run there
/// would take it.
pub fn data_root(root: &Path) -> Result<PathBuf, String> {
    const UNKNOWN: &str = "the data root is not known: set EA_DATA_ROOT";
    let given = match std::env::var("EA_DATA_ROOT") {
        Ok(value) if !value.is_empty() => value,
        _ => from_r_paths(root).ok_or_else(|| UNKNOWN.to_string())?,
    };
    placed(root, &given).ok_or_else(|| UNKNOWN.to_string())
}

/// Where the data of a new copy of the repository lies: what `R/paths.R` says with
/// `EA_DATA_ROOT` not set, a relative answer taken from the root. None when it does not say.
pub fn default_data_root(root: &Path) -> Option<PathBuf> {
    placed(root, &from_r_paths(root)?)
}

/// A data root as given, `~/` taken as the home folder and a relative path from the root.
fn placed(root: &Path, given: &str) -> Option<PathBuf> {
    let path = match given.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME").filter(|home| !home.is_empty())?).join(rest),
        None => PathBuf::from(given),
    };
    Some(if path.is_relative() { root.join(path) } else { path })
}

/// `ea_data_root()` of `R/paths.R`, as `Rscript` prints it with `EA_DATA_ROOT` not set: an empty
/// value counts as none, as it does for `data_root`. None when the file is not there, `Rscript`
/// cannot be started or fails, or it prints nothing.
fn from_r_paths(root: &Path) -> Option<String> {
    if !root.join("R/paths.R").is_file() {
        return None;
    }
    let out = std::process::Command::new("Rscript")
        .args(["--no-init-file", "-e", "source(\"R/paths.R\"); cat(ea_data_root())"])
        .current_dir(root)
        .env_remove("EA_DATA_ROOT")
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    let answer = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !answer.is_empty()).then_some(answer)
}

/// A path from the data root, as printed: from the repository's root when the data root lies
/// inside it (`data/files/...`), else under `$EA_DATA_ROOT`. Never an absolute path.
pub fn shown(path: &Path, root: &Path, data_root: &Path) -> String {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let data_root = data_root.canonicalize().unwrap_or_else(|_| data_root.to_path_buf());
    match data_root.strip_prefix(&root) {
        Ok(inside) => slashed(&inside.join(path)),
        Err(_) => format!("$EA_DATA_ROOT/{}", slashed(path)),
    }
}

/// A path as printed: its parts joined by `/` on every system, as the books write a path, where
/// Windows would join them by `\`.
pub fn slashed(path: &Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) { text.replace('\\', "/") } else { text }
}

/// Text from another program, as printed: the root written as `.`, the data root as
/// `$EA_DATA_ROOT`, the scratch's base as `$XDG_CACHE_HOME`, the temporary folder as `$TMPDIR`, and
/// the home folder (`HOME`, or on Windows without it `USERPROFILE`) as `~`, each as given and in
/// canonical form, and on Windows also with `/`, the longest first so that a path inside another is
/// written by the nearer.
pub fn tidy(text: &str, root: &Path, data_root: Option<&Path>) -> String {
    tidy_as(text, root, data_root, cfg!(windows))
}

/// `tidy`, with `windows` saying whether a path may also be written with `/` where Windows writes
/// `\`, as R on Windows writes a path it built itself.
fn tidy_as(text: &str, root: &Path, data_root: Option<&Path>, windows: bool) -> String {
    let mut pairs: Vec<(String, &str)> = Vec::new();
    let from_env = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let home = crate::scratch::home().filter(|path| path.is_absolute());
    let (cache, temporary) = (from_env("XDG_CACHE_HOME"), from_env("TMPDIR"));
    let named = [
        (Some(root), "."),
        (data_root, "$EA_DATA_ROOT"),
        (cache.as_deref(), "$XDG_CACHE_HOME"),
        (temporary.as_deref(), "$TMPDIR"),
        (home.as_deref(), "~"),
    ];
    for (path, written) in named {
        let Some(path) = path else { continue };
        let plain = |path: &Path| path.display().to_string().trim_end_matches('/').to_string();
        let mut forms = vec![plain(path)];
        if let Ok(canonical) = path.canonicalize() {
            forms.push(plain(&canonical));
        }
        for form in forms {
            if windows && form.contains('\\') {
                pairs.push((form.replace('\\', "/"), written));
            }
            pairs.push((form, written));
        }
    }
    pairs.retain(|(path, _)| path.len() > 1);
    pairs.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
    pairs.iter().fold(text.to_string(), |text, (path, written)| text.replace(path.as_str(), written))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_shown_with_forward_slashes() {
        let path = Path::new("files").join("example").join("fan-hum.csv");
        assert_eq!(slashed(&path), "files/example/fan-hum.csv");
    }

    #[test]
    fn tidy_on_windows_also_writes_a_path_given_with_forward_slashes() {
        // R on Windows writes a path it built itself with `/` (`getwd()`, `file.path()`).
        let root = Path::new(r"C:\work\books");
        let said = "cannot open file 'C:/work/books/cases/x.rds'; also C:\\work\\books\\cases";
        assert_eq!(tidy_as(said, root, None, true), "cannot open file './cases/x.rds'; also .\\cases");
        assert_eq!(tidy_as(said, root, None, false), "cannot open file 'C:/work/books/cases/x.rds'; also .\\cases");
    }

    #[test]
    fn tidy_writes_the_nearer_name_of_a_path() {
        let root = Path::new("/nowhere/books");
        let data = Path::new("/nowhere/books/data");
        let said = "fatal: '/nowhere/books/data/files/a.csv' is outside '/nowhere/books/cases'";
        assert_eq!(tidy(said, root, Some(data)), "fatal: '$EA_DATA_ROOT/files/a.csv' is outside './cases'");
    }
}
