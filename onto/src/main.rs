//! onto: the books a repository declares in its `ontology.json`, read from its files as they are.

mod upgrade;

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use frame::problem::Problem;
use onto::{books, counts, declaration, documents, index, sql, turtle};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "onto",
    version,
    about = "The books a repository declares in its ontology.json, read from its files as they are",
    arg_required_else_help = true,
    after_help = AFTER_HELP
)]
struct Cli {
    /// The repository's root. Without it: ONTO_ROOT, else the nearest folder above that holds ontology.json.
    #[arg(long, global = true, value_name = "DIR")]
    root: Option<PathBuf>,

    /// Check for a newer release of onto, as `onto upgrade` does; needs no repository.
    #[arg(long)]
    upgrade: bool,

    /// With --upgrade: download the release, check its SHA-256 and replace this program.
    #[arg(long, requires = "upgrade")]
    apply: bool,

    /// With --upgrade --apply: install into DIR, not in place of this program.
    #[arg(long, value_name = "DIR", requires = "upgrade")]
    dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

/// The guide after the options in `onto --help`.
const AFTER_HELP: &str = "\
Commands on a repository's books (run inside one, or give --root DIR):
  check, counts                             the books against the declaration, and their counts
  write                                     the generated text in the declared documents
  index, sql                                the books compiled for SQL, and one query on them
  export --format turtle [--base IRI] [--out FILE]
                                            the books as RDF in Turtle, derived from the files

Standalone commands (no repository needed):
  upgrade [--apply] [--json] [--dir DIR]    check for a newer release; --apply installs it
  --upgrade [--apply] [--dir DIR]           the same, as a flag

Examples:
  onto check                  do the books agree with the declaration?
  onto write --check          is the generated text up to date?
  onto index && onto sql \"SELECT count(*) FROM record\"
  onto export --format turtle --out books.ttl
  onto upgrade                is a newer release out?
  onto upgrade --apply        install it, after checking its SHA-256";

#[derive(Subcommand)]
enum Command {
    /// Check the books against the declaration: one line per problem, or `books ok`.
    Check,
    /// Print the declared counts: one line `NAME N` each, or a JSON object with `--json`.
    Counts {
        /// Print one JSON object from name to number.
        #[arg(long)]
        json: bool,
    },
    /// Write the generated text into the declared documents' blocks.
    Write {
        /// Write nothing; say which documents would change, exit 1 if any would.
        #[arg(long)]
        check: bool,
    },
    /// Compile the books into .onto/index.sqlite, for SQL.
    Index {
        /// Write nothing; say whether the index still matches the files, exit 1 if not.
        #[arg(long)]
        check: bool,
    },
    /// Run one read-only SQL statement on the index; print the rows as tab-separated text.
    Sql {
        /// Print the rows as a JSON array of objects.
        #[arg(long)]
        json: bool,
        /// Run on a stale index too, after saying on standard error that it is stale.
        #[arg(long)]
        stale_ok: bool,
        /// Attach the index of another repository under NAME: --with NAME=ROOT.
        #[arg(long = "with", value_name = "NAME=ROOT", value_parser = parse_with)]
        with: Vec<(String, PathBuf)>,
        /// The statement.
        query: String,
    },
    /// Write the books as RDF, derived from the files: on standard output, or into --out FILE.
    Export {
        /// The format to write.
        #[arg(long, value_enum)]
        format: Format,
        /// The IRI the repository's own resources are named under; by default urn:onto:PREFIX:.
        #[arg(long, value_name = "IRI")]
        base: Option<String>,
        /// Write the whole text into FILE, through a temporary file beside it, not on standard output.
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
    /// Check for a newer release of onto, and with --apply install it; needs no repository.
    Upgrade {
        /// Download the release for this system, check its SHA-256 against SHA256SUMS, and replace this program.
        #[arg(long)]
        apply: bool,
        /// Print the result as JSON.
        #[arg(long)]
        json: bool,
        /// With --apply: install into DIR, not in place of this program.
        #[arg(long, value_name = "DIR")]
        dir: Option<PathBuf>,
    },
}

/// The formats `onto export` writes.
#[derive(Clone, Copy, ValueEnum)]
enum Format {
    /// RDF in Turtle 1.1.
    Turtle,
}

/// `NAME=ROOT`, split at the first `=`. NAME is judged by `onto::sql`.
fn parse_with(text: &str) -> Result<(String, PathBuf), String> {
    text.split_once('=').map(|(name, root)| (name.to_string(), PathBuf::from(root))).ok_or_else(|| "expected NAME=ROOT".to_string())
}

/// True when `dir` holds the declaration.
fn holds_a_declaration(dir: &Path) -> bool {
    dir.join(declaration::FILE).is_file()
}

/// The root to work on: `--root`, else `ONTO_ROOT`, else the nearest folder above the working
/// folder that holds `ontology.json`.
fn the_root(given: Option<PathBuf>) -> Result<PathBuf, String> {
    let by_hand = given.or_else(|| std::env::var_os("ONTO_ROOT").filter(|v| !v.is_empty()).map(PathBuf::from));
    if let Some(dir) = by_hand {
        return if holds_a_declaration(&dir) { Ok(dir) } else { Err(format!("no ontology.json in {}", dir.display())) };
    }
    let here = std::env::current_dir().map_err(|e| format!("the working folder cannot be read ({e})"))?;
    frame::root::find_up(&here, holds_a_declaration).ok_or_else(|| "no ontology.json here or above".to_string())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // The upgrade needs no repository, so it is done before the root is looked for.
    let command = match (cli.command, cli.upgrade) {
        (Some(_), true) => Cli::command().error(ErrorKind::ArgumentConflict, "--upgrade cannot be used with a command").exit(),
        (None, true) => return upgrade::run(cli.apply, false, cli.dir.as_deref()),
        (None, false) => Cli::command().error(ErrorKind::MissingSubcommand, "'onto' requires a subcommand but one was not provided").exit(),
        (Some(Command::Upgrade { apply, json, dir }), false) => return upgrade::run(apply, json, dir.as_deref()),
        (Some(command), false) => command,
    };
    let root = match the_root(cli.root) {
        Ok(root) => root,
        Err(what) => {
            eprintln!("onto: {what}");
            return ExitCode::from(1);
        }
    };
    match command {
        Command::Check => check_the_books(&root),
        Command::Counts { json } => print_the_counts(&root, json),
        Command::Write { check } => write_the_generated_text(&root, check),
        Command::Index { check: false } => build_the_index(&root),
        Command::Index { check: true } => check_the_index(&root),
        Command::Sql { json, stale_ok, with, query } => run_the_sql(&root, &sql::Ask { query, json, stale_ok, with }),
        Command::Export { format, base, out } => export_the_books(&root, format, base.as_deref(), out.as_deref()),
        Command::Upgrade { apply, json, dir } => upgrade::run(apply, json, dir.as_deref()),
    }
}

/// `onto check`: the declaration's problems alone, else every problem of the books, the counts
/// and the documents. The generated text and the pins are judged whenever the files read, also
/// while the books disagree; when a file does not read, the check says that it did not judge them.
fn check_the_books(root: &Path) -> ExitCode {
    let decl = match declaration::read(root) {
        Ok(decl) => decl,
        Err(problems) => return report(problems),
    };
    let books = books::read(root, decl);
    let counts = counts::count(&books);
    let problems = documents::all_problems(root, &books, &counts);
    // A note does not make the books wrong: it comes first, and the result after it.
    say(&books.notes.iter().map(|note| format!("note: {note}\n")).collect::<String>());
    if problems.is_empty() {
        say(&format!("books ok ({} records, {} lists, {} uses)\n", books.records.len(), books.decl.lists.len(), books.decl.uses.len()));
        return ExitCode::SUCCESS;
    }
    let code = report(problems);
    if books.unread {
        eprintln!("onto: the generated text and the pinned numbers were not judged, because a file does not read");
    }
    code
}

/// `onto counts`: the declaration's problems, or the books' when a file does not read, else the counts.
fn print_the_counts(root: &Path, json: bool) -> ExitCode {
    let decl = match declaration::read(root) {
        Ok(decl) => decl,
        Err(problems) => return report(problems),
    };
    let books = books::read(root, decl);
    if books.unread {
        return report(books.problems);
    }
    let counts = counts::count(&books);
    say(&if json { counts.json() } else { counts.text() });
    ExitCode::SUCCESS
}

/// `onto write` and `onto write --check`. The whole plan is built first; a broken declaration, a
/// file that does not read, or a broken marker stops it before anything is written.
fn write_the_generated_text(root: &Path, check_only: bool) -> ExitCode {
    let decl = match declaration::read(root) {
        Ok(decl) => decl,
        Err(problems) => return report(problems),
    };
    let books = books::read(root, decl);
    if books.unread {
        return report(books.problems);
    }
    let counts = counts::count(&books);
    let plan = documents::plan(root, &books, &counts);
    if !plan.broken.is_empty() {
        return report(plan.broken);
    }
    if check_only {
        if plan.changes.is_empty() {
            say("generated text is up to date\n");
            return ExitCode::SUCCESS;
        }
        say(&plan.changes.iter().map(|(path, _)| format!("would change: {path}\n")).collect::<String>());
        return ExitCode::from(1);
    }
    if plan.changes.is_empty() {
        say("nothing to write\n");
        return ExitCode::SUCCESS;
    }
    for (path, text) in &plan.changes {
        if let Err(e) = documents::write(root, path, text) {
            eprintln!("onto: {path}: cannot be written ({e})");
            return ExitCode::from(1);
        }
        say(&format!("wrote {path}\n"));
    }
    ExitCode::SUCCESS
}

/// `onto index`: the declaration's problems alone and nothing written, else `check`'s problems
/// and the index, whatever the books say. The exit code is `check`'s.
fn build_the_index(root: &Path) -> ExitCode {
    let decl = match declaration::read(root) {
        Ok(decl) => decl,
        Err(problems) => return report(problems),
    };
    let books = books::read(root, decl);
    let counts = counts::count(&books);
    let mut problems = documents::all_problems(root, &books, &counts);
    frame::problem::sort_dedup(&mut problems);
    say(&problems.iter().map(|problem| format!("{problem}\n")).collect::<String>());
    if books.unread {
        eprintln!("onto: the generated text and the pinned numbers were not judged, because a file does not read");
    }
    match index::build(root, &books, &counts, &problems) {
        Ok(built) => {
            say(&format!(
                "wrote {}: {} records, {} items, {} links, {} texts\n",
                index::PATH,
                built.records,
                built.items,
                built.links,
                built.texts
            ));
            ExitCode::from(u8::from(!problems.is_empty()))
        }
        Err(e) => {
            eprintln!("onto: {}: cannot be written ({e})", index::PATH);
            ExitCode::from(1)
        }
    }
}

/// `onto index --check`: whether `.onto/index.sqlite` matches the files; writes nothing.
fn check_the_index(root: &Path) -> ExitCode {
    match index::staleness(root) {
        index::Staleness::UpToDate => {
            say("index is up to date\n");
            ExitCode::SUCCESS
        }
        index::Staleness::Stale(lines) => {
            say(&lines.iter().map(|line| format!("{line}\n")).collect::<String>());
            say("stale, run onto index\n");
            ExitCode::from(1)
        }
        index::Staleness::NoIndex => {
            say("no index, run onto index\n");
            ExitCode::from(1)
        }
        index::Staleness::Unreadable => {
            say("ontology.json does not read, run onto check\n");
            ExitCode::from(1)
        }
    }
}

/// `onto sql`: the rows on standard output; with `--stale-ok`, the stale lines on standard error first.
fn run_the_sql(root: &Path, ask: &sql::Ask) -> ExitCode {
    match sql::answer(root, ask) {
        Ok(answer) => {
            eprint!("{}", answer.notice);
            say(&answer.rows);
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(1)
        }
    }
}

/// `onto export`: the declaration's problems, or the books' when a file does not read, and nothing
/// written; else the books in the format asked for, on standard output or into `out` whole.
fn export_the_books(root: &Path, format: Format, base: Option<&str>, out: Option<&Path>) -> ExitCode {
    let decl = match declaration::read(root) {
        Ok(decl) => decl,
        Err(problems) => return report(problems),
    };
    let base = match turtle::base(base, &decl.prefix) {
        Ok(base) => base,
        Err(why) => {
            eprintln!("onto: --base: {why}");
            return ExitCode::from(1);
        }
    };
    let books = books::read(root, decl);
    if books.unread {
        return report(books.problems);
    }
    let text = match format {
        Format::Turtle => turtle::write(&books, &base, &books.decl.prefixes),
    };
    let Some(target) = out else {
        say(&text);
        return ExitCode::SUCCESS;
    };
    match frame::files::write_atomic(target, &text, ".onto-export") {
        Ok(()) => {
            say(&format!("wrote {}\n", target.display()));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("onto: {}: cannot be written ({e})", target.display());
            ExitCode::from(1)
        }
    }
}

/// Prints the problems, one per line, sorted and without repeats. The exit code is 1.
fn report(mut problems: Vec<Problem>) -> ExitCode {
    frame::problem::sort_dedup(&mut problems);
    say(&problems.iter().map(|problem| format!("{problem}\n")).collect::<String>());
    ExitCode::from(1)
}

/// Writes to standard output. A reader that has gone away, as in `onto check | head`, is not an
/// error of this tool, so a failed write is let go.
fn say(text: &str) {
    use std::io::Write;
    let _ = std::io::stdout().write_all(text.as_bytes());
}
