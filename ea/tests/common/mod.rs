//! Helpers shared by the tests: a private copy of a fixture, and the binary run on it.
#![allow(dead_code)]

pub mod mcp;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A private copy of a fixture. It is removed when dropped.
pub struct Scratch {
    pub root: PathBuf,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

static COPIES: AtomicUsize = AtomicUsize::new(0);

/// Copies `tests/fixtures/<fixture>` to a folder that no other test uses.
pub fn copy_of(fixture: &str) -> Scratch {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(fixture);
    let n = COPIES.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("ea-test-{}-{}-{}", fixture, std::process::id(), n));
    let _ = fs::remove_dir_all(&root);
    copy_dir(&from, &root);
    Scratch { root }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())) {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// Runs the binary on `root` and returns its exit code, standard output and standard error.
pub fn ea(root: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ea")).arg("--root").arg(root).args(args).env_remove("EA_ROOT").output().unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// Runs `ea check`, expects exit code 1, and returns the lines it prints about the books
/// themselves. A change to the books moves the generated text too, and the check says so in the
/// same run; what it says of a document or of the index is left out here, and
/// `tests/generated.rs` judges it.
pub fn problems_of_the_books(root: &Path) -> Vec<String> {
    let (code, out, _) = ea(root, &["check"]);
    assert_eq!(code, 1, "{out}");
    // A note is not a problem: it fails no check.
    let problem = |line: &&str| !line.starts_with("note: ") && !line.starts_with("docs/") && !line.starts_with("cases/index.json: ");
    out.lines().filter(problem).map(String::from).collect()
}

/// Writes a file under `root`, making its folders.
pub fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Reads a JSON file under `root`, changes it and writes it back.
pub fn edit(root: &Path, rel: &str, f: impl FnOnce(&mut serde_json::Value)) {
    let path = root.join(rel);
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{rel}: {e}"));
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rel}: {e}"));
    f(&mut value);
    fs::write(path, serde_json::to_string_pretty(&value).unwrap() + "\n").unwrap();
}

/// Deletes a file or a folder under `root`.
pub fn remove(root: &Path, rel: &str) {
    let path = root.join(rel);
    if path.is_dir() {
        fs::remove_dir_all(path).unwrap();
    } else {
        fs::remove_file(path).unwrap();
    }
}

/// The stand-in for `Rscript` that the reproduce commands' tests put first on `PATH`, on Unix. A
/// fixture's `run.R` is a shell script, so no test needs R. On Windows, which cannot run a shell
/// script as a program, the example `stand_in_rscript` does the same, as `Rscript.exe`. Asked for the data root, it answers as
/// `R/paths.R` does: `EA_DATA_ROOT` when that is set, else `EA_TEST_DATA_ROOT`; it fails when
/// neither is.
const STAND_IN_RSCRIPT: &str = "#!/bin/sh
# Stands in for Rscript in the tests of ea: a run.R here is a shell script.
case \"$*\" in
  *ea_data_root*) v=\"${EA_DATA_ROOT:-$EA_TEST_DATA_ROOT}\"; [ -n \"$v\" ] || exit 1; printf '%s' \"$v\"; exit 0 ;;
esac
exec sh \"$@\"
";

/// The variables a test of the reproduce commands sets itself; none is taken from the machine.
const TEST_VARIABLES: [&str; 6] = ["EA_ROOT", "EA_DATA_ROOT", "EA_CACHE", "EA_TEST_MAKE", "EA_TEST_SEEN", "EA_TEST_DATA_ROOT"];

/// Where the stand-in sits in the bench's tools, under the name `ea` runs: `bin/Rscript`, or
/// `bin/Rscript.exe` on Windows.
pub const STAND_IN: &str = if cfg!(windows) { "bin/Rscript.exe" } else { "bin/Rscript" };

/// A copy of a fixture, with a folder of tools beside it: `bin/Rscript`, the stand-in, and
/// `cache/`, which is the cache the tests give `ea` in place of the machine's.
pub struct Bench {
    pub books: Scratch,
    pub tools: Scratch,
}

/// A bench for `fixture`.
pub fn bench(fixture: &str) -> Bench {
    let books = copy_of(fixture);
    let n = COPIES.fetch_add(1, Ordering::SeqCst);
    let tools = std::env::temp_dir().join(format!("ea-tools-{}-{}", std::process::id(), n));
    let _ = fs::remove_dir_all(&tools);
    fs::create_dir_all(tools.join("bin")).unwrap();
    fs::create_dir_all(tools.join("cache")).unwrap();
    let rscript = tools.join(STAND_IN);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&rscript, STAND_IN_RSCRIPT).unwrap();
        fs::set_permissions(&rscript, fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(windows)]
    fs::copy(stand_in_exe(), &rscript).unwrap();
    Bench { books, tools: Scratch { root: tools } }
}

impl Bench {
    /// Runs the binary on the copy with the stand-in first on `PATH`, the bench's cache, and git
    /// kept from the machine's settings. `env` is applied last, so it may override any of these.
    pub fn ea(&self, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ea"));
        command.arg("--root").arg(&self.books.root).args(args);
        for name in TEST_VARIABLES {
            command.env_remove(name);
        }
        let old = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(std::iter::once(self.tools.root.join("bin")).chain(std::env::split_paths(&old))).unwrap();
        command.env("PATH", path).env("XDG_CACHE_HOME", self.tools.root.join("cache"));
        command.env("GIT_CONFIG_GLOBAL", null_device()).env("GIT_CONFIG_NOSYSTEM", "1");
        for (name, value) in env {
            command.env(name, value);
        }
        let out = command.output().unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    /// The data root of the copy, as the tests give it in `EA_DATA_ROOT`.
    pub fn data(&self) -> String {
        self.books.root.join("data").display().to_string()
    }

    /// Moves the data file `data/<rel>` of the copy to `origin/<rel>`, and gives its `file://`
    /// address, from its canonical path: the origin `ea fetch` gets it from, with no network.
    pub fn serve(&self, rel: &str) -> String {
        let from = self.books.root.join("data").join(rel);
        let to = self.books.root.join("origin").join(rel);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::rename(&from, &to).unwrap_or_else(|e| panic!("{rel}: {e}"));
        file_url(&to.canonicalize().unwrap())
    }

    /// The scratch `ea` keeps for the copy: `cache/ea/<key>`, where the key is the first 16 hex
    /// characters of the SHA-256 of the copy's canonical path.
    pub fn scratch_dir(&self) -> PathBuf {
        use sha2::{Digest, Sha256};
        let canonical = self.books.root.canonicalize().unwrap();
        #[cfg(unix)]
        let bytes = {
            use std::os::unix::ffi::OsStrExt;
            canonical.as_os_str().as_bytes().to_vec()
        };
        #[cfg(windows)]
        let bytes: Vec<u8> = {
            use std::os::windows::ffi::OsStrExt;
            canonical.as_os_str().encode_wide().flat_map(u16::to_le_bytes).collect()
        };
        let digest = Sha256::digest(&bytes);
        let key: String = digest.iter().map(|b| format!("{b:02x}")).collect::<String>()[..16].to_string();
        self.tools.root.join("cache").join("ea").join(key)
    }

    /// Makes the copy a git checkout with everything committed. Data and the scratch files a
    /// case leaves in `out/` are ignored, as a working repository ignores them.
    pub fn commit_all(&self) {
        put(&self.books.root, ".gitignore", "data/\ncases/*/out/scratch-*.txt\n");
        self.git(&["init", "-q"]);
        self.git(&["add", "-A"]);
        self.git(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            "fixture",
        ]);
    }

    /// Runs git in the copy, kept from the machine's settings; it must succeed.
    pub fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.books.root)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", null_device())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }
}

/// Sets a file's modification time far into the past, as a file left from an earlier run.
pub fn make_old(root: &Path, rel: &str) {
    let file = fs::File::options().write(true).open(root.join(rel)).unwrap();
    file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000)).unwrap();
}

/// Asserts that no path given, as given or canonical, and not the home folder, is in `text`.
pub fn no_path_in(text: &str, paths: &[&Path]) {
    let mut shown: Vec<String> = Vec::new();
    for path in paths {
        shown.push(path.display().to_string());
        if let Ok(canonical) = path.canonicalize() {
            shown.push(canonical.display().to_string());
        }
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.is_empty()
    {
        shown.push(home);
    }
    for path in shown {
        assert!(!text.contains(&path), "an absolute path is printed: {path}\n{text}");
    }
}

/// Each line as its words joined by one space.
pub fn squeezed(out: &str) -> Vec<String> {
    out.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

/// The file that reads as empty: `/dev/null` on Unix, `NUL` on Windows.
pub fn null_device() -> &'static str {
    if cfg!(windows) { "NUL" } else { "/dev/null" }
}

/// The `file://` address of an absolute path: `file:///C:/...` on Windows, without the `\\?\`
/// that a canonical Windows path starts with.
pub fn file_url(path: &Path) -> String {
    if cfg!(windows) {
        let text = path.display().to_string();
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        format!("file:///{}", text.replace('\\', "/"))
    } else {
        format!("file://{}", path.display())
    }
}

/// The stand-in on Windows: the example `stand_in_rscript`, which `cargo test` builds into
/// `examples/`, beside the `deps/` folder that holds the running test.
#[cfg(windows)]
fn stand_in_exe() -> PathBuf {
    let test = std::env::current_exe().unwrap();
    let exe = test.parent().unwrap().parent().unwrap().join("examples").join("stand_in_rscript.exe");
    assert!(exe.is_file(), "{}: missing; build it with cargo build -p ea --examples", exe.display());
    exe
}

/// Where `program` is on `PATH`, as a run would find it: with `.exe` on Windows.
pub fn which(program: &str) -> Option<PathBuf> {
    let name = if cfg!(windows) { format!("{program}.exe") } else { program.to_string() };
    std::env::split_paths(&std::env::var_os("PATH")?).map(|folder| folder.join(&name)).find(|path| path.is_file())
}

impl Bench {
    /// A `PATH` on which a run finds git and no `Rscript`, even on a machine whose R sits beside git
    /// in `/usr/bin`: the bench's `bin/`, holding a link to git on Unix; on Windows, `bin/` and then
    /// git's own folder, which R's installer does not share.
    pub fn path_with_git_alone(&self) -> String {
        let git = which("git").expect("git is on PATH");
        let bin = self.tools.root.join("bin");
        #[cfg(unix)]
        let folders = {
            std::os::unix::fs::symlink(&git, bin.join("git")).unwrap();
            vec![bin]
        };
        #[cfg(windows)]
        let folders = vec![bin, git.parent().unwrap().to_path_buf()];
        std::env::join_paths(folders).unwrap().into_string().unwrap()
    }
}

/// The folder of the made-up case that `with_desk` gives a desk.
pub const DESK_CASE: &str = "cases/2026-01-05-pump-seal";

/// Gives the pump case of the `books` copy the made-up desk: `desk.json` and `out/desk-days.csv`.
pub fn with_desk(s: &Scratch) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/desk");
    copy_dir(&from, &s.root.join(DESK_CASE));
}

/// The same, with the desk in Korean too.
pub fn with_desk_in_korean(s: &Scratch) {
    with_desk(s);
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/desk-ko.json");
    std::fs::copy(from, s.root.join(DESK_CASE).join("desk.json")).unwrap();
}
