//! ea: the books of this repository, read from its files as they are.

mod ask;
mod blocks;
mod ceg;
mod chance;
mod check;
mod clock;
mod compare;
mod counts;
mod coverage;
mod datafiles;
mod decide;
mod desk;
mod eajson;
mod export;
mod fetch;
mod fill;
mod generate;
mod handoff;
mod hash;
mod like;
mod listing;
mod load;
mod mcp;
mod methods;
mod model;
mod problem;
mod reader;
mod rehearse;
mod reproduce;
mod root;
mod run;
mod scratch;
mod show;
mod steps;
mod text;
mod trial;
mod upgrade;
mod verify;
mod voice;

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use voice::Voice;

#[derive(Parser)]
#[command(
    name = "ea",
    version,
    about = "The books of this repository, read from its files as they are",
    arg_required_else_help = true,
    after_help = AFTER_HELP
)]
struct Cli {
    /// The repository's root. Without it: EA_ROOT, else the nearest folder above that holds cases/ and datasets/.
    #[arg(long, global = true, value_name = "DIR")]
    root: Option<PathBuf>,

    /// Check for a newer release of ea, as `ea upgrade` does; needs no repository.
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

/// The guide after the options in `ea --help`.
const AFTER_HELP: &str = "\
Commands on a repository's books (run inside one, or give --root DIR):
  check, counts, table, write               the books, their counts and the generated text
  methods, like, rehearse, trial            looking up the closed cases
  cases, hypotheses, records, lessons,
  coverage, show                            listings and one case in full
  verify, fetch, run, compare, reproduce,
  steps                                     a case's data and its rebuild
  handoff write, check, export              what one stage of a case hands to the next
  export                                    the publishable catalog

Standalone commands (no repository needed):
  mcp [--guides DIR] [--print-config [HARNESS]]
                                            serve books and guides over stdio MCP, or print config
  upgrade [--apply] [--json] [--dir DIR]    check for a newer release; --apply installs it
  --upgrade [--apply] [--dir DIR]           the same, as a flag

Examples:
  ea check                    do the books agree?
  ea write --check            is the generated text up to date?
  ea like --text \"bearing\"    the closed cases like a new one
  ea mcp --print-config       print MCP config for Claude Code, Codex, Antigravity
  ea upgrade                  is a newer release out?
  ea upgrade --apply          install it, after checking its SHA-256";

#[derive(Subcommand)]
enum Command {
    /// Check that the books agree with each other: one line per problem, or `books ok`.
    Check,
    /// Count the books: cases, hypotheses by verdict, findings, rules, tests and records.
    Counts {
        /// Print the counts as JSON, a name for each number.
        #[arg(long)]
        json: bool,
    },
    /// Print one generated table as Markdown.
    Table {
        #[arg(value_enum)]
        name: Table,
    },
    /// Write everything generated: cases/index.json and every marked block in the documents.
    Write {
        /// Change nothing; fail if anything would change.
        #[arg(long)]
        check: bool,
    },
    /// List the methods with the closed cases that used each.
    Methods {
        /// Only the methods that the ticks of this record allow: the name of a file in datasets/.
        #[arg(long = "for", value_name = "RECORD")]
        for_record: Option<String>,
        /// Only the methods that no closed case has used.
        #[arg(long)]
        not_yet: bool,
        /// Print the methods as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show the closed cases that are like a new one, the nearest first.
    #[command(group(clap::ArgGroup::new("like").required(true).multiple(true).args(["machine", "group", "fails", "record", "text"])))]
    Like {
        /// On this machine kind, then in its group: an id on lists/equipment.json. May be repeated.
        #[arg(long, value_name = "KIND")]
        machine: Vec<String>,
        /// In this group of machine kinds: an id on lists/equipment.json. May be repeated.
        #[arg(long, value_name = "GROUP")]
        group: Vec<String>,
        /// With this failure: an id on lists/goes-wrong.json. May be repeated.
        #[arg(long, value_name = "FAILURE")]
        fails: Vec<String>,
        /// With data like this record's: the name of a file in datasets/ whose shape is ticked.
        #[arg(long, value_name = "RECORD")]
        record: Option<String>,
        /// By the dataset's own words: looked for in the lists and in the cases already tagged.
        #[arg(long, value_name = "WORDS")]
        text: Option<String>,
        /// Show every case: open the folded band, and list every case that shares a tick.
        #[arg(long)]
        all: bool,
    },
    /// Rehearse the look-up: hide each closed case in turn, ask as a new case would, and count against chance.
    Rehearse {
        /// Only what each case will be asked and what is hidden with it: no count.
        #[arg(long)]
        plan: bool,
    },
    /// Count the agent trial: each case under trial/ planned with and without the look-up it saved, and judged blind.
    Trial,
    /// List the closed cases, narrowed by the filters given.
    Cases {
        #[command(flatten)]
        filter: listing::Filter,
        #[command(flatten)]
        forms: listing::Forms,
    },
    /// List the hypotheses of the closed cases, each with its kind, its verdict and its statement.
    Hypotheses {
        #[command(flatten)]
        filter: listing::Filter,
        #[command(flatten)]
        forms: listing::Forms,
    },
    /// List the dataset records, each with the closed cases that read it and its ticks.
    Records {
        #[command(flatten)]
        filter: listing::Filter,
        #[command(flatten)]
        forms: listing::Forms,
    },
    /// List the lessons of the closed cases: each review line, rule added and rule extended, with its case, its machine kind and its methods.
    #[command(mut_arg("text", |arg| arg.help("With these words: in a review line, or in a rule's id and title")))]
    Lessons {
        #[command(flatten)]
        filter: listing::Filter,
        #[command(flatten)]
        forms: listing::Forms,
    },
    /// Show what has been done, as four grids: cases by group and question, methods by use,
    /// hypotheses by kind and verdict, and ticks by record.
    Coverage {
        /// Print the four grids as JSON: every row and column, by ids, and the cases left out.
        #[arg(long)]
        json: bool,
    },
    /// Show one case in full: its tags, context, hypotheses with verdicts, findings and review notes.
    Show {
        /// The case: its folder's name under cases/, or a part of the name that no other case holds.
        #[arg(value_name = "CASE")]
        case: String,
    },
    /// Show the desk of a closed case: each point with its choices, and who decided it: you, the agent, or nobody yet.
    Desk {
        /// The case: its folder's name under cases/, or a part of the name that no other case holds. Without it: every point of every desk.
        #[arg(value_name = "CASE")]
        case: Option<String>,
        /// Print the desk as JSON, with the rows of its chart.
        #[arg(long)]
        json: bool,
    },
    /// What one stage of a case hands to the next: write its manifest, check them all, or export them.
    Handoff {
        #[command(subcommand)]
        verb: Handoff,
    },
    /// Rebuild a case: Rscript cases/CASE/run.R from the root, keeping a copy of its results from before.
    Run {
        /// The case: its folder's name under cases/.
        #[arg(value_name = "CASE")]
        case: String,
        /// Give the run an empty cache of its own (EA_CACHE), removed after a run that succeeds.
        #[arg(long)]
        fresh: bool,
        /// Keep the empty cache after the run, whatever its end.
        #[arg(long, requires = "fresh")]
        keep: bool,
    },
    /// Compare a case's results with the committed ones (head) or with those from before its last run (last), verdicts first.
    Compare {
        /// The case: its folder's name under cases/.
        #[arg(value_name = "CASE")]
        case: String,
        /// The reference: head, the version committed in git; last, the copy made before the last `ea run`,
        /// against which the figures are compared too, byte for byte.
        /// Without it: head when the case's out/ is committed, else last.
        #[arg(long, value_enum)]
        against: Option<compare::Against>,
        /// How many digits two numbers in a CSV must agree to, relative to the larger; two numbers both
        /// within 10^-DIGITS of zero are equal.
        #[arg(long, default_value_t = 9, value_parser = clap::value_parser!(u32).range(1..=15))]
        digits: u32,
    },
    /// Check data files against their records: sizes and SHA-256, no network. NAME is a case, then a record; none means every record.
    Verify {
        /// A case (its folder under cases/) or a record (a file in datasets/).
        #[arg(value_name = "NAME")]
        name: Option<String>,
        /// Print each file's path, or its place in the record when the listing holds the outcome.
        #[arg(long)]
        names: bool,
    },
    /// Get a case's or a record's data files from their origin with curl, and check each; a file already there that matches is left alone.
    Fetch {
        /// A case (its folder under cases/) or a record (a file in datasets/).
        #[arg(value_name = "NAME")]
        name: String,
        /// Print each file's path, or its place in the record when the listing holds the outcome.
        #[arg(long)]
        names: bool,
        /// Write the sizes and checksums a record does not have yet, from this fetch; a filled field is never changed.
        #[arg(long)]
        fill: bool,
    },
    /// Fetch a case's data from its origin, rebuild it from an empty cache, and compare with the committed results.
    Reproduce {
        /// The case: its folder's name under cases/.
        #[arg(value_name = "CASE")]
        case: String,
    },
    /// Print the Markdown block that tells a reader how to reproduce a case, by hand or with ea.
    Steps {
        /// The case: its folder's name under cases/.
        #[arg(value_name = "CASE")]
        case: String,
    },
    /// Write the publishable catalog: `cases`, `records`, `methods`, `hypotheses`, `lists` and `rules` as JSON into `export/`.
    Export {
        /// Also write what the First checks page reads: the data-shape questions, the cases by machine kind, group and failure, and the lessons of the exported cases (a rule's heading, never its body).
        #[arg(long)]
        first_checks: bool,
        /// With --first-checks: leave the rules of rules/BOOK.md out of the lessons. May be repeated.
        #[arg(long, value_name = "BOOK", requires = "first_checks")]
        without_book: Vec<String>,
    },
    /// Check for a newer release of ea, and with --apply install it; needs no repository.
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
    /// Start an MCP (Model Context Protocol) stdio server or print client configuration snippets
    Mcp {
        /// Path to bundled ontology guides directory (defaults to EA_GUIDES_DIR or auto-discovered beside executable / repository)
        #[arg(long, value_name = "DIR")]
        guides: Option<PathBuf>,
        /// Print MCP configuration snippet(s) for supported AI tools and exit
        #[arg(long, value_enum, value_name = "HARNESS", num_args = 0..=1, default_missing_value = "all")]
        print_config: Option<mcp::Harness>,
        /// Let decisions be saved: the desk's page gets a Save button, and the agent the tool ea_decide. Only a case's decisions.json is ever written.
        /// Use it with a client that keeps the page's own tools from the agent, as MCP Apps asks: elsewhere an agent could save as if on the page
        #[arg(long)]
        decide: bool,
    },
}

#[derive(Subcommand)]
enum Handoff {
    /// Check the manifests: their files, what they build on, what is still owed, and what rests on a prediction.
    Check {
        /// The case: its folder's name under cases/, or a part of the name that no other case holds. Without it: every case with handoffs, done or not.
        #[arg(value_name = "CASE")]
        case: Option<String>,
        /// Print the result as JSON, with the SHA-256 of every manifest and where what is still owed stands.
        #[arg(long)]
        json: bool,
    },
    /// Print a closed case and its handoffs as evidence for another tool: what was found, what speaks against it, what is still owed, and the files each rests on.
    Export {
        /// The case: its folder's name under cases/, or a part of the name that no other case holds.
        #[arg(value_name = "CASE")]
        case: String,
        /// As a ceg-source-1 document, in JSON. The files are named by their path from the case's folder.
        #[arg(long, required = true)]
        ceg: bool,
    },
    /// Write a stage's manifest from the files in cases/CASE/handoffs/N-STAGE/. Run it again after adding claims and obligations.
    Write {
        /// The case: its folder's name under cases/, or a part of the name that no other case holds.
        #[arg(value_name = "CASE")]
        case: String,
        /// The stage: lowercase letters, digits and -.
        #[arg(value_name = "STAGE")]
        stage: String,
        /// Who hands over. Without it: as the manifest already says.
        #[arg(long, value_name = "WHO")]
        by: Option<String>,
        /// Write the next revision, from the files in cases/CASE/handoffs/N-STAGE.rK/.
        #[arg(long)]
        new_rev: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Table {
    /// One row for each done case, then a total row.
    Cases,
    /// What is counted over done cases, as a list.
    Counts,
    /// One row for each method: what the data must have, its questions and the cases that used it.
    Methods,
    /// The questions about a dataset's shape, each with its ticks.
    Shape,
}

const A_ROOT_HOLDS: &str = "a root holds both cases/ and datasets/";

/// The root to work on: `--root`, else `EA_ROOT`, else the nearest root above the working folder.
fn the_root(given: Option<PathBuf>) -> Result<PathBuf, String> {
    let by_hand = match given {
        Some(dir) => Some(("--root", dir)),
        None => std::env::var_os("EA_ROOT").filter(|v| !v.is_empty()).map(|v| ("EA_ROOT", PathBuf::from(v))),
    };
    if let Some((from, dir)) = by_hand {
        return if root::is_root(&dir) { Ok(dir) } else { Err(format!("{from}: not a repository root ({A_ROOT_HOLDS})")) };
    }
    let here = std::env::current_dir().map_err(|e| format!("the working folder cannot be read: {e}"))?;
    root::find_root(&here).ok_or_else(|| format!("no repository root here or above ({A_ROOT_HOLDS})"))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // Standalone commands (`--upgrade`, `upgrade`, `mcp`) need no repository, so they run before the root is looked for.
    let command = match (cli.command, cli.upgrade) {
        (Some(_), true) => Cli::command().error(ErrorKind::ArgumentConflict, "--upgrade cannot be used with a command").exit(),
        (None, true) => return upgrade::run(cli.apply, false, cli.dir.as_deref()),
        (None, false) => Cli::command().error(ErrorKind::MissingSubcommand, "'ea' requires a subcommand but one was not provided").exit(),
        (Some(Command::Upgrade { apply, json, dir }), false) => return upgrade::run(apply, json, dir.as_deref()),
        (Some(Command::Mcp { guides, print_config, decide }), false) => return mcp::run(cli.root, guides, print_config, decide),
        (Some(command), false) => command,
    };
    let root = match the_root(cli.root) {
        Ok(root) => root,
        Err(what) => {
            eprintln!("ea: {what}");
            return ExitCode::from(1);
        }
    };
    voice::standard(|voice| match command {
        Command::Check => done(check_the_books(&root, voice)),
        Command::Counts { json } => print_the_counts(&root, json, voice),
        Command::Table { name } => done(print_a_table(&root, name, voice)),
        Command::Write { check } => write_the_generated_text(&root, check, voice),
        Command::Methods { for_record, not_yet, json } => done(list_the_methods(&root, for_record.as_deref(), not_yet, json, voice)),
        Command::Like { machine, group, fails, record, text, all } => {
            let asked = like::Ask { machines: machine, groups: group, fails, record: None, all };
            done(show_what_is_like(&root, asked, record.as_deref(), text.as_deref(), voice))
        }
        Command::Rehearse { plan } => done(rehearse_the_look_up(&root, plan, voice)),
        Command::Trial => done(run_the_trial(&root, voice)),
        Command::Cases { filter, forms } => {
            done(print_a_listing(&root, (listing::cases_asked, listing::cases), filter, forms.form(), voice))
        }
        Command::Hypotheses { filter, forms } => {
            done(print_a_listing(&root, (listing::of_done_cases_asked, listing::hypotheses), filter, forms.form(), voice))
        }
        Command::Records { filter, forms } => {
            done(print_a_listing(&root, (listing::of_done_cases_asked, listing::records), filter, forms.form(), voice))
        }
        Command::Lessons { filter, forms } => {
            done(print_a_listing(&root, (listing::of_done_cases_asked, listing::lessons), filter, forms.form(), voice))
        }
        Command::Coverage { json } => done(show_the_coverage(&root, json, voice)),
        Command::Show { case } => done(show_a_case(&root, &case, voice)),
        Command::Desk { case, json } => done(print_the_desk(&root, case.as_deref(), json, voice)),
        Command::Handoff { verb: Handoff::Check { case, json } } => done(check_the_handoffs(&root, case.as_deref(), json, voice)),
        Command::Handoff { verb: Handoff::Export { case, ceg: _ } } => done(export_the_handoffs(&root, &case, voice)),
        Command::Handoff { verb: Handoff::Write { case, stage, by, new_rev } } => {
            done(write_a_handoff(&root, &case, &stage, by.as_deref(), new_rev, voice))
        }
        Command::Compare { case, against, digits } => compare::run(&root, &case, against, digits),
        Command::Run { case, fresh, keep } => run::run(&root, &case, fresh, keep),
        Command::Verify { name, names } => verify::run(&root, name.as_deref(), names),
        Command::Fetch { name, names, fill } => fetch::run(&root, &name, names, fill),
        Command::Reproduce { case } => reproduce::run(&root, &case),
        Command::Steps { case } => steps::run(&root, &case),
        Command::Export { first_checks, without_book } => {
            let asked = first_checks.then_some(export::FirstChecks { without_books: without_book });
            done(export::export_catalog(&root, asked.as_ref()))
        }
        Command::Upgrade { .. } => unreachable!("ea upgrade is run before the root is sought"),
        Command::Mcp { .. } => unreachable!("ea mcp is run before the root is sought"),
    })
}

/// The exit code of a command that either went well or has already said why it did not.
fn done(result: Result<(), ExitCode>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}

/// `ea check`: every problem at once: those of reading, those of the lists and of the values that
/// use them, checked through the declaration (`ontology.json`, read by `books`), those of the
/// cross-checks, and those of the generated text. Generated text is computed from the books as the files have them, so it is
/// judged whenever the files read, also while the books disagree: whoever is told only of a problem
/// in another case must not take the silence about their own sentences for a pass. When a
/// file does not read there is nothing to compute from, and the check says that it did not judge.
fn check_the_books(root: &Path, voice: &mut Voice) -> Result<(), ExitCode> {
    let (repo, mut problems) = load::load(root);
    let files_read = problems.is_empty();
    let (declared, mut notes) = check::declared(root, &repo, &problems);
    problems.extend(declared);
    // A desk that did not read has no points here, and its decisions would be noted wrongly.
    if files_read {
        notes.extend(desk::notes(&repo));
    }
    // A note does not make the books wrong: it comes first, and the result after it.
    voice.say(&notes.iter().map(|note| format!("note: {note}\n")).collect::<String>());
    problems.extend(check::check(&repo));
    if files_read {
        problems.extend(check::generated_text(&repo));
    }
    if problems.is_empty() {
        voice.say(&format!("books ok ({} done, {} in progress)\n", repo.cases.len(), repo.in_progress.len()));
        return Ok(());
    }
    let code = report_in(voice, problems);
    if !files_read {
        voice.warn("the generated text and the pinned numbers were not judged, because a file does not read");
    }
    Err(code)
}

/// `ea counts`: as text, or as JSON.
fn print_the_counts(root: &Path, json: bool, voice: &mut Voice) -> ExitCode {
    let repo = match read_or_stop(root, voice) {
        Ok(repo) => repo,
        Err(code) => return code,
    };
    let counts = counts::Counts::of(&repo);
    voice.say(&if json { counts.to_json() } else { counts.to_text() });
    ExitCode::SUCCESS
}

/// `ea table`: one generated text, as `ea write` would put it between its markers.
fn print_a_table(root: &Path, name: Table, voice: &mut Voice) -> Result<(), ExitCode> {
    let repo = read_or_stop(root, voice)?;
    let text = match name {
        Table::Cases => generate::cases_table(&repo),
        Table::Counts => generate::counts_block(&counts::Counts::of(&repo)),
        Table::Methods => generate::methods_table(&repo, ask::lists(&repo, voice)?),
        Table::Shape => generate::shape_questions(ask::lists(&repo, voice)?),
    };
    voice.say(&text);
    Ok(())
}

/// `ea write` and `ea write --check`. The whole plan is built first; a file that does not read
/// or a broken marker stops it before anything is written.
fn write_the_generated_text(root: &Path, check_only: bool, voice: &mut Voice) -> ExitCode {
    let repo = match read_or_stop(root, voice) {
        Ok(repo) => repo,
        Err(code) => return code,
    };
    let plan = blocks::plan(&repo, &counts::Counts::of(&repo));
    if !plan.broken.is_empty() {
        return report_in(voice, plan.broken);
    }
    if check_only {
        if plan.changes.is_empty() {
            voice.say("generated text is up to date\n");
            return ExitCode::SUCCESS;
        }
        voice.say(&plan.changes.iter().map(|(path, _)| format!("would change: {path}\n")).collect::<String>());
        return ExitCode::from(1);
    }
    if plan.changes.is_empty() {
        voice.say("nothing to write\n");
        return ExitCode::SUCCESS;
    }
    for (path, text) in &plan.changes {
        if let Err(e) = blocks::write(root, path, text) {
            voice.warn(&format!("{path}: cannot be written ({e})"));
            return ExitCode::from(1);
        }
        voice.say(&format!("wrote {path}\n"));
    }
    ExitCode::SUCCESS
}

/// `ea methods`: all the methods, those a named record's ticks allow, or those not yet used.
fn list_the_methods(root: &Path, for_record: Option<&str>, not_yet: bool, json: bool, voice: &mut Voice) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root, voice)?;
    let lists = ask::lists(&repo, voice)?;
    let record = for_record.map(|name| ask::record(&repo, lists, "--for", name, voice)).transpose()?;
    let asked = methods::Ask { record: record.as_ref(), not_yet };
    if json {
        voice.say(&methods::json(&repo, lists, &asked));
        if let Some(line) = ask::untagged_line(&repo) {
            voice.warn(&line);
        }
    } else {
        voice.say(&(methods::text(&repo, lists, &asked) + &ask::untagged(&repo)));
    }
    Ok(())
}

/// `ea like`: the closed cases on the same machine kind, in the same group, with the same
/// failure, and with like data. Words are turned into kinds, groups and failures first, and the
/// lines that say how they were found come before the bands.
fn show_what_is_like(
    root: &Path,
    mut asked: like::Ask,
    record: Option<&str>,
    words: Option<&str>,
    voice: &mut Voice,
) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root, voice)?;
    let lists = ask::lists(&repo, voice)?;
    let kinds: Vec<(&str, &str)> =
        lists.equipment.iter().flatten().flat_map(|group| group.machines.iter()).map(|(id, title)| (id.as_str(), title.as_str())).collect();
    let groups: Vec<(&str, &str)> = lists.equipment.iter().flatten().map(|group| (group.id.as_str(), group.title.as_str())).collect();
    let failures: Vec<(&str, &str)> = lists.goes_wrong.iter().flatten().map(|item| (item.id.as_str(), item.title.as_str())).collect();
    for (option, values, items, list) in [
        ("--machine", &mut asked.machines, &kinds, "equipment"),
        ("--group", &mut asked.groups, &groups, "equipment"),
        ("--fails", &mut asked.fails, &failures, "goes-wrong"),
    ] {
        for value in values.iter_mut() {
            *value = ask::on_the_list(option, value, items, list, voice)?;
        }
    }
    if let Some(name) = record {
        asked.record = Some(ask::record(&repo, lists, "--record", name, voice)?);
    }
    let mut parts = Vec::new();
    if let Some(words) = words {
        if words.trim().is_empty() {
            voice.warn("--text: no words given");
            return Err(ExitCode::from(2));
        }
        let (found, how) = like::found(&repo, lists, words);
        asked.machines.extend(found.machines);
        asked.groups.extend(found.groups);
        asked.fails.extend(found.fails);
        parts.push(how);
    }
    let bands = like::bands(&repo, lists, &asked);
    if !bands.is_empty() {
        parts.push(bands);
    }
    voice.say(&(parts.join("\n") + &ask::untagged(&repo)));
    Ok(())
}

/// `ea rehearse`: each closed case with tags hidden in turn and asked as a new case would.
fn rehearse_the_look_up(root: &Path, plan: bool, voice: &mut Voice) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root, voice)?;
    let lists = ask::lists(&repo, voice)?;
    let body = if plan { rehearse::plan(&repo, lists) } else { rehearse::text(&repo, lists) };
    voice.say(&(body + &ask::untagged(&repo)));
    Ok(())
}

/// `ea trial`: the trial's files under `trial/`, read and counted. The tags are read as they are,
/// not as a look-up sees them. A file that does not read stops it before any count is made, and
/// so do files that disagree, once every file has read.
fn run_the_trial(root: &Path, voice: &mut Voice) -> Result<(), ExitCode> {
    let repo = read_or_stop(root, voice)?;
    let lists = ask::lists(&repo, voice)?;
    let (cases, mut problems) = load::trial::read(root);
    if problems.is_empty() {
        problems = trial::problems(&repo, &cases);
    }
    if !problems.is_empty() {
        return Err(report_in(voice, problems));
    }
    voice.say(&trial::text(&repo, lists, &cases));
    Ok(())
}

/// One of the four listings: the done cases, their hypotheses, the records or their lessons, in a form.
type Listing = (
    fn(&listing::Filter, &mut Voice) -> Result<(), ExitCode>,
    fn(&model::Repo, &listing::Filter, listing::Form, &mut Voice) -> Result<String, ExitCode>,
);

/// `ea cases`, `ea hypotheses`, `ea records`, `ea lessons`. A done case without tags is listed
/// with what it has, and named (`ea lessons` lists no such case, having no tags to read, and only
/// names it): after the listing when that is text, beside it on standard error otherwise.
fn print_a_listing(
    root: &Path,
    list: Listing,
    mut filter: listing::Filter,
    form: listing::Form,
    voice: &mut Voice,
) -> Result<(), ExitCode> {
    let (asked, list) = list;
    let repo = read_to_look_up(root, voice)?;
    // The listing's own refusals of its options come before the lists are asked.
    asked(&filter, voice)?;
    filter.resolve(&repo, voice)?;
    let mut out = list(&repo, &filter, form, voice)?;
    let untagged = if filter.lists_done_cases() { ask::untagged_listed(&repo) } else { None };
    if let Some(line) = untagged {
        if form == listing::Form::Text {
            out.push('\n');
            out.push_str(&text::wrap(&line, "", "    "));
        } else {
            voice.warn(&line);
        }
    }
    voice.say(&out);
    Ok(())
}

/// `ea coverage`: the four grids of what has been done.
fn show_the_coverage(root: &Path, json: bool, voice: &mut Voice) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root, voice)?;
    let lists = ask::lists(&repo, voice)?;
    voice.say(&if json { coverage::json(&repo, lists) } else { coverage::text(&repo, lists) + &ask::untagged(&repo) });
    Ok(())
}

/// `ea show`: one case in full. An unfinished case shows its status and no more.
fn show_a_case(root: &Path, asked: &str, voice: &mut Voice) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root, voice)?;
    let text = match ask::case(&repo, asked, voice)? {
        ask::Found::Done(case) => show::case(case, repo.lists.as_ref()),
        ask::Found::Unfinished(id, status) => show::unfinished(id, status),
    };
    voice.say(&text);
    Ok(())
}

/// `ea desk`: what on a closed case needs a person, in words or as JSON.
fn print_the_desk(root: &Path, asked: Option<&str>, json: bool, voice: &mut Voice) -> Result<(), ExitCode> {
    let shown = the_desk(root, asked, voice)?;
    voice.say(&if json { format!("{}\n", shown.data) } else { shown.words });
    Ok(())
}

/// `ea handoff check`: the manifests of one case or of every case that has some, also of an
/// unfinished one, which `ea check` leaves alone.
fn check_the_handoffs(root: &Path, asked: Option<&str>, json: bool, voice: &mut Voice) -> Result<(), ExitCode> {
    let repo = read_or_stop(root, voice)?;
    let folder = asked.map(|asked| ask::case(&repo, asked, voice).map(|found| found.folder())).transpose()?;
    let judged = handoff::of_all(&repo, folder);
    let problems = handoff::sorted_problems(&judged);
    if json {
        voice.say(&format!("{}\n", handoff::as_data(&repo, &judged)));
        return if problems.is_empty() { Ok(()) } else { Err(ExitCode::from(1)) };
    }
    if !problems.is_empty() {
        return Err(report_in(voice, problems));
    }
    let manifests = judged.iter().map(|one| one.manifests.len()).sum();
    let (cases, manifests) = (text::counted(judged.len(), "case", "cases"), text::counted(manifests, "manifest", "manifests"));
    voice.say(&format!("handoffs ok ({cases}, {manifests})\n"));
    Ok(())
}

/// `ea handoff export --ceg`: a closed case as evidence for another tool, once its handoffs are in
/// order.
fn export_the_handoffs(root: &Path, asked: &str, voice: &mut Voice) -> Result<(), ExitCode> {
    let repo = read_or_stop(root, voice)?;
    let document = match ask::case(&repo, asked, voice)? {
        ask::Found::Unfinished(folder, _) => Err(format!("cases/{folder} is not done, so its hypotheses have no verdict yet")),
        ask::Found::Done(case) => {
            let judged = handoff::of_done(root, case);
            if !judged.problems.is_empty() {
                return Err(report_in(voice, judged.problems));
            }
            ceg::document(case, &judged)
        }
    };
    match document {
        Ok(document) => {
            voice.say(&format!("{document:#}\n"));
            Ok(())
        }
        Err(why) => {
            voice.warn(&format!("nothing is exported: {why}"));
            Err(ExitCode::from(1))
        }
    }
}

/// `ea handoff write`: one manifest, and no other file.
fn write_a_handoff(root: &Path, asked: &str, stage: &str, by: Option<&str>, new_rev: bool, voice: &mut Voice) -> Result<(), ExitCode> {
    let repo = read_or_stop(root, voice)?;
    let folder = ask::case(&repo, asked, voice)?.folder();
    match handoff::write(root, folder, stage, by, new_rev) {
        Ok(written) => {
            let done = if written.changed { format!("wrote {}", written.file) } else { "nothing to write".to_string() };
            voice.say(&format!("{done}\nsha256 {}\n", written.sha256));
            Ok(())
        }
        Err(handoff::NotWritten::Refused(code, why)) => {
            voice.warn(&format!("nothing is written: {why}"));
            Err(ExitCode::from(code))
        }
        Err(handoff::NotWritten::Faults(problems)) => Err(report_in(voice, problems)),
    }
}

/// The desk of a case, or the list of the cases that need a person: in words, and as data.
struct Shown {
    words: String,
    data: Value,
}

/// The desk as both `ea desk` and `ea mcp` show it. A case with nothing on its desk is told so;
/// an unfinished case shows its status and no more, as `ea show` does.
fn the_desk(root: &Path, asked: Option<&str>, voice: &mut Voice) -> Result<Shown, ExitCode> {
    let repo = read_to_look_up(root, voice)?;
    let Some(asked) = asked else {
        return Ok(Shown { words: desk::list_in_words(&repo), data: desk::list_as_data(&repo) });
    };
    let case = match ask::case(&repo, asked, voice)? {
        ask::Found::Done(case) => case,
        ask::Found::Unfinished(id, status) => {
            return Ok(Shown { words: show::unfinished(id, status), data: desk::as_data(id, None, None) });
        }
    };
    let Some(desk) = &case.desk else {
        let words = "this case has no desk\n".to_string();
        return Ok(Shown { words, data: desk::as_data(&case.id, Some(case), None) });
    };
    let rows = desk::rows(root, case, desk).map_err(|problems| report_in(voice, problems))?;
    Ok(Shown { words: desk::in_words(case, desk, &rows), data: desk::as_data(&case.id, Some(case), Some(rows)) })
}

/// Saves what was decided on a case's desk, and shows the desk as it then is.
fn save_decisions(
    root: &Path,
    asked: &str,
    via: model::Via,
    seen: usize,
    decisions: &[decide::Asked],
    voice: &mut Voice,
) -> Result<Shown, ExitCode> {
    let mut repo = read_to_look_up(root, voice)?;
    let found = match ask::case(&repo, asked, voice)? {
        ask::Found::Done(case) => Ok(case.id.clone()),
        ask::Found::Unfinished(id, status) => Err(format!("{id} is {}, and only a closed case has a desk", status.word())),
    };
    let refused = |why: String, voice: &mut Voice| {
        voice.warn(&format!("nothing is saved: {why}"));
        ExitCode::from(1)
    };
    let id = found.map_err(|why| refused(why, voice))?;
    let case = repo.cases.iter_mut().find(|case| case.id == id).expect("the case was just found");
    let Some(desk) = case.desk.clone() else { return Err(refused(format!("{id} has no desk.json"), voice)) };
    let rows = desk::rows(root, case, &desk).map_err(|problems| report_in(voice, problems))?;
    case.decisions = decide::save(root, case, &desk, via, seen, decisions).map_err(|why| refused(why, voice))?;
    Ok(Shown { words: desk::in_words(case, &desk, &rows), data: desk::as_data(&id, Some(case), Some(rows)) })
}

/// The books, for a command that computes from them. It stops when any file does not read, so
/// that no number comes from a partial read; it goes on when the books only disagree with each
/// other, which is for `ea check` to say.
fn read_or_stop(root: &Path, voice: &mut Voice) -> Result<model::Repo, ExitCode> {
    let (repo, problems) = load::load(root);
    if problems.is_empty() { Ok(repo) } else { Err(report_in(voice, problems)) }
}

/// The books as a look-up sees them. Tags that name no machine kind give nothing to sort a case
/// by, as when the `tags.json` of a closed case is still the template's: such a case is taken as
/// one without tags, which every look-up leaves out, or lists with what it has, and names.
/// `ea check` reads the tags as they are, and says what they lack.
fn read_to_look_up(root: &Path, voice: &mut Voice) -> Result<model::Repo, ExitCode> {
    let mut repo = read_or_stop(root, voice)?;
    for case in &mut repo.cases {
        if case.tags.as_ref().is_some_and(|tags| tags.machine.trim().is_empty()) {
            case.tags = None;
        }
    }
    Ok(repo)
}

/// Prints the problems on standard output, one per line, sorted and without repeats. The exit code is 1.
fn report(problems: Vec<problem::Problem>) -> ExitCode {
    voice::standard(|voice| report_in(voice, problems))
}

/// Says the problems as the answer, one per line, sorted and without repeats. The exit code is 1.
fn report_in(voice: &mut Voice, mut problems: Vec<problem::Problem>) -> ExitCode {
    frame::problem::sort_dedup(&mut problems);
    voice.say(&problems.iter().map(|problem| format!("{problem}\n")).collect::<String>());
    ExitCode::from(1)
}

/// Writes to standard output. A reader that has gone away, as in `ea check | head`, is not an
/// error of this tool, so a failed write is let go.
fn say(text: &str) {
    voice::standard(|voice| voice.say(text));
}
