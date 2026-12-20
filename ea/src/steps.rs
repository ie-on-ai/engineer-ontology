//! `ea steps`: the Markdown block that tells a reader how to reproduce a case, for a report or a
//! README. It says what the reader needs, where the data comes from and how to cite it, the lines
//! that clone the repository and run `ea reproduce`, the same steps by hand, and what the
//! author's own run log shows.
//!
//! It is written for a reader with a new copy of the repository, so the paths are those of a new
//! copy: the data root is what `R/paths.R` says with `EA_DATA_ROOT` not set. It refuses a record
//! that a reader could not fetch, or should not see listed: one with no address for a file, one
//! from an archive, one not open or not published, and one whose listing holds the outcome.

use crate::datafiles::{self, RecordFiles};
use crate::text::{and_list, grouped};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

/// R's base packages, which come with R.
const BASE: [&str; 14] = [
    "base",
    "compiler",
    "datasets",
    "graphics",
    "grDevices",
    "grid",
    "methods",
    "parallel",
    "splines",
    "stats",
    "stats4",
    "tcltk",
    "tools",
    "utils",
];

/// `ea steps CASE`. The block goes to standard output; a refusal, each one found, to standard
/// error with exit code 1.
pub fn run(root: &Path, given: &str) -> ExitCode {
    let Some(case) = datafiles::one_name(given) else {
        eprintln!("ea: steps: {given}: a case is named by its folder under cases/, one name");
        return ExitCode::from(2);
    };
    if !root.join("cases").join(case).is_dir() {
        eprintln!("ea: steps: no case cases/{case}/");
        return ExitCode::from(2);
    }
    let mut problems = Vec::new();
    let names = datafiles::records_of_case(root, case, &mut problems).unwrap_or_default();
    let extras = crate::eajson::read(root, &mut problems);
    let records = match datafiles::read_all(root, &names, problems) {
        Ok(records) => records,
        Err(code) => return code,
    };

    let mut refusals: Vec<String> = records.iter().flat_map(refused).collect();
    let web = match remote(root) {
        None => {
            refusals.push("there is no remote origin, so the clone line cannot be written".to_string());
            None
        }
        Some(remote) => {
            let web = web_address(&remote);
            if web.is_none() {
                refusals.push("the remote origin is not a web address, so the clone line cannot be written".to_string());
            }
            web
        }
    };
    let data_root = datafiles::default_data_root(root);
    if data_root.is_none() {
        refusals.push("the data root of a new copy is not known: R/paths.R does not say".to_string());
    }
    let (Some(web), Some(data_root), true) = (web, data_root, refusals.is_empty()) else {
        for refusal in refusals {
            eprintln!("ea: steps: {refusal}");
        }
        return ExitCode::from(1);
    };
    crate::say(&block(root, case, &records, &extras, &web, &data_root));
    ExitCode::SUCCESS
}

/// Why a record cannot be in the block, each reason a line.
fn refused(record: &RecordFiles) -> Vec<String> {
    let name = &record.name;
    let mut said = Vec::new();
    for file in &record.files {
        match &file.address {
            _ if file.from_zip.is_some() => said.push(format!("{name}: {} comes from an archive, which ea does not unpack", file.place)),
            None => said.push(format!("{name}: {} has no address", file.place)),
            // A folder or a file:// address would put a path of the author's machine in the block.
            Some(address) if !address.starts_with("https://") && !address.starts_with("http://") => {
                said.push(format!("{name}: {} has an address that is not a web address", file.place));
            }
            Some(_) => {}
        }
        if file.sha256.is_none() {
            said.push(format!("{name}: {} has no sha256: use ea fetch {name} --fill", file.place));
        }
    }
    match record.publish.as_deref() {
        Some("yes") => {}
        Some(decision) => said.push(format!("{name}: publish is {decision}, not yes")),
        None => said.push(format!("{name}: publish is not given")),
    }
    match record.access.as_deref() {
        Some("open") => {}
        Some(access) => said.push(format!("{name}: access is {access}, not open")),
        None => said.push(format!("{name}: access is not given")),
    }
    if record.holds_outcome {
        said.push(format!("{name}: its listing holds the outcome"));
    }
    said
}

/// The block itself, for a case whose records all passed.
fn block(root: &Path, case: &str, records: &[RecordFiles], extras: &crate::eajson::EaJson, web: &str, data_root: &Path) -> String {
    let folder = root.join("cases").join(case);
    let title = fs::read_to_string(folder.join("case.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|case| case.get("title")?.as_str().map(str::to_string))
        .unwrap_or_else(|| case.to_string());
    let mut out: Vec<String> = vec![format!("## How to reproduce: {title}"), String::new(), "You need:".to_string()];

    let mut found = BTreeSet::new();
    for script in r_files(&folder).into_iter().chain(r_files(&root.join("R"))) {
        found.extend(packages_in(&String::from_utf8_lossy(&fs::read(script).unwrap_or_default())));
    }
    let not_on_cran = |name: &String| extras.packages.iter().any(|(listed, _)| listed == name);
    let cran: Vec<String> = found.iter().filter(|name| !BASE.contains(&name.as_str()) && !not_on_cran(name)).cloned().collect();
    let r = match r_version(&folder) {
        Some(version) => format!("R {version}"),
        None => "R".to_string(),
    };
    let mut needs = vec!["git and curl".to_string()];
    needs.push(match cran.as_slice() {
        [] => r,
        [one] => format!("{r}, with the package {one} from CRAN"),
        _ => format!("{r}, with the packages {} from CRAN", and_list(&cran)),
    });
    for (name, words) in extras.packages.iter().filter(|(name, _)| found.contains(name)) {
        needs.push(format!("{name}, which is not on CRAN: {words}"));
    }
    if folder.join("py").is_dir() {
        needs.push(format!("uv, for the case's Python in cases/{case}/py/"));
    }
    if !extras.tools.is_empty() {
        needs.push(format!("{}, on the command line", and_list(&extras.tools)));
    }
    let last = needs.len() - 1;
    out.extend(needs.iter().enumerate().map(|(i, need)| format!("- {need}{}", if i == last { "." } else { ";" })));

    out.extend([String::new(), "The data comes from its origin. It is not part of this repository.".to_string(), String::new()]);
    for record in records {
        let mut head = match &record.title {
            Some(title) => format!("- **{title}** (`{}`)", record.name),
            None => format!("- `{}`", record.name),
        };
        if let Some(page) = &record.source_page {
            head.push_str(&format!(", from {page}"));
        }
        if let Some(licence) = &record.licence {
            head.push_str(&format!(", licence {licence}"));
        }
        head.push('.');
        out.push(head);
        for file in &record.files {
            let name = file.rel.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let size = file.bytes.map(|bytes| format!("{} bytes, ", grouped(bytes))).unwrap_or_default();
            out.push(format!("  - `{name}`: {size}SHA-256 `{}`", file.sha256.as_deref().unwrap_or_default()));
        }
        if record.others_described {
            let at = record.source_page.as_ref().map(|page| format!(" at {page}")).unwrap_or_else(|| " in the record".to_string());
            out.push(format!("  - Other files are described{at}, not named here; ea fetches only the files above."));
        }
        if let Some(citation) = &record.citation {
            out.push(format!("  - Cite as: {citation}"));
        }
    }

    let clone_folder = web.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let clone_folder = clone_folder.strip_suffix(".git").unwrap_or(clone_folder);
    out.extend([
        String::new(),
        "With the tool (needs cargo):".to_string(),
        String::new(),
        "```sh".to_string(),
        format!("git clone {}", quoted(web)),
        format!("cd {}", quoted(clone_folder)),
        format!("bin/ea reproduce {}", quoted(case)),
        "```".to_string(),
        String::new(),
        "By hand:".to_string(),
        String::new(),
        "```sh".to_string(),
    ]);
    let inside = from_root(data_root, root);
    if inside.is_none() {
        out.push("export EA_DATA_ROOT=\"$PWD/data\"".to_string());
    }
    let written = |rel: &Path| match &inside {
        Some(inside) => quoted(&crate::datafiles::slashed(&inside.join(rel))),
        None if rel.as_os_str().is_empty() => "\"$EA_DATA_ROOT\"".to_string(),
        None => {
            let rest = crate::datafiles::slashed(rel);
            if quoted(&rest) == rest { format!("\"$EA_DATA_ROOT/{rest}\"") } else { format!("\"$EA_DATA_ROOT\"/{}", quoted(&rest)) }
        }
    };
    for record in records {
        for file in &record.files {
            let path = written(&file.rel);
            out.push(format!("mkdir -p {}", written(file.rel.parent().unwrap_or(Path::new("")))));
            out.push(format!("curl -L -o {path} {}", quoted(file.address.as_deref().unwrap_or_default())));
            out.push(format!("shasum -a 256 {path}   # {}", file.sha256.as_deref().unwrap_or_default()));
        }
    }
    let case_folder = quoted(&format!("cases/{case}"));
    out.extend([
        format!("Rscript {}", quoted(&format!("cases/{case}/run.R"))),
        format!("git status --short {case_folder}   # lists nothing when the rebuild is identical"),
        "```".to_string(),
        String::new(),
    ]);

    let runs = crate::scratch::of(root).map(|scratch| scratch.runs_of(case)).unwrap_or_default();
    if runs.iter().rev().find_map(|run| run.result.as_deref()) == Some("reproduced exactly") {
        out.push("On the author's machine a rerun from a fresh download is identical.".to_string());
    }
    out.push(
        "On another machine or version the last digits may differ; the verdicts should not. `bin/ea compare` says which it is. \
         Figures are rebuilt and not compared."
            .to_string(),
    );
    if let Some(run) = runs.iter().rev().find(|run| run.fresh && run.exit == 0) {
        let minutes = run.seconds.div_ceil(60).max(1);
        out.push(format!("The last full rebuild from an empty cache took {minutes} min on the author's machine."));
    }
    out.join("\n") + "\n"
}

/// The R version a case was last run with: the first line of its `out/session-info.txt`, when
/// that reads `R version X ...`.
fn r_version(folder: &Path) -> Option<String> {
    let text = fs::read_to_string(folder.join("out/session-info.txt")).ok()?;
    let rest = text.lines().next()?.strip_prefix("R version ")?;
    rest.split_whitespace().next().map(str::to_string)
}

/// Every R script under a folder, in name order.
fn r_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    paths.sort();
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            files.extend(r_files(&path));
        } else if path.extension().is_some_and(|ext| ext == "R" || ext == "r") {
            files.push(path);
        }
    }
    files
}

/// The URL of the remote `origin`, or None when there is none.
fn remote(root: &Path) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["remote", "get-url", "origin"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let url = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !url.is_empty()).then_some(url)
}

/// The packages a script names: in `library(x)`, `require(x)` and `requireNamespace("x")`, with
/// or without quotes, and before `::` or `:::`. A line is read up to its first `#`. Strings are
/// not parsed, so `"x::"` inside a string counts too, and so does a variable given to `library`.
fn packages_in(text: &str) -> BTreeSet<String> {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '_';
    let is_package = |name: &str| name.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
    let mut found = BTreeSet::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default();
        for call in ["library(", "require(", "requireNamespace("] {
            let mut from = 0;
            while let Some(at) = line[from..].find(call) {
                let start = from + at;
                from = start + call.len();
                if line[..start].chars().next_back().is_some_and(is_word) {
                    continue;
                }
                let rest = line[from..].trim_start().trim_start_matches(['"', '\'']);
                let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
                if is_package(&name) {
                    found.insert(name);
                }
            }
        }
        let mut from = 0;
        while let Some(at) = line[from..].find("::") {
            let end = from + at;
            from = end + 2;
            let before: Vec<char> = line[..end].chars().rev().take_while(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
            let name: String = before.into_iter().rev().collect();
            if is_package(&name) {
                found.insert(name);
            }
        }
    }
    found
}

/// A remote as a reader can clone it: an `https` address with no user name, password or token in
/// it. An `ssh` or `git` remote, or one written `user@host:path`, becomes the `https` address of
/// the same host and path. None for a folder (a Windows one, `C:\...` or `C:/...`, among them), a
/// `file://` address, or anything else.
fn web_address(remote: &str) -> Option<String> {
    let remote = remote.trim();
    let finish = |scheme: &str, host: &str, path: &str| {
        let path = path.trim_start_matches('/');
        (!host.is_empty() && !path.trim_end_matches('/').is_empty()).then(|| format!("{scheme}://{host}/{path}"))
    };
    let Some((scheme, rest)) = remote.split_once("://") else {
        // `user@host:path`, as git reads it: a colon before any slash.
        let (host, path) = remote.split_once(':')?;
        if host.contains('/') || remote.starts_with('.') {
            return None;
        }
        // A drive letter, as git reads it on Windows: `C:\...` is a folder, not the host `C`.
        if host.len() == 1 && host.chars().all(|c| c.is_ascii_alphabetic()) && path.starts_with(['\\', '/']) {
            return None;
        }
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        return finish("https", host, path);
    };
    let (authority, path) = rest.split_once('/')?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    match scheme {
        "https" | "http" => finish(scheme, host, path),
        "ssh" | "git" | "git+ssh" => finish("https", host.split(':').next()?, path),
        _ => None,
    }
}

/// A word for a shell line: as it is when made only of `A-Za-z0-9_./:@%+=,~-` and not starting
/// with `~`, else in single quotes, with a `'` in it written `'\''`.
fn quoted(word: &str) -> String {
    let plain = !word.is_empty() && !word.starts_with('~') && word.chars().all(|c| c.is_ascii_alphanumeric() || "_./:@%+=,~-".contains(c));
    if plain { word.to_string() } else { format!("'{}'", word.replace('\'', "'\\''")) }
}

/// A path from the root, when `path` lies inside it, as given or in canonical form.
fn from_root(path: &Path, root: &Path) -> Option<PathBuf> {
    let canonical = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let (path_canonical, root_canonical) = (canonical(path), canonical(root));
    if let Ok(inside) = path_canonical.strip_prefix(&root_canonical) {
        return Some(inside.to_path_buf());
    }
    path.strip_prefix(root).ok().map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_are_read_from_the_scripts() {
        let script = "library(a)\nlibrary(\"b\")\nrequire(c)\nsuppressPackageStartupMessages(library(d))\n\
                      requireNamespace(\"e\", quietly = TRUE)\nf::g()\nh.i:::j\n# library(k)\nx <- \"l::\"\n";
        let found: Vec<String> = packages_in(script).into_iter().collect();
        assert_eq!(found, ["a", "b", "c", "d", "e", "f", "h.i", "l"]);
    }

    #[test]
    fn web_address() {
        assert_eq!(super::web_address("git@example.org:owner/repo.git").as_deref(), Some("https://example.org/owner/repo.git"));
        assert_eq!(super::web_address("ssh://git@example.org:22/owner/repo.git").as_deref(), Some("https://example.org/owner/repo.git"));
        assert_eq!(
            super::web_address("https://someone:token@example.org/owner/repo.git").as_deref(),
            Some("https://example.org/owner/repo.git")
        );
        assert_eq!(super::web_address("/a/folder"), None);
        assert_eq!(super::web_address("file:///a/folder"), None);
        assert_eq!(super::web_address("../repo"), None);
        assert_eq!(super::web_address("C:\\work\\repo"), None);
        assert_eq!(super::web_address("C:/work/repo"), None);
    }

    #[test]
    fn quoted() {
        assert_eq!(super::quoted("data/x.csv"), "data/x.csv");
        assert_eq!(super::quoted("a b"), "'a b'");
        assert_eq!(super::quoted("it's"), "'it'\\''s'");
    }
}
