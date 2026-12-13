//! Upgrading a tool to its latest release: the release is read, its version compared with the
//! running one, and, when asked, the archive for this system downloaded, checked against the
//! release's `SHA256SUMS`, unpacked into a temporary folder, and the one program taken from it
//! put in place of the old. Nothing else in the archive is touched: not the workbench, not the
//! skills, not the notes for agents.
//!
//! A tool gives its own reader of the release's JSON and its own SHA-256, so that this module
//! needs only the standard library. `http://` and `https://` addresses are read with `curl`;
//! `file://` addresses are read straight from disk, which is how the tests work offline.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// A release's version: three numbers, compared as numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// `X.Y.Z`, with or without a leading `v` or `V`; each part only digits.
pub fn parse_version(text: &str) -> Result<Version, String> {
    let trimmed = text.trim();
    let bare = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
    let parts: Vec<&str> = bare.split('.').collect();
    let number = |part: &str| -> Option<u64> {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    match parts.as_slice() {
        [major, minor, patch] => match (number(major), number(minor), number(patch)) {
            (Some(major), Some(minor), Some(patch)) => Ok(Version { major, minor, patch }),
            _ => Err(format!("not a version (X.Y.Z): {trimmed:?}")),
        },
        _ => Err(format!("not a version (X.Y.Z): {trimmed:?}")),
    }
}

/// The address of the latest release, as the releases API gives it.
pub const LATEST_RELEASE: &str = "https://api.github.com/repos/ie-on-ai/engineer-ontology/releases/latest";

/// The value of the first of `names` that is set and not empty.
pub fn first_env(names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| std::env::var(name).ok().filter(|value| !value.trim().is_empty()))
}

/// One file of a release, and where to download it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
}

/// A release: its tag, its version, its page and its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: Version,
    pub html_url: Option<String>,
    pub assets: Vec<ReleaseAsset>,
}

/// The systems a release has an archive for.
pub const SUPPORTED_TARGETS: [&str; 4] =
    ["aarch64-apple-darwin", "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl", "x86_64-pc-windows-msvc"];

/// The target of the archive built for a system, by `std::env::consts::OS` and `ARCH`.
pub fn target_for(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        ("linux", "x86_64") => Some("x86_64-unknown-linux-musl"),
        ("linux", "aarch64") => Some("aarch64-unknown-linux-musl"),
        ("windows", "x86_64") => Some("x86_64-pc-windows-msvc"),
        _ => None,
    }
}

/// What is said of a system that no archive is built for.
pub fn target_error(os: &str, arch: &str) -> String {
    format!("no release is built for this system ({os} on {arch}); there are archives for {}", SUPPORTED_TARGETS.join(", "))
}

/// The target to download for: the one given by hand when it is not empty, else this system's.
/// A target by hand must look like one: letters, digits, `_`, `.` and at least two `-`.
pub fn current_target(override_target: Option<&str>) -> Result<String, String> {
    if let Some(given) = override_target.map(str::trim).filter(|t| !t.is_empty()) {
        let well_formed = given.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
            && given.matches('-').count() >= 2
            && !given.starts_with(['-', '.']);
        return if well_formed { Ok(given.to_string()) } else { Err(format!("not a target: {given:?}")) };
    }
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    target_for(os, arch).map(str::to_string).ok_or_else(|| target_error(os, arch))
}

/// True for a target whose archive is a `.zip` and whose programs end in `.exe`.
pub fn is_windows(target: &str) -> bool {
    target.contains("windows")
}

/// The archive's name in a release: `engineer-ontology-{tag}-{target}.tar.gz`, or `.zip` for Windows.
pub fn archive_name(tag: &str, target: &str) -> String {
    let ext = if is_windows(target) { "zip" } else { "tar.gz" };
    format!("engineer-ontology-{tag}-{target}.{ext}")
}

/// The program's file name for a target: `ea`, or `ea.exe` for Windows.
pub fn binary_name(tool: &str, target: &str) -> String {
    if is_windows(target) { format!("{tool}.exe") } else { tool.to_string() }
}

/// The release's archive for `target`: the `.zip` for Windows, else the `.tar.gz`; a Windows
/// target falls back to a `.tar.gz` when there is no `.zip`.
pub fn find_archive<'a>(release: &'a ReleaseInfo, target: &str) -> Option<&'a ReleaseAsset> {
    let ending = |ext: &str| {
        let wanted = format!("-{target}.{ext}");
        release.assets.iter().find(move |asset| asset.name.ends_with(&wanted))
    };
    if is_windows(target) { ending("zip").or_else(|| ending("tar.gz")) } else { ending("tar.gz") }
}

/// The release's checksum list: the file named exactly `SHA256SUMS`.
pub fn find_sums(release: &ReleaseInfo) -> Option<&ReleaseAsset> {
    release.assets.iter().find(|asset| asset.name == "SHA256SUMS")
}

/// The lines of a checksum list as `(sha256, file name)`, the checksum in lowercase. A line is
/// `<64 hex>  <name>` (text) or `<64 hex> *<name>` (binary); a leading `./` on the name is
/// dropped, and blank lines are skipped.
pub fn parse_sha256sums(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut sums = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let bad = || format!("SHA256SUMS line {}: not `<sha256>  <file>`", n + 1);
        let (hex, rest) = line.split_at_checked(64).ok_or_else(bad)?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let name = rest.strip_prefix("  ").or_else(|| rest.strip_prefix(" *")).ok_or_else(bad)?;
        let name = name.strip_prefix("./").unwrap_or(name);
        if name.is_empty() {
            return Err(bad());
        }
        sums.push((hex.to_ascii_lowercase(), name.to_string()));
    }
    Ok(sums)
}

/// The SHA-256 that a checksum list gives for `asset_name`, in lowercase; none when the list
/// does not read or has no line for it.
pub fn expected_sha256(sums: &str, asset_name: &str) -> Option<String> {
    parse_sha256sums(sums).ok()?.into_iter().find(|(_, name)| name == asset_name).map(|(hex, _)| hex)
}

/// The path a `file://` address names: `file:///dir/file` or `file://localhost/dir/file`, with
/// `%XX` escapes decoded. On Windows, `file:///C:/dir` names `C:/dir`.
pub fn file_url_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let decoded = percent_decode(rest)?;
    let bytes = decoded.as_bytes();
    let drive = bytes.len() >= 3 && bytes[1].is_ascii_alphabetic() && bytes[2] == b':';
    let path = if cfg!(windows) && drive { &decoded[1..] } else { decoded.as_str() };
    Some(PathBuf::from(path))
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn is_http(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Runs `curl` on `url`, writing to `dest` or, without one, returning what it read.
fn curl(url: &str, dest: Option<&Path>, user_agent: &str) -> Result<Vec<u8>, String> {
    let mut command = Command::new("curl");
    command.args(["--fail", "--location", "--silent", "--show-error", "--header"]).arg(format!("User-Agent: {user_agent}"));
    if let Some(dest) = dest {
        command.arg("-o").arg(dest);
    }
    let out = command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("download failed: curl cannot be started ({})", e.kind()))?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let head = match out.status.code() {
        Some(code) => format!("download failed (curl exit {code})"),
        None => "download failed (curl was ended by a signal)".to_string(),
    };
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(match stderr.lines().map(str::trim).find(|line| !line.is_empty()) {
        Some(said) => format!("{head}: {said}: {url}"),
        None => format!("{head}: {url}"),
    })
}

fn unsupported(url: &str) -> String {
    format!("download failed: only https://, http:// and file:// addresses are read: {url}")
}

/// The text at `url`.
pub fn fetch_text(url: &str, user_agent: &str) -> Result<String, String> {
    let bytes = if let Some(path) = file_url_path(url) {
        fs::read(&path).map_err(|e| format!("download failed: {} cannot be read ({})", path.display(), e.kind()))?
    } else if is_http(url) {
        curl(url, None, user_agent)?
    } else {
        return Err(unsupported(url));
    };
    String::from_utf8(bytes).map_err(|_| format!("download failed: not text: {url}"))
}

/// Downloads `url` to `dest`, making its folders. When the download fails, nothing is left at `dest`.
pub fn download_to(url: &str, dest: &Path, user_agent: &str) -> Result<(), String> {
    if !is_http(url) && file_url_path(url).is_none() {
        return Err(unsupported(url));
    }
    if let Some(folder) = dest.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("download failed: the folder cannot be made ({})", e.kind()))?;
    }
    let done = match file_url_path(url) {
        Some(path) => {
            fs::copy(&path, dest).map(drop).map_err(|e| format!("download failed: {} cannot be read ({})", path.display(), e.kind()))
        }
        None => curl(url, Some(dest), user_agent).map(drop),
    };
    if done.is_err() {
        let _ = fs::remove_file(dest);
    }
    done
}

/// A folder of its own under the system's temporary folder, removed with all it holds when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    /// Makes `{prefix}-{process}-{time}` under the system's temporary folder.
    pub fn new(prefix: &str) -> io::Result<TempDir> {
        let dir = std::env::temp_dir().join(unique(prefix));
        fs::create_dir_all(&dir)?;
        Ok(TempDir(dir))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `{prefix}-{process}-{nanoseconds}-{count}`: a name no other call of this process gives.
fn unique(prefix: &str) -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{prefix}-{}-{nanos}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::SeqCst))
}

/// Unpacks `archive_path` into a fresh folder under `temp_dir` and returns the one regular file
/// in it named `bin_name`. Links are never followed or taken, so the file found is always inside
/// `temp_dir`. A `.tar.gz` is unpacked with `tar -xzf`; a `.zip` with `unzip -q`, or on Windows
/// with PowerShell's `Expand-Archive`. When it fails, the fresh folder is removed.
pub fn extract_single_binary(archive_path: &Path, bin_name: &str, temp_dir: &Path) -> Result<PathBuf, String> {
    let into = temp_dir.join(unique("unpacked"));
    fs::create_dir_all(&into).map_err(|e| format!("the archive cannot be unpacked: no folder for it ({})", e.kind()))?;
    let found = unpack(archive_path, &into).and_then(|()| find_binary(&into, bin_name));
    if found.is_err() {
        let _ = fs::remove_dir_all(&into);
    }
    found
}

fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    let name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut command = if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        let mut tar = Command::new("tar");
        tar.arg("-xzf").arg(archive).arg("-C").arg(into);
        tar
    } else if name.ends_with(".zip") {
        if cfg!(windows) {
            let mut shell = Command::new("powershell");
            shell
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "Expand-Archive -LiteralPath $env:UPGRADE_ARCHIVE -DestinationPath $env:UPGRADE_INTO -Force",
                ])
                .env("UPGRADE_ARCHIVE", archive)
                .env("UPGRADE_INTO", into);
            shell
        } else {
            let mut unzip = Command::new("unzip");
            unzip.arg("-q").arg("-o").arg(archive).arg("-d").arg(into);
            unzip
        }
    } else {
        return Err(format!("the archive cannot be unpacked: neither .tar.gz nor .zip: {name}"));
    };
    let program = command.get_program().to_string_lossy().into_owned();
    let out = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("the archive cannot be unpacked: {program} cannot be started ({})", e.kind()))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(match stderr.lines().map(str::trim).find(|line| !line.is_empty()) {
        Some(said) => format!("the archive cannot be unpacked ({program}: {said})"),
        None => format!("the archive cannot be unpacked ({program} failed)"),
    })
}

/// The one regular file named `bin_name` under `dir`, found without following links.
fn find_binary(dir: &Path, bin_name: &str) -> Result<PathBuf, String> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let entries = fs::read_dir(&folder).map_err(|e| format!("the unpacked archive cannot be read ({})", e.kind()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("the unpacked archive cannot be read ({})", e.kind()))?;
            let path = entry.path();
            let kind = fs::symlink_metadata(&path).map_err(|e| format!("the unpacked archive cannot be read ({})", e.kind()))?.file_type();
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file() && entry.file_name() == bin_name {
                found.push(path);
            }
        }
    }
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(format!("the archive holds no program named {bin_name}")),
        n => Err(format!("the archive holds {n} programs named {bin_name}, not one")),
    }
}

/// Puts `extracted_bin` in place of `dest_bin`, which need not be there yet. The new program is
/// first copied to a fresh file beside `dest_bin`, so on the same file system, made executable
/// (0755) on Unix, and then renamed over it, so that `dest_bin` is never half written. On Windows
/// a running program cannot be written over: the old one is first moved to `<name>.old`, which
/// is put back when the rename fails and removed, as far as Windows allows, when it succeeds.
pub fn install_binary(extracted_bin: &Path, dest_bin: &Path) -> Result<(), String> {
    let folder = dest_bin.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = dest_bin.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| "the program has no file name".to_string())?;
    let staging = folder.join(format!(".{}", unique(&format!("{name}.upgrade"))));
    let staged = fs::copy(extracted_bin, &staging)
        .map_err(|e| format!("the new program cannot be copied beside {} ({})", dest_bin.display(), e.kind()))
        .and_then(|_| executable(&staging))
        .and_then(|()| swap(&staging, dest_bin));
    if staged.is_err() {
        let _ = fs::remove_file(&staging);
    }
    staged
}

#[cfg(unix)]
fn executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("the new program cannot be made executable ({})", e.kind()))
}

#[cfg(not(unix))]
fn executable(_: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
fn swap(staging: &Path, dest: &Path) -> Result<(), String> {
    fs::rename(staging, dest).map_err(|e| format!("{} cannot be replaced ({})", dest.display(), e.kind()))
}

#[cfg(windows)]
fn swap(staging: &Path, dest: &Path) -> Result<(), String> {
    let mut old = dest.as_os_str().to_owned();
    old.push(".old");
    let old = PathBuf::from(old);
    let moved = dest.exists();
    if moved {
        let _ = fs::remove_file(&old);
        fs::rename(dest, &old).map_err(|e| format!("{} cannot be moved aside ({})", dest.display(), e.kind()))?;
    }
    if let Err(e) = fs::rename(staging, dest) {
        if moved {
            let _ = fs::rename(&old, dest);
        }
        return Err(format!("{} cannot be replaced ({})", dest.display(), e.kind()));
    }
    if moved {
        let _ = fs::remove_file(&old);
    }
    Ok(())
}

/// A JSON string, quoted and escaped.
pub fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What a tool asks of `run_upgrade`.
pub struct Ask<'a> {
    /// `ea` or `onto`: the program's name, without `.exe`.
    pub tool_name: &'a str,
    /// The running version, as `CARGO_PKG_VERSION` gives it.
    pub current_version: &'a str,
    /// The address of the release's JSON.
    pub release_url: &'a str,
    /// A target given by hand, else this system's.
    pub target_override: Option<&'a str>,
    /// Download, check and install; without it, only say what would be done.
    pub apply: bool,
    /// Print JSON, not text.
    pub json: bool,
    /// Install into this folder; without it, in place of the running program.
    pub dest_dir: Option<&'a Path>,
    /// The tool's reader of the release's JSON.
    pub parse_release: fn(&str) -> Result<ReleaseInfo, String>,
    /// The tool's SHA-256 of a file, in hex.
    pub sha256_file: fn(&Path) -> Result<String, String>,
}

/// What `run_upgrade` found and did, to be said as text or as JSON.
#[derive(Debug, Default)]
struct Report {
    tool: String,
    current: String,
    target: Option<String>,
    latest: Option<String>,
    tag: Option<String>,
    release: Option<String>,
    update_available: Option<bool>,
    archive: Option<String>,
    sha256: Option<String>,
    installed: Option<String>,
    next: Option<String>,
}

/// What to print: on standard output, on standard error, and whether it went well.
#[derive(Debug)]
pub struct Outcome {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Checks the latest release and, with `apply`, installs it. A failure at any step leaves the
/// old program as it was: every check is made before the program is replaced.
pub fn run_upgrade(ask: &Ask) -> Outcome {
    let mut report = Report { tool: ask.tool_name.to_string(), current: ask.current_version.to_string(), ..Report::default() };
    let result = steps(ask, &mut report);
    match result {
        Ok(status) if ask.json => Outcome { ok: true, stdout: as_json(&report, status, None), stderr: String::new() },
        Ok(status) => Outcome { ok: true, stdout: as_text(&report, status), stderr: String::new() },
        Err(error) if ask.json => Outcome { ok: false, stdout: as_json(&report, "error", Some(&error)), stderr: String::new() },
        Err(error) => Outcome { ok: false, stdout: String::new(), stderr: format!("{}: upgrade: {error}\n", ask.tool_name) },
    }
}

fn steps(ask: &Ask, report: &mut Report) -> Result<&'static str, String> {
    let current = parse_version(ask.current_version)?;
    let target = current_target(ask.target_override)?;
    report.target = Some(target.clone());
    let agent = format!("{}/{}", ask.tool_name, ask.current_version);
    let text = fetch_text(ask.release_url, &agent)?;
    let release = (ask.parse_release)(&text).map_err(|e| format!("the release does not read: {e}"))?;
    report.latest = Some(release.version.to_string());
    report.tag = Some(release.tag.clone());
    report.release = release.html_url.clone();
    let newer = release.version > current;
    report.update_available = Some(newer);
    if !newer {
        return Ok("up-to-date");
    }
    let archive = find_archive(&release, &target).ok_or_else(|| {
        format!("release {} has no archive for {target} (looked for {})", release.tag, archive_name(&release.tag, &target))
    })?;
    report.archive = Some(archive.name.clone());
    if !ask.apply {
        report.next = Some(format!("{} upgrade --apply", ask.tool_name));
        return Ok("available");
    }
    let bin_name = binary_name(ask.tool_name, &target);
    let dest = match ask.dest_dir {
        Some(dir) if dir.is_dir() => dir.join(&bin_name),
        Some(dir) => return Err(format!("--dir: not a folder: {}", dir.display())),
        None => {
            let running = std::env::current_exe().map_err(|e| format!("the running program cannot be found ({})", e.kind()))?;
            fs::canonicalize(&running).unwrap_or(running)
        }
    };
    let sums_asset = find_sums(&release).ok_or_else(|| format!("release {} has no SHA256SUMS", release.tag))?;
    let sums = fetch_text(&sums_asset.download_url, &agent)?;
    let expected = expected_sha256(&sums, &archive.name).ok_or_else(|| format!("SHA256SUMS has no line for {}", archive.name))?;
    let work = TempDir::new(&format!("{}-upgrade", ask.tool_name)).map_err(|e| format!("no temporary folder ({})", e.kind()))?;
    let downloaded = work.path().join(&archive.name);
    download_to(&archive.download_url, &downloaded, &agent)?;
    let found = (ask.sha256_file)(&downloaded)?.to_ascii_lowercase();
    if found != expected {
        return Err(format!("SHA-256 of {} does not match SHA256SUMS: expected {expected}, got {found}", archive.name));
    }
    report.sha256 = Some(found);
    let program = extract_single_binary(&downloaded, &bin_name, work.path())?;
    install_binary(&program, &dest)?;
    report.installed = Some(dest.display().to_string());
    Ok("installed")
}

fn as_text(report: &Report, status: &str) -> String {
    let mut out = format!("{} {} ({})\n", report.tool, report.current, report.target.as_deref().unwrap_or("?"));
    let latest = report.latest.as_deref().unwrap_or("?");
    let tag = report.tag.as_deref().unwrap_or("?");
    match &report.release {
        Some(page) => out.push_str(&format!("latest: {latest} ({tag}) {page}\n")),
        None => out.push_str(&format!("latest: {latest} ({tag})\n")),
    }
    match status {
        "up-to-date" => out.push_str(&format!("{} is up to date\n", report.tool)),
        "available" => {
            out.push_str(&format!("upgrade available: {}\n", report.archive.as_deref().unwrap_or("?")));
            if let Some(next) = &report.next {
                out.push_str(&format!("next: {next}\n"));
            }
        }
        _ => {
            out.push_str(&format!(
                "sha256: verified {} ({})\n",
                report.sha256.as_deref().unwrap_or("?"),
                report.archive.as_deref().unwrap_or("?")
            ));
            out.push_str(&format!("installed: {} ({} -> {latest})\n", report.installed.as_deref().unwrap_or("?"), report.current));
        }
    }
    out
}

fn as_json(report: &Report, status: &str, error: Option<&str>) -> String {
    let text = |value: &Option<String>| value.as_deref().map_or("null".to_string(), json_string);
    let mut fields = vec![
        ("tool", json_string(&report.tool)),
        ("status", json_string(status)),
        ("current", json_string(&report.current)),
        ("target", text(&report.target)),
        ("latest", text(&report.latest)),
        ("tag", text(&report.tag)),
        ("release", text(&report.release)),
        ("update_available", report.update_available.map_or("null".to_string(), |b| b.to_string())),
        ("archive", text(&report.archive)),
        ("sha256", text(&report.sha256)),
        ("sha256_verified", report.sha256.is_some().to_string()),
        ("installed", text(&report.installed)),
        ("next", text(&report.next)),
    ];
    if let Some(error) = error {
        fields.push(("error", json_string(error)));
    }
    let body: Vec<String> = fields.iter().map(|(key, value)| format!("  {}: {value}", json_string(key))).collect();
    format!("{{\n{}\n}}\n", body.join(",\n"))
}

#[cfg(test)]
mod tests {

    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("frame-upgrade-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn url_of(path: &Path) -> String {
        let text = path.to_string_lossy().replace('\\', "/");
        if text.starts_with('/') { format!("file://{text}") } else { format!("file:///{text}") }
    }

    fn asset(name: &str) -> ReleaseAsset {
        ReleaseAsset { name: name.to_string(), download_url: format!("https://example.org/{name}") }
    }

    fn release(tag: &str, names: &[&str]) -> ReleaseInfo {
        ReleaseInfo {
            tag: tag.to_string(),
            version: parse_version(tag).unwrap(),
            html_url: None,
            assets: names.iter().map(|name| asset(name)).collect(),
        }
    }

    #[test]
    fn versions_parse_with_or_without_a_leading_v() {
        assert_eq!(parse_version("0.2.1"), Ok(Version { major: 0, minor: 2, patch: 1 }));
        assert_eq!(parse_version("v1.10.0"), Ok(Version { major: 1, minor: 10, patch: 0 }));
        assert_eq!(parse_version("V3.0.7"), Ok(Version { major: 3, minor: 0, patch: 7 }));
        assert_eq!(parse_version(" v0.3.0\n"), Ok(Version { major: 0, minor: 3, patch: 0 }));
    }

    #[test]
    fn versions_that_are_not_three_numbers_are_refused() {
        for bad in ["", "v", "1", "1.2", "1.2.3.4", "1..3", "a.b.c", "1.2.x", "1.2.3-rc1", "-1.2.3", "1.2.+3", "vv1.2.3"] {
            assert!(parse_version(bad).is_err(), "{bad:?} parsed");
        }
    }

    #[test]
    fn versions_compare_by_number_not_by_text() {
        assert!(parse_version("0.10.0").unwrap() > parse_version("0.9.9").unwrap());
        assert!(parse_version("1.0.0").unwrap() > parse_version("0.99.99").unwrap());
        assert_eq!(parse_version("0.2.1").unwrap().to_string(), "0.2.1");
    }

    #[test]
    fn the_four_published_systems_have_targets() {
        assert_eq!(target_for("macos", "aarch64"), Some("aarch64-apple-darwin"));
        assert_eq!(target_for("linux", "x86_64"), Some("x86_64-unknown-linux-musl"));
        assert_eq!(target_for("linux", "aarch64"), Some("aarch64-unknown-linux-musl"));
        assert_eq!(target_for("windows", "x86_64"), Some("x86_64-pc-windows-msvc"));
        assert_eq!(target_for("macos", "x86_64"), None);
        assert_eq!(target_for("freebsd", "x86_64"), None);
    }

    #[test]
    fn an_unpublished_system_is_named_in_the_error() {
        let err = target_error("freebsd", "riscv64");
        assert!(err.contains("freebsd") && err.contains("riscv64"), "{err}");
        for target in SUPPORTED_TARGETS {
            assert!(err.contains(target), "{err}");
        }
    }

    #[test]
    fn a_target_given_by_hand_is_used_when_well_formed() {
        assert_eq!(current_target(Some("x86_64-unknown-linux-musl")), Ok("x86_64-unknown-linux-musl".to_string()));
        assert_eq!(current_target(Some("  aarch64-apple-darwin ")), Ok("aarch64-apple-darwin".to_string()));
        for bad in ["../x", "a b-c-d", "x86_64", "a/b-c", "x86_64-unknown-linux-musl;rm"] {
            assert!(current_target(Some(bad)).is_err(), "{bad:?} taken");
        }
    }

    #[test]
    fn an_empty_target_by_hand_means_this_system() {
        assert_eq!(current_target(Some("")), current_target(None));
        let here = target_for(std::env::consts::OS, std::env::consts::ARCH);
        assert_eq!(current_target(None).ok().as_deref(), here);
    }

    #[test]
    fn archive_names_follow_the_release() {
        assert_eq!(archive_name("v0.3.0", "aarch64-apple-darwin"), "engineer-ontology-v0.3.0-aarch64-apple-darwin.tar.gz");
        assert_eq!(archive_name("v0.3.0", "x86_64-pc-windows-msvc"), "engineer-ontology-v0.3.0-x86_64-pc-windows-msvc.zip");
    }

    #[test]
    fn the_archive_for_a_target_is_found() {
        let names = [
            "engineer-ontology-v0.3.0-aarch64-apple-darwin.tar.gz",
            "engineer-ontology-v0.3.0-x86_64-unknown-linux-musl.tar.gz",
            "engineer-ontology-v0.3.0-aarch64-unknown-linux-musl.tar.gz",
            "engineer-ontology-v0.3.0-x86_64-pc-windows-msvc.zip",
            "SHA256SUMS",
        ];
        let rel = release("v0.3.0", &names);
        assert_eq!(find_archive(&rel, "x86_64-unknown-linux-musl").map(|a| a.name.as_str()), Some(names[1]));
        assert_eq!(find_archive(&rel, "aarch64-unknown-linux-musl").map(|a| a.name.as_str()), Some(names[2]));
        assert_eq!(find_archive(&rel, "x86_64-pc-windows-msvc").map(|a| a.name.as_str()), Some(names[3]));
        assert!(find_archive(&rel, "riscv64-unknown-linux-musl").is_none());
        assert_eq!(find_sums(&rel).map(|a| a.name.as_str()), Some("SHA256SUMS"));
    }

    #[test]
    fn a_windows_target_falls_back_to_a_tar_gz() {
        let rel = release("v0.3.0", &["engineer-ontology-v0.3.0-x86_64-pc-windows-msvc.tar.gz"]);
        assert_eq!(
            find_archive(&rel, "x86_64-pc-windows-msvc").map(|a| a.name.as_str()),
            Some("engineer-ontology-v0.3.0-x86_64-pc-windows-msvc.tar.gz")
        );
    }

    #[test]
    fn the_checksum_list_must_be_named_exactly() {
        let rel = release("v0.3.0", &["SHA256SUMS.asc", "sha256sums"]);
        assert!(find_sums(&rel).is_none());
    }

    const A: &str = "7a6e9bafe485b158aeedaebc53118ca6ac973a508985b162dae2eaf9bc9d3822";
    const B: &str = "152d9b7c9fa301abbbc8925fb6617d47b12b459d87c689de970f331aa92a9d13";

    #[test]
    fn checksum_lists_read_in_text_and_binary_form() {
        let text = format!("{A}  one.tar.gz\n\n{} *./two.zip\r\n", B.to_uppercase());
        assert_eq!(parse_sha256sums(&text), Ok(vec![(A.to_string(), "one.tar.gz".to_string()), (B.to_string(), "two.zip".to_string())]));
        assert_eq!(expected_sha256(&text, "two.zip"), Some(B.to_string()));
        assert_eq!(expected_sha256(&text, "one.tar.gz"), Some(A.to_string()));
        assert_eq!(expected_sha256(&text, "three.tar.gz"), None);
    }

    #[test]
    fn a_bad_checksum_line_is_refused() {
        for bad in ["abc  one.tar.gz", &format!("{A}one.tar.gz"), &format!("{A}  "), &format!("{}  x", &A[..63])] {
            assert!(parse_sha256sums(bad).is_err(), "{bad:?} read");
        }
        assert_eq!(expected_sha256("not a list", "one.tar.gz"), None);
    }

    #[test]
    fn file_urls_are_read_and_copied() {
        let dir = scratch("file-urls");
        let source = dir.join("release.json");
        fs::write(&source, "{\"tag_name\":\"v1.2.3\"}").unwrap();
        assert_eq!(fetch_text(&url_of(&source), "test/0").unwrap(), "{\"tag_name\":\"v1.2.3\"}");
        let copy = dir.join("deep/copy.json");
        download_to(&url_of(&source), &copy, "test/0").unwrap();
        assert_eq!(fs::read_to_string(&copy).unwrap(), "{\"tag_name\":\"v1.2.3\"}");
        assert!(fetch_text(&url_of(&dir.join("missing")), "test/0").is_err());
        assert!(download_to(&url_of(&dir.join("missing")), &dir.join("x"), "test/0").is_err());
        assert!(!dir.join("x").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn other_url_schemes_are_refused() {
        assert!(fetch_text("ftp://example.org/x", "test/0").is_err());
        assert!(fetch_text("release.json", "test/0").is_err());
    }

    #[test]
    fn file_urls_turn_into_paths() {
        assert_eq!(file_url_path("file:///tmp/a%20b/c.json"), Some(PathBuf::from("/tmp/a b/c.json")));
        assert_eq!(file_url_path("file://localhost/tmp/c.json"), Some(PathBuf::from("/tmp/c.json")));
        assert_eq!(file_url_path("https://example.org/c.json"), None);
    }

    /// A `.tar.gz` holding `engineer-ontology-v9.9.9-x/` with the program and other files beside it.
    fn packed(dir: &Path, bin: &str, body: &str) -> PathBuf {
        let top = dir.join("pack/engineer-ontology-v9.9.9-x");
        fs::create_dir_all(top.join("workbench")).unwrap();
        fs::write(top.join(bin), body).unwrap();
        fs::write(top.join("workbench/index.html"), "<p>workbench</p>").unwrap();
        fs::write(top.join("AGENTS.md"), "agents").unwrap();
        let archive = dir.join("pack.tar.gz");
        let status = std::process::Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(dir.join("pack"))
            .arg("engineer-ontology-v9.9.9-x")
            .status()
            .unwrap();
        assert!(status.success());
        archive
    }

    #[test]
    fn the_program_alone_is_found_in_the_archive() {
        let dir = scratch("extract");
        let archive = packed(&dir, "ea", "new program");
        let work = dir.join("work");
        fs::create_dir_all(&work).unwrap();
        let found = extract_single_binary(&archive, "ea", &work).unwrap();
        assert_eq!(found.file_name().unwrap(), "ea");
        assert!(found.starts_with(&work));
        assert_eq!(fs::read_to_string(&found).unwrap(), "new program");
        assert!(extract_single_binary(&archive, "onto", &work).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_archive_that_does_not_unpack_is_an_error() {
        let dir = scratch("bad-archive");
        let archive = dir.join("bad.tar.gz");
        fs::write(&archive, "not an archive").unwrap();
        let work = dir.join("work");
        fs::create_dir_all(&work).unwrap();
        assert!(extract_single_binary(&archive, "ea", &work).is_err());
        assert!(extract_single_binary(&dir.join("bad.rar"), "ea", &work).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_named_like_the_program_is_not_taken() {
        let dir = scratch("link");
        let top = dir.join("pack/top");
        fs::create_dir_all(&top).unwrap();
        fs::write(dir.join("outside"), "outside").unwrap();
        std::os::unix::fs::symlink(dir.join("outside"), top.join("ea")).unwrap();
        let archive = dir.join("pack.tar.gz");
        let status =
            std::process::Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(dir.join("pack")).arg("top").status().unwrap();
        assert!(status.success());
        let work = dir.join("work");
        fs::create_dir_all(&work).unwrap();
        assert!(extract_single_binary(&archive, "ea", &work).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_program_is_put_in_place_and_nothing_else_is_left() {
        let dir = scratch("install");
        let new = dir.join("new-ea");
        fs::write(&new, "new").unwrap();
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("ea"), "old").unwrap();
        install_binary(&new, &bin.join("ea")).unwrap();
        assert_eq!(fs::read_to_string(bin.join("ea")).unwrap(), "new");
        let left: Vec<_> = fs::read_dir(&bin).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, vec![std::ffi::OsString::from("ea")]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(bin.join("ea")).unwrap().permissions().mode() & 0o777, 0o755);
        }
        install_binary(&new, &bin.join("fresh")).unwrap();
        assert_eq!(fs::read_to_string(bin.join("fresh")).unwrap(), "new");
        assert!(install_binary(&dir.join("missing"), &bin.join("ea")).is_err());
        assert_eq!(fs::read_to_string(bin.join("ea")).unwrap(), "new");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn json_strings_are_escaped() {
        assert_eq!(json_string("a\"b\\c\nd\u{1}"), "\"a\\\"b\\\\c\\nd\\u0001\"");
    }

    #[test]
    fn a_temporary_folder_goes_when_dropped() {
        let path = {
            let dir = TempDir::new("frame-upgrade-test").unwrap();
            fs::write(dir.path().join("x"), "x").unwrap();
            dir.path().to_path_buf()
        };
        assert!(!path.exists());
    }
}
