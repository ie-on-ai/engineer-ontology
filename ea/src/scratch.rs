//! The tool's scratch: `<base>/ea/<key>/`, outside the repository. `<base>` is `XDG_CACHE_HOME`
//! when that is set and absolute, else `~/.cache`, and on Windows without `HOME`,
//! `%USERPROFILE%\.cache`; `<key>` is the first 16 hex characters of the
//! SHA-256 of the root's canonical path, so two checkouts never share a copy or a log, and the
//! folder names no repository.
//!
//! It holds `last/<case>/`, the results from before the case's last run; `fresh/<case>-<n>/`, the
//! empty caches of `ea run --fresh`; `runs/<case>-<n>.log`, the output of a run `ea reproduce`
//! made; and `runs.log`, one line per run.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub struct Scratch {
    pub dir: PathBuf,
    /// The base came from `XDG_CACHE_HOME`, which is then how a path in it is printed.
    from_xdg: bool,
}

/// One line of `runs.log`: the case, when the run started, the whole seconds it took, whether
/// its cache was fresh, its exit code, and, for a run made by `ea reproduce`, its result.
#[derive(Debug, PartialEq)]
pub struct RunLine {
    pub case: String,
    pub start: u64,
    pub seconds: u64,
    pub fresh: bool,
    pub exit: i32,
    pub result: Option<String>,
}

impl RunLine {
    /// The line as the log holds it, fields parted by tabs.
    fn text(&self) -> String {
        let mut fields = vec![
            self.case.clone(),
            crate::clock::utc_text(self.start),
            self.seconds.to_string(),
            if self.fresh { "fresh" } else { "cached" }.to_string(),
            self.exit.to_string(),
        ];
        fields.extend(self.result.clone());
        fields.join("\t")
    }

    /// A line of the log, or None when it is not one.
    fn parse(line: &str) -> Option<RunLine> {
        let fields: Vec<&str> = line.split('\t').collect();
        if !(5..=6).contains(&fields.len()) {
            return None;
        }
        Some(RunLine {
            case: fields[0].to_string(),
            start: crate::clock::secs_of(fields[1])?,
            seconds: fields[2].parse().ok()?,
            fresh: match fields[3] {
                "fresh" => true,
                "cached" => false,
                _ => return None,
            },
            exit: fields[4].parse().ok()?,
            result: fields.get(5).map(|result| result.to_string()),
        })
    }
}

/// The scratch of the repository at `root`. Nothing is created.
pub fn of(root: &Path) -> Result<Scratch, String> {
    const UNKNOWN: &str = "the scratch folder is not known: set XDG_CACHE_HOME or HOME";
    let canonical = root.canonicalize().map_err(|e| format!("the root cannot be read ({})", e.kind()))?;
    let digest = <sha2::Sha256 as sha2::Digest>::digest(path_bytes(&canonical));
    let key = crate::hash::hex(&digest)[..16].to_string();
    let profile = if cfg!(windows) { std::env::var_os("USERPROFILE") } else { None };
    let (base, from_xdg) =
        cache_base(std::env::var_os("XDG_CACHE_HOME"), std::env::var_os("HOME"), profile).ok_or_else(|| UNKNOWN.to_string())?;
    Ok(Scratch { dir: base.join("ea").join(key), from_xdg })
}

/// The folder the scratch goes under, and whether it came from `XDG_CACHE_HOME`: that folder when
/// it is absolute, else `.cache` under `home`, else `.cache` under `profile` (Windows'
/// `USERPROFILE`, for a Windows that sets no `HOME`). An empty value counts as unset.
fn cache_base(xdg: Option<OsString>, home: Option<OsString>, profile: Option<OsString>) -> Option<(PathBuf, bool)> {
    if let Some(base) = xdg.map(PathBuf::from).filter(|path| path.is_absolute()) {
        return Some((base, true));
    }
    Some((home_of(home, profile)?.join(".cache"), false))
}

/// The home folder: `HOME`, else on Windows `USERPROFILE`, for a Windows that sets no `HOME`.
pub fn home() -> Option<PathBuf> {
    home_of(std::env::var_os("HOME"), if cfg!(windows) { std::env::var_os("USERPROFILE") } else { None })
}

/// `home`, else `profile`; an empty value counts as unset.
fn home_of(home: Option<OsString>, profile: Option<OsString>) -> Option<PathBuf> {
    home.filter(|home| !home.is_empty()).or_else(|| profile.filter(|profile| !profile.is_empty())).map(PathBuf::from)
}

/// The bytes of a path that its key is made from: the path's own bytes on Unix, and on Windows
/// its UTF-16 units, low byte first.
#[cfg(unix)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(windows)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().flat_map(u16::to_le_bytes).collect()
}

impl Scratch {
    /// The copy of a case's results from before its last run.
    pub fn last(&self, case: &str) -> PathBuf {
        self.dir.join("last").join(case)
    }

    pub fn log(&self) -> PathBuf {
        self.dir.join("runs.log")
    }

    /// A new, empty folder for one fresh run of `case`: `fresh/<case>-<n>`, where `n` is one more
    /// than the largest already there. A folder kept from a failed run keeps its number.
    pub fn new_fresh(&self, case: &str) -> io::Result<PathBuf> {
        let folder = next(&self.dir.join("fresh"), case, "")?;
        fs::create_dir(&folder)?;
        Ok(folder)
    }

    /// A new, empty file for the output of one run of `case`: `runs/<case>-<n>.log`, numbered as
    /// `new_fresh` numbers.
    pub fn new_run_log(&self, case: &str) -> io::Result<PathBuf> {
        let file = next(&self.dir.join("runs"), case, ".log")?;
        fs::File::create_new(&file)?;
        Ok(file)
    }

    /// A path in the scratch as printed: under `$XDG_CACHE_HOME` or `~/.cache`, never whole.
    pub fn shown(&self, path: &Path) -> String {
        let base = if self.from_xdg { "$XDG_CACHE_HOME" } else { "~/.cache" };
        let key = self.dir.file_name().map(|key| key.to_string_lossy().into_owned()).unwrap_or_default();
        match path.strip_prefix(&self.dir) {
            Ok(inside) if inside.as_os_str().is_empty() => format!("{base}/ea/{key}"),
            Ok(inside) => format!("{base}/ea/{key}/{}", crate::datafiles::slashed(inside)),
            Err(_) => format!("{base}/ea/{key}/..."),
        }
    }

    /// Adds a line to the run log, making the scratch when it is not there.
    pub fn append(&self, line: &RunLine) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let mut log = fs::OpenOptions::new().create(true).append(true).open(self.log())?;
        writeln!(log, "{}", line.text())
    }

    /// The log's last line for `case`. Lines that do not read are passed over.
    pub fn last_run_of(&self, case: &str) -> Option<RunLine> {
        self.runs_of(case).pop()
    }

    /// The log's lines for `case`, oldest first. Lines that do not read are passed over.
    pub fn runs_of(&self, case: &str) -> Vec<RunLine> {
        let text = fs::read_to_string(self.log()).unwrap_or_default();
        text.lines().filter_map(RunLine::parse).filter(|line| line.case == case).collect()
    }
}

/// `<parent>/<case>-<n><suffix>`, where `n` is one more than the largest there, making `parent`.
fn next(parent: &Path, case: &str, suffix: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(parent)?;
    let prefix = format!("{case}-");
    let largest = fs::read_dir(parent)?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            name.to_str()?.strip_prefix(&prefix)?.strip_suffix(suffix)?.parse::<u32>().ok()
        })
        .max()
        .unwrap_or(0);
    Ok(parent.join(format!("{case}-{}{suffix}", largest + 1)))
}

/// Copies a folder and all under it. Only plain files and folders are copied.
pub fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_base_is_xdg_then_home_then_the_user_profile() {
        let s = |v: &str| Some(OsString::from(v));
        let abs = std::env::temp_dir().join("cache");
        let (h, p) = (std::env::temp_dir().join("h"), std::env::temp_dir().join("p"));
        let o = |v: &Path| Some(v.as_os_str().to_owned());
        assert_eq!(cache_base(o(&abs), o(&h), o(&p)), Some((abs.clone(), true)));
        assert_eq!(cache_base(s("relative"), o(&h), None), Some((h.join(".cache"), false)));
        assert_eq!(cache_base(None, s(""), o(&p)), Some((p.join(".cache"), false)));
        assert_eq!(cache_base(None, None, o(&p)), Some((p.join(".cache"), false)));
        assert_eq!(cache_base(None, None, None), None);
        assert_eq!(cache_base(None, None, s("")), None);
    }

    #[test]
    fn a_log_line_reads_back() {
        let line = RunLine { case: "a-case".into(), start: 1_796_724_930, seconds: 61, fresh: true, exit: 0, result: None };
        assert_eq!(line.text(), "a-case\t2026-12-08T10:15:30Z\t61\tfresh\t0");
        assert_eq!(RunLine::parse(&line.text()), Some(line));
        let with_result = "a-case\t2026-12-08T10:15:30Z\t61\tfresh\t0\treproduced exactly";
        assert_eq!(RunLine::parse(with_result).unwrap().result.as_deref(), Some("reproduced exactly"));
        assert_eq!(RunLine::parse("a-case\tyesterday\t61\tfresh\t0"), None);
    }
}
