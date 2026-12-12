//! ea: the books of this repository, read from its files as they are.

mod ask;
mod blocks;
mod chance;
mod check;
mod clock;
mod compare;
mod counts;
mod coverage;
mod datafiles;
mod eajson;
mod export;
mod fetch;
mod fill;
mod generate;
mod hash;
mod like;
mod listing;
mod load;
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
mod verify;

use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "ea", version, about = "The books of this repository, read from its files as they are")]
struct Cli {
    /// The repository's root. Without it: EA_ROOT, else the nearest folder above that holds cases/ and datasets/.
    #[arg(long, global = true, value_name = "DIR")]
    root: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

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
    Export,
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
    let root = match the_root(cli.root) {
        Ok(root) => root,
        Err(what) => {
            eprintln!("ea: {what}");
            return ExitCode::from(1);
        }
    };
    match cli.command {
        Command::Check => check_the_books(&root),
        Command::Counts { json } => print_the_counts(&root, json),
        Command::Table { name } => done(print_a_table(&root, name)),
        Command::Write { check } => write_the_generated_text(&root, check),
        Command::Methods { for_record, not_yet, json } => done(list_the_methods(&root, for_record.as_deref(), not_yet, json)),
        Command::Like { machine, group, fails, record, text, all } => {
            let asked = like::Ask { machines: machine, groups: group, fails, record: None, all };
            done(show_what_is_like(&root, asked, record.as_deref(), text.as_deref()))
        }
        Command::Rehearse { plan } => done(rehearse_the_look_up(&root, plan)),
        Command::Trial => done(run_the_trial(&root)),
        Command::Cases { filter, forms } => done(print_a_listing(&root, (listing::cases_asked, listing::cases), filter, forms.form())),
        Command::Hypotheses { filter, forms } => {
            done(print_a_listing(&root, (listing::of_done_cases_asked, listing::hypotheses), filter, forms.form()))
        }
        Command::Records { filter, forms } => {
            done(print_a_listing(&root, (listing::of_done_cases_asked, listing::records), filter, forms.form()))
        }
        Command::Lessons { filter, forms } => {
            done(print_a_listing(&root, (listing::of_done_cases_asked, listing::lessons), filter, forms.form()))
        }
        Command::Coverage { json } => done(show_the_coverage(&root, json)),
        Command::Show { case } => done(show_a_case(&root, &case)),
        Command::Compare { case, against, digits } => compare::run(&root, &case, against, digits),
        Command::Run { case, fresh, keep } => run::run(&root, &case, fresh, keep),
        Command::Verify { name, names } => verify::run(&root, name.as_deref(), names),
        Command::Fetch { name, names, fill } => fetch::run(&root, &name, names, fill),
        Command::Reproduce { case } => reproduce::run(&root, &case),
        Command::Steps { case } => steps::run(&root, &case),
        Command::Export => done(export::export_catalog(&root)),
    }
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
fn check_the_books(root: &Path) -> ExitCode {
    let (repo, mut problems) = load::load(root);
    let files_read = problems.is_empty();
    let (declared, notes) = check::declared(root, &repo, &problems);
    problems.extend(declared);
    // A note does not make the books wrong: it comes first, and the result after it.
    say(&notes.iter().map(|note| format!("note: {note}\n")).collect::<String>());
    problems.extend(check::check(&repo));
    if files_read {
        problems.extend(check::generated_text(&repo));
    }
    if problems.is_empty() {
        say(&format!("books ok ({} done, {} in progress)\n", repo.cases.len(), repo.in_progress.len()));
        return ExitCode::SUCCESS;
    }
    let code = report(problems);
    if !files_read {
        eprintln!("ea: the generated text and the pinned numbers were not judged, because a file does not read");
    }
    code
}

/// `ea counts`: as text, or as JSON.
fn print_the_counts(root: &Path, json: bool) -> ExitCode {
    let repo = match read_or_stop(root) {
        Ok(repo) => repo,
        Err(code) => return code,
    };
    let counts = counts::Counts::of(&repo);
    say(&if json { counts.to_json() } else { counts.to_text() });
    ExitCode::SUCCESS
}

/// `ea table`: one generated text, as `ea write` would put it between its markers.
fn print_a_table(root: &Path, name: Table) -> Result<(), ExitCode> {
    let repo = read_or_stop(root)?;
    say(&match name {
        Table::Cases => generate::cases_table(&repo),
        Table::Counts => generate::counts_block(&counts::Counts::of(&repo)),
        Table::Methods => generate::methods_table(&repo, ask::lists(&repo)?),
        Table::Shape => generate::shape_questions(ask::lists(&repo)?),
    });
    Ok(())
}

/// `ea write` and `ea write --check`. The whole plan is built first; a file that does not read
/// or a broken marker stops it before anything is written.
fn write_the_generated_text(root: &Path, check_only: bool) -> ExitCode {
    let repo = match read_or_stop(root) {
        Ok(repo) => repo,
        Err(code) => return code,
    };
    let plan = blocks::plan(&repo, &counts::Counts::of(&repo));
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
        if let Err(e) = blocks::write(root, path, text) {
            eprintln!("ea: {path}: cannot be written ({e})");
            return ExitCode::from(1);
        }
        say(&format!("wrote {path}\n"));
    }
    ExitCode::SUCCESS
}

/// `ea methods`: all the methods, those a named record's ticks allow, or those not yet used.
fn list_the_methods(root: &Path, for_record: Option<&str>, not_yet: bool, json: bool) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root)?;
    let lists = ask::lists(&repo)?;
    let record = for_record.map(|name| ask::record(&repo, lists, "--for", name)).transpose()?;
    let asked = methods::Ask { record: record.as_ref(), not_yet };
    if json {
        say(&methods::json(&repo, lists, &asked));
        if let Some(line) = ask::untagged_line(&repo) {
            eprintln!("ea: {line}");
        }
    } else {
        say(&(methods::text(&repo, lists, &asked) + &ask::untagged(&repo)));
    }
    Ok(())
}

/// `ea like`: the closed cases on the same machine kind, in the same group, with the same
/// failure, and with like data. Words are turned into kinds, groups and failures first, and the
/// lines that say how they were found come before the bands.
fn show_what_is_like(root: &Path, mut asked: like::Ask, record: Option<&str>, words: Option<&str>) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root)?;
    let lists = ask::lists(&repo)?;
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
            *value = ask::on_the_list(option, value, items, list)?;
        }
    }
    if let Some(name) = record {
        asked.record = Some(ask::record(&repo, lists, "--record", name)?);
    }
    let mut parts = Vec::new();
    if let Some(words) = words {
        if words.trim().is_empty() {
            eprintln!("ea: --text: no words given");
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
    say(&(parts.join("\n") + &ask::untagged(&repo)));
    Ok(())
}

/// `ea rehearse`: each closed case with tags hidden in turn and asked as a new case would.
fn rehearse_the_look_up(root: &Path, plan: bool) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root)?;
    let lists = ask::lists(&repo)?;
    let body = if plan { rehearse::plan(&repo, lists) } else { rehearse::text(&repo, lists) };
    say(&(body + &ask::untagged(&repo)));
    Ok(())
}

/// `ea trial`: the trial's files under `trial/`, read and counted. The tags are read as they are,
/// not as a look-up sees them. A file that does not read stops it before any count is made, and
/// so do files that disagree, once every file has read.
fn run_the_trial(root: &Path) -> Result<(), ExitCode> {
    let repo = read_or_stop(root)?;
    let lists = ask::lists(&repo)?;
    let (cases, mut problems) = load::trial::read(root);
    if problems.is_empty() {
        problems = trial::problems(&repo, &cases);
    }
    if !problems.is_empty() {
        return Err(report(problems));
    }
    say(&trial::text(&repo, lists, &cases));
    Ok(())
}

/// One of the four listings: the done cases, their hypotheses, the records or their lessons, in a form.
type Listing =
    (fn(&listing::Filter) -> Result<(), ExitCode>, fn(&model::Repo, &listing::Filter, listing::Form) -> Result<String, ExitCode>);

/// `ea cases`, `ea hypotheses`, `ea records`, `ea lessons`. A done case without tags is listed
/// with what it has, and named (`ea lessons` lists no such case, having no tags to read, and only
/// names it): after the listing when that is text, beside it on standard error otherwise.
fn print_a_listing(root: &Path, list: Listing, mut filter: listing::Filter, form: listing::Form) -> Result<(), ExitCode> {
    let (asked, list) = list;
    let repo = read_to_look_up(root)?;
    // The listing's own refusals of its options come before the lists are asked.
    asked(&filter)?;
    filter.resolve(&repo)?;
    let mut out = list(&repo, &filter, form)?;
    let untagged = if filter.lists_done_cases() { ask::untagged_listed(&repo) } else { None };
    if let Some(line) = untagged {
        if form == listing::Form::Text {
            out.push('\n');
            out.push_str(&text::wrap(&line, "", "    "));
        } else {
            eprintln!("ea: {line}");
        }
    }
    say(&out);
    Ok(())
}

/// `ea coverage`: the four grids of what has been done.
fn show_the_coverage(root: &Path, json: bool) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root)?;
    let lists = ask::lists(&repo)?;
    say(&if json { coverage::json(&repo, lists) } else { coverage::text(&repo, lists) + &ask::untagged(&repo) });
    Ok(())
}

/// `ea show`: one case in full. An unfinished case shows its status and no more.
fn show_a_case(root: &Path, asked: &str) -> Result<(), ExitCode> {
    let repo = read_to_look_up(root)?;
    say(&match ask::case(&repo, asked)? {
        ask::Found::Done(case) => show::case(case, repo.lists.as_ref()),
        ask::Found::Unfinished(id, status) => show::unfinished(id, status),
    });
    Ok(())
}

/// The books, for a command that computes from them. It stops when any file does not read, so
/// that no number comes from a partial read; it goes on when the books only disagree with each
/// other, which is for `ea check` to say.
fn read_or_stop(root: &Path) -> Result<model::Repo, ExitCode> {
    let (repo, problems) = load::load(root);
    if problems.is_empty() { Ok(repo) } else { Err(report(problems)) }
}

/// The books as a look-up sees them. Tags that name no machine kind give nothing to sort a case
/// by, as when the `tags.json` of a closed case is still the template's: such a case is taken as
/// one without tags, which every look-up leaves out, or lists with what it has, and names.
/// `ea check` reads the tags as they are, and says what they lack.
fn read_to_look_up(root: &Path) -> Result<model::Repo, ExitCode> {
    let mut repo = read_or_stop(root)?;
    for case in &mut repo.cases {
        if case.tags.as_ref().is_some_and(|tags| tags.machine.trim().is_empty()) {
            case.tags = None;
        }
    }
    Ok(repo)
}

/// Prints the problems, one per line, sorted and without repeats. The exit code is 1.
fn report(mut problems: Vec<problem::Problem>) -> ExitCode {
    frame::problem::sort_dedup(&mut problems);
    say(&problems.iter().map(|problem| format!("{problem}\n")).collect::<String>());
    ExitCode::from(1)
}

/// Writes to standard output. A reader that has gone away, as in `ea check | head`, is not an
/// error of this tool, so a failed write is let go.
fn say(text: &str) {
    use std::io::Write;
    let _ = std::io::stdout().write_all(text.as_bytes());
}
