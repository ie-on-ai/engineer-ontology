//! onto: the books a repository declares in its `ontology.json`, read from its files as they are.

use clap::{Parser, Subcommand};
use frame::problem::Problem;
use onto::{books, counts, declaration, documents, index, sql};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "onto", version, about = "The books a repository declares in its ontology.json, read from its files as they are")]
struct Cli {
    /// The repository's root. Without it: ONTO_ROOT, else the nearest folder above that holds ontology.json.
    #[arg(long, global = true, value_name = "DIR")]
    root: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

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
    let root = match the_root(cli.root) {
        Ok(root) => root,
        Err(what) => {
            eprintln!("onto: {what}");
            return ExitCode::from(1);
        }
    };
    match cli.command {
        Command::Check => check_the_books(&root),
        Command::Counts { json } => print_the_counts(&root, json),
        Command::Write { check } => write_the_generated_text(&root, check),
        Command::Index { check: false } => build_the_index(&root),
        Command::Index { check: true } => check_the_index(&root),
        Command::Sql { json, stale_ok, with, query } => run_the_sql(&root, &sql::Ask { query, json, stale_ok, with }),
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
