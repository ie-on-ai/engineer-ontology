//! The listings: the closed cases, their hypotheses, their lessons and the dataset records,
//! narrowed by the filters they share, as text, as JSON or as a Markdown table.
//!
//! A filter chooses rows and never changes one: a record's row counts every done case that reads
//! it, whichever cases were asked for. A done case without tags is listed with what it has, and
//! passes only the filters that read no tags. An unfinished case is read for its status alone,
//! so `ea cases --status` lists it by that and by nothing else.

use crate::ask;
use crate::generate::row;
use crate::model::{Case, Hypothesis, Item, Lists, Record, Repo, Status, Tags, Verdict};
use crate::text;
use crate::voice::Voice;
use clap::builder::PossibleValue;
use serde_json::{Map, Value, json};
use std::process::ExitCode;

/// The filters the listings share. A case passes when it passes every one that is given.
#[derive(clap::Args)]
pub struct Filter {
    /// Answering this question, 1 to 5. A case counts under each question its tags list.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u8).range(1..=5))]
    pub question: Option<u8>,
    /// In this group of machine kinds: an id on lists/equipment.json.
    #[arg(long, value_name = "GROUP")]
    pub group: Option<String>,
    /// On this machine kind: an id on lists/equipment.json.
    #[arg(long, value_name = "KIND")]
    pub machine: Option<String>,
    /// With this failure: an id on lists/goes-wrong.json.
    #[arg(long, value_name = "FAILURE")]
    pub fails: Option<String>,
    /// Using this method: an id on lists/methods.json.
    #[arg(long, value_name = "METHOD")]
    pub method: Option<String>,
    /// Studying this part: an id on lists/parts.json.
    #[arg(long, value_name = "PART")]
    pub part: Option<String>,
    /// With a hold-back drawn this way: an id on lists/hold-back.json.
    #[arg(long, value_name = "HOW")]
    pub hold_back: Option<String>,
    /// With faults that came from here: an id on lists/faults-from.json.
    #[arg(long, value_name = "WHERE")]
    pub faults_from: Option<String>,
    /// Reading a record that has this tick: an id on lists/data-shape.json.
    #[arg(long, value_name = "TICK")]
    pub tick: Option<String>,
    /// With a limit of this kind: the `kind` of an entry of context.limits in the case file.
    #[arg(long, value_name = "KIND", value_parser = LIMIT_KINDS)]
    pub limit_kind: Option<String>,
    /// With a hypothesis of this kind: an id on lists/hypothesis-kinds.json.
    #[arg(long, value_name = "KIND")]
    pub kind: Option<String>,
    /// With a hypothesis that ended in this verdict. With --kind: one hypothesis that is both.
    #[arg(long, value_enum, value_name = "VERDICT")]
    pub verdict: Option<Verdict>,
    /// Cases with this status. A case that is not done is listed by `ea cases`, by its status alone.
    #[arg(long, value_enum, value_name = "STATUS")]
    pub status: Option<Status>,
    /// With these words: in a case's title, short name, part and equipment text (ea cases), in a
    /// hypothesis's statement (ea hypotheses), or in a record's name and title (ea records). A
    /// record that no closed case reads is found by its name alone.
    #[arg(long, value_name = "WORDS")]
    pub text: Option<String>,
}

/// The kinds of limit that a case file may have, as `bin/check-case` allows them. Any other
/// word would find nothing, and "no closed case" would read as an answer.
pub const LIMIT_KINDS: [&str; 4] = ["specification", "control", "baseline", "none"];

/// The form of a listing: text, unless one of these is given.
#[derive(clap::Args)]
pub struct Forms {
    /// Print the listing as JSON.
    #[arg(long, conflicts_with = "md")]
    json: bool,
    /// Print the listing as a Markdown table.
    #[arg(long)]
    md: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Text,
    Json,
    Md,
}

impl Forms {
    pub fn form(&self) -> Form {
        if self.json {
            Form::Json
        } else if self.md {
            Form::Md
        } else {
            Form::Text
        }
    }
}

impl clap::ValueEnum for Verdict {
    fn value_variants<'a>() -> &'a [Self] {
        &[Verdict::Supported, Verdict::Rejected, Verdict::CannotTell]
    }

    /// The words of a reader, and for `cannot tell` also the word as the case files write it.
    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(match self {
            Verdict::Supported => PossibleValue::new("supported"),
            Verdict::Rejected => PossibleValue::new("rejected"),
            Verdict::CannotTell => PossibleValue::new("cannot-tell").alias("cannot_tell"),
        })
    }
}

impl clap::ValueEnum for Status {
    fn value_variants<'a>() -> &'a [Self] {
        &[Status::Done, Status::Context, Status::Checkpoint, Status::Testing]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(PossibleValue::new(self.word()))
    }
}

/// An option to resolve: its name, its value, the `(id, title)` of its list and the list's name.
type Check<'a> = (&'a str, &'a mut Option<String>, Vec<(&'a str, &'a str)>, &'a str);

impl Filter {
    /// Whether anything but words narrows the done cases.
    fn asks_beside_words(&self) -> bool {
        let ids = [&self.group, &self.machine, &self.fails, &self.method, &self.part, &self.hold_back, &self.faults_from, &self.tick];
        let more = [&self.limit_kind, &self.kind];
        self.question.is_some() || self.verdict.is_some() || ids.iter().chain(&more).any(|option| option.is_some())
    }

    /// Whether nothing narrows the done cases: every one passes.
    fn asks_nothing(&self) -> bool {
        !self.asks_beside_words() && self.text.is_none()
    }

    /// The status asked for, when it is not `done`.
    fn not_done(&self) -> Option<Status> {
        self.status.filter(|status| *status != Status::Done)
    }

    /// Whether the listing is of done cases, as it is unless another status is asked for.
    pub fn lists_done_cases(&self) -> bool {
        self.not_done().is_none()
    }

    /// The words of `--text`, when it is given. No words at all are in every text, so they are a
    /// wrong command line.
    fn words(&self, voice: &mut Voice) -> Result<Option<&str>, ExitCode> {
        match self.text.as_deref() {
            Some(words) if words.trim().is_empty() => {
                voice.warn("--text: no words given");
                Err(ExitCode::from(2))
            }
            words => Ok(words),
        }
    }

    /// Turns each id or title given into the id it asks for. A value that is on no list is a
    /// wrong command line; a filter that needs the lists in a repository without them says so.
    pub fn resolve(&mut self, repo: &Repo, voice: &mut Voice) -> Result<(), ExitCode> {
        let on_a_list =
            [&self.group, &self.machine, &self.fails, &self.method, &self.part, &self.hold_back, &self.faults_from, &self.tick, &self.kind];
        if on_a_list.iter().all(|option| option.is_none()) {
            return Ok(());
        }
        let lists = ask::lists(repo, voice)?;
        fn items(items: &Option<Vec<Item>>) -> Vec<(&str, &str)> {
            items.iter().flatten().map(|item| (item.id.as_str(), item.title.as_str())).collect()
        }
        let groups = lists.equipment.iter().flatten().map(|group| (group.id.as_str(), group.title.as_str())).collect();
        let machines = lists
            .equipment
            .iter()
            .flatten()
            .flat_map(|group| group.machines.iter())
            .map(|(id, title)| (id.as_str(), title.as_str()))
            .collect();
        let ticks = lists
            .data_shape
            .iter()
            .flatten()
            .flat_map(|question| question.ticks.iter())
            .map(|(id, title)| (id.as_str(), title.as_str()))
            .collect();
        let methods = lists.methods.iter().flatten().map(|method| (method.id.as_str(), method.title.as_str())).collect();
        let parts = lists.parts.iter().flatten().map(|part| (part.id.as_str(), part.title.as_str())).collect();
        let checks: [Check; 9] = [
            ("--group", &mut self.group, groups, "equipment"),
            ("--machine", &mut self.machine, machines, "equipment"),
            ("--fails", &mut self.fails, items(&lists.goes_wrong), "goes-wrong"),
            ("--method", &mut self.method, methods, "methods"),
            ("--part", &mut self.part, parts, "parts"),
            ("--hold-back", &mut self.hold_back, items(&lists.hold_back), "hold-back"),
            ("--faults-from", &mut self.faults_from, items(&lists.faults_from), "faults-from"),
            ("--tick", &mut self.tick, ticks, "data-shape"),
            ("--kind", &mut self.kind, items(&lists.hypothesis_kinds), "hypothesis-kinds"),
        ];
        for (option, value, on, list) in checks {
            if let Some(typed) = value {
                *typed = ask::on_the_list(option, typed, &on, list, voice)?;
            }
        }
        Ok(())
    }

    /// The done cases that pass every filter but `--text`, which each listing looks for in its
    /// own rows. The filter has been resolved.
    pub fn cases<'a>(&self, repo: &'a Repo) -> Result<Vec<&'a Case>, ExitCode> {
        Ok(repo.cases.iter().filter(|case| self.passes(case, repo)).collect())
    }

    /// Whether a done case passes every filter given, `--text` left out. A case without tags
    /// passes only what reads no tags: its question, its records' ticks, its limits and its
    /// hypotheses' verdicts.
    fn passes(&self, case: &Case, repo: &Repo) -> bool {
        let tags = case.tags.as_ref();
        let among = |asked: &Option<String>, of: fn(&Tags) -> &[String]| {
            asked.as_ref().is_none_or(|asked| tags.is_some_and(|tags| of(tags).contains(asked)))
        };
        let group = |tags: &Tags| repo.lists.as_ref().and_then(|lists| lists.group_of(&tags.machine)).map(|group| group.id.as_str());
        self.question.is_none_or(|question| case.questions().contains(&question))
            && self.machine.as_ref().is_none_or(|kind| tags.is_some_and(|tags| tags.machine == *kind))
            && self.group.as_ref().is_none_or(|asked| tags.is_some_and(|tags| group(tags) == Some(asked.as_str())))
            && among(&self.fails, |tags| tags.goes_wrong.as_slice())
            && among(&self.method, |tags| tags.methods.as_slice())
            && among(&self.part, |tags| tags.parts.as_slice())
            && among(&self.hold_back, |tags| tags.hold_back.as_slice())
            && among(&self.faults_from, |tags| tags.faults_from.as_slice())
            && self.tick.as_ref().is_none_or(|tick| repo.ticks_of(case).contains(&tick.as_str()))
            && self.limit_kind.as_ref().is_none_or(|kind| limit_kinds(case).any(|found| found == kind))
            && ((self.kind.is_none() && self.verdict.is_none())
                || case.hypotheses.iter().any(|hypothesis| self.hypothesis(case, hypothesis)))
    }

    /// Whether a hypothesis is of the kind and ended in the verdict that are asked for.
    fn hypothesis(&self, case: &Case, hypothesis: &Hypothesis) -> bool {
        self.kind.as_ref().is_none_or(|kind| case.kind_of(&hypothesis.id) == Some(kind.as_str()))
            && self.verdict.is_none_or(|verdict| verdict_of(case, hypothesis) == Some(verdict))
    }
}

/// The kinds of the limits in a case's context, when the limits are a list of objects.
fn limit_kinds(case: &Case) -> impl Iterator<Item = &str> {
    case.context.get("limits").and_then(Value::as_array).into_iter().flatten().filter_map(|limit| limit.get("kind")?.as_str())
}

fn verdict_of(case: &Case, hypothesis: &Hypothesis) -> Option<Verdict> {
    case.verdict_of(&hypothesis.id).map(|entry| entry.verdict)
}

/// What `ea cases` refuses in its options before the lists are asked: another status beside a
/// filter, and an empty `--text`.
pub fn cases_asked(filter: &Filter, voice: &mut Voice) -> Result<(), ExitCode> {
    if filter.not_done().is_some() && !filter.asks_nothing() {
        voice.warn("--status: a case that is not done is listed by its status alone, so no other filter may stand beside it");
        return Err(ExitCode::from(2));
    }
    filter.words(voice).map(|_| ())
}

/// What `ea hypotheses` and `ea records` refuse in their options before the lists are asked.
pub fn of_done_cases_asked(filter: &Filter, voice: &mut Voice) -> Result<(), ExitCode> {
    of_done_cases(filter, voice)?;
    filter.words(voice).map(|_| ())
}

/// `ea cases`: the done cases that pass, each with its short name, and under it its questions,
/// its machine kind, its methods and how its hypotheses ended. With another status: the cases
/// that have it, by their folders.
pub fn cases(repo: &Repo, filter: &Filter, form: Form, voice: &mut Voice) -> Result<String, ExitCode> {
    cases_asked(filter, voice)?;
    if let Some(status) = filter.not_done() {
        return Ok(in_progress(repo, status, form));
    }
    let words = filter.words(voice)?;
    let mut cases = filter.cases(repo)?;
    cases.retain(|case| {
        let tags = case.tags.as_ref();
        let (short, part) = tags.map_or(("", ""), |tags| (tags.short.as_str(), tags.part.as_str()));
        words.is_none_or(|words| text::has_words(&format!("{} {} {short} {part} {}", case.id, case.title, case.equipment()), words))
    });

    let lists = repo.lists.as_ref();
    let kind = |tags: &Tags| lists.map_or(tags.machine.as_str(), |lists| lists.kind_title(&tags.machine)).to_string();
    let questions = |case: &Case| case.questions().iter().map(u8::to_string).collect::<Vec<String>>();
    let verdicts = |case: &Case| case.hypotheses.iter().map(|hypothesis| verdict_of(case, hypothesis)).collect::<Vec<Option<Verdict>>>();
    Ok(match form {
        Form::Text => {
            let rows: Vec<(Vec<String>, String)> = cases
                .iter()
                .map(|case| {
                    let questions = questions(case);
                    let mut under =
                        vec![format!("{} {}", if questions.len() == 1 { "question" } else { "questions" }, questions.join(", "))];
                    match case.tags.as_ref() {
                        Some(tags) => under.extend([kind(tags), tags.methods.join(", ")]),
                        None => under.push("no tags".to_string()),
                    }
                    let mut under: Vec<String> = under.iter().map(|part| text::one_line(part)).filter(|part| !part.is_empty()).collect();
                    // The counts come after that: put on one line again, they would lose their hold.
                    under.push(tally(&verdicts(case)));
                    (vec![case.id.clone(), short_name(case)], under.join("; "))
                })
                .collect();
            closed(&text::rows(&rows, ""), &text::counted(cases.len(), "closed case", "closed cases"))
        }
        Form::Json => as_json(cases.iter().map(|case| case_value(case, lists)).collect()),
        Form::Md => table(
            &["Case", "Short name", "Question", "Machine", "Methods", "Hypotheses", "Supported", "Rejected", "Cannot tell"],
            cases
                .iter()
                .map(|case| {
                    let verdicts = verdicts(case);
                    let (machine, methods) =
                        case.tags.as_ref().map_or(("no tags".to_string(), String::new()), |tags| (kind(tags), tags.methods.join(", ")));
                    let mut cells =
                        vec![case.id.clone(), short_name(case), questions(case).join(", "), or_dash(&machine), or_dash(&methods)];
                    cells.push(verdicts.len().to_string());
                    cells.extend(
                        [Verdict::Supported, Verdict::Rejected, Verdict::CannotTell].map(|verdict| count(&verdicts, verdict).to_string()),
                    );
                    cells
                })
                .collect(),
        ),
    })
}

/// `ea hypotheses`: the hypotheses of the cases that pass, narrowed by kind, by verdict and by
/// words in the statement. Each with its case, its kind and its verdict, and its statement under.
pub fn hypotheses(repo: &Repo, filter: &Filter, form: Form, voice: &mut Voice) -> Result<String, ExitCode> {
    of_done_cases(filter, voice)?;
    let words = filter.words(voice)?;
    let cases = filter.cases(repo)?;
    let listed: Vec<(&Case, &Hypothesis)> = cases
        .iter()
        .flat_map(|case| case.hypotheses.iter().map(|hypothesis| (*case, hypothesis)))
        .filter(|(case, hypothesis)| filter.hypothesis(case, hypothesis))
        .filter(|(_, hypothesis)| words.is_none_or(|words| text::has_words(&hypothesis.statement, words)))
        .collect();

    let kind = |case: &Case, hypothesis: &Hypothesis| or_dash(case.kind_of(&hypothesis.id).unwrap_or_default());
    let verdict = |case: &Case, hypothesis: &Hypothesis| verdict_of(case, hypothesis).map_or("no verdict", Verdict::plain).to_string();
    let cells = |case: &Case, hypothesis: &Hypothesis| {
        vec![case.id.clone(), hypothesis.id.clone(), kind(case, hypothesis), verdict(case, hypothesis)]
    };
    Ok(match form {
        Form::Text => {
            let rows: Vec<(Vec<String>, String)> =
                listed.iter().map(|(case, hypothesis)| (cells(case, hypothesis), hypothesis.statement.clone())).collect();
            let verdicts: Vec<Option<Verdict>> = listed.iter().map(|(case, hypothesis)| verdict_of(case, hypothesis)).collect();
            closed(&text::rows(&rows, ""), &tally(&verdicts))
        }
        Form::Json => as_json(listed.iter().map(|(case, hypothesis)| hypothesis_value(case, hypothesis)).collect()),
        Form::Md => table(
            &["Case", "Hypothesis", "Kind", "Verdict", "Statement"],
            listed
                .iter()
                .map(|(case, hypothesis)| {
                    let mut cells = cells(case, hypothesis);
                    cells.push(hypothesis.statement.clone());
                    cells
                })
                .collect(),
        ),
    })
}

/// One lesson of a closed case: a review line, or a rule that the case added or extended.
enum Lesson<'a> {
    Review(&'a str),
    Rule { id: &'a str, title: &'a str, extended: bool },
}

impl Lesson<'_> {
    /// What is said of a rule: `ID: TITLE`, or `ID` alone when it has no title.
    fn shown(&self) -> String {
        match self {
            Lesson::Review(line) => text::one_line(line),
            Lesson::Rule { id, title: "", .. } => text::one_line(id),
            Lesson::Rule { id, title, .. } => text::one_line(&format!("{id}: {title}")),
        }
    }

    /// What `--text` is matched against: the review line, or the rule's id and title.
    fn words(&self) -> String {
        match self {
            Lesson::Review(line) => line.to_string(),
            Lesson::Rule { id, title, .. } => format!("{id} {title}"),
        }
    }

    /// Where the lesson comes from, as the JSON and the table say it: `review`, `rule` for a
    /// rule the case added, or `extended` for one it extended.
    fn from(&self) -> &'static str {
        match self {
            Lesson::Review(_) => "review",
            Lesson::Rule { extended: false, .. } => "rule",
            Lesson::Rule { extended: true, .. } => "extended",
        }
    }
}

/// The lessons of one case with tags, in the order they are listed: its review lines, the rules it
/// added, the rules it extended. A blank line or a blank rule id is no lesson.
fn lessons_of<'a>(repo: &'a Repo, case: &'a Case) -> Option<(&'a Tags, Vec<Lesson<'a>>)> {
    let tags = case.tags.as_ref()?;
    let title_of_rule = |id: &str| -> &'a str { repo.rules.iter().find(|rule| rule.id == id).map_or("", |rule| rule.title.as_str()) };
    let reviews = tags.review.iter().map(|line| Lesson::Review(line));
    let added = tags.rules_added.iter().map(|id| Lesson::Rule { id: id.trim(), title: title_of_rule(id.trim()), extended: false });
    let extended = tags.rules_extended.iter().map(|id| Lesson::Rule { id: id.trim(), title: title_of_rule(id.trim()), extended: true });
    let kept = reviews
        .chain(added)
        .chain(extended)
        .filter(|lesson| !lesson.words().trim().is_empty() && !matches!(lesson, Lesson::Rule { id, .. } if id.is_empty()))
        .collect();
    Some((tags, kept))
}

/// One lesson as `ea lessons --json` gives it: its case, the case's short name, machine kind and
/// methods, where it comes from, and its text. Of a rule: its id and its heading, never its body.
fn lesson_value(case: &Case, tags: &Tags, lesson: &Lesson) -> Value {
    let mut entry = Map::new();
    let mut put = |key: &str, value: Value| entry.insert(key.to_string(), value);
    put("case", json!(case.id));
    put("short", json!(tags.short));
    put("machine", json!(tags.machine));
    put("methods", json!(tags.methods));
    match lesson {
        Lesson::Review(line) => {
            put("from", json!("review"));
            put("text", json!(text::one_line(line)));
        }
        Lesson::Rule { id, title, .. } => {
            put("from", json!(lesson.from()));
            put("rule", json!(text::one_line(id)));
            put("text", json!(text::one_line(title)));
        }
    }
    Value::Object(entry)
}

/// The lessons of these cases, as `ea lessons --json` gives them, but for the rules of the rule
/// files named in `without_books` (a file's name without `.md`), which are left out.
pub fn lesson_values(repo: &Repo, cases: &[&Case], without_books: &[String]) -> Vec<Value> {
    let left_out = |lesson: &Lesson| match lesson {
        Lesson::Review(_) => false,
        Lesson::Rule { id, .. } => repo.rules.iter().find(|rule| rule.id == *id).is_some_and(|rule| without_books.contains(&rule.file)),
    };
    cases
        .iter()
        .filter_map(|case| lessons_of(repo, case).map(|(tags, lessons)| (*case, tags, lessons)))
        .flat_map(|(case, tags, lessons)| {
            lessons.into_iter().filter(|lesson| !left_out(lesson)).map(move |lesson| lesson_value(case, tags, &lesson)).collect::<Vec<_>>()
        })
        .collect()
}

/// `ea lessons`: the review lines, the rules added and the rules extended of the cases that
/// pass, whatever the machine. Each case is a block: its head, its machine kind and methods, then a line for each
/// lesson. Words are matched against the lessons themselves, and a case is listed when any of
/// its lessons is left.
pub fn lessons(repo: &Repo, filter: &Filter, form: Form, voice: &mut Voice) -> Result<String, ExitCode> {
    of_done_cases(filter, voice)?;
    let words = filter.words(voice)?;
    let cases = filter.cases(repo)?;
    let listed: Vec<(&Case, &Tags, Vec<Lesson>)> = cases
        .iter()
        .filter_map(|case| {
            let (tags, lessons) = lessons_of(repo, case)?;
            let kept: Vec<Lesson> =
                lessons.into_iter().filter(|lesson| words.is_none_or(|words| text::has_words(&lesson.words(), words))).collect();
            (!kept.is_empty()).then_some((*case, tags, kept))
        })
        .collect();

    let lists = repo.lists.as_ref();
    let kind = |tags: &Tags| lists.map_or(tags.machine.as_str(), |lists| lists.kind_title(&tags.machine)).to_string();
    let total: usize = listed.iter().map(|(_, _, lessons)| lessons.len()).sum();
    Ok(match form {
        Form::Text => {
            let mut out = String::new();
            for (case, tags, lessons) in &listed {
                out.push_str(&format!("{}  {}\n", case.id, short_name(case)));
                let under: Vec<String> =
                    [kind(tags), tags.methods.join(", ")].iter().map(|part| text::one_line(part)).filter(|part| !part.is_empty()).collect();
                out.push_str(&text::wrap(&under.join("; "), "    ", "    "));
                for lesson in lessons {
                    let first = match lesson.from() {
                        "review" => "    review  ",
                        "rule" => "    rule    ",
                        _ => "    extends ",
                    };
                    out.push_str(&text::wrap(&lesson.shown(), first, "            "));
                }
            }
            let closing = if total == 0 {
                text::counted(0, "lesson", "lessons")
            } else {
                format!("{} in {}", text::counted(total, "lesson", "lessons"), text::counted(listed.len(), "closed case", "closed cases"))
            };
            closed(&out, &closing)
        }
        Form::Json => as_json(
            listed.iter().flat_map(|(case, tags, lessons)| lessons.iter().map(move |lesson| lesson_value(case, tags, lesson))).collect(),
        ),
        Form::Md => table(
            &["Case", "Machine", "Methods", "From", "Lesson"],
            listed
                .iter()
                .flat_map(|(case, tags, lessons)| {
                    let kind = kind(tags);
                    lessons.iter().map(move |lesson| {
                        [case.id.as_str(), &kind, &tags.methods.join(", "), lesson.from(), &lesson.shown()]
                            .iter()
                            .map(|cell| or_dash(cell))
                            .collect()
                    })
                })
                .collect(),
        ),
    })
}

/// `ea records`: the records that the passing cases read, narrowed by a tick of the record and
/// by words in its name and title. Each with how many done cases read it, its access, licence
/// and publish decision, and its ticks under. When nothing is asked for, every record file is
/// listed, and one that no done case reads says so: it is counted, not opened. Words alone
/// still find such a record, by its name. Any other filter goes by the cases that read a record
/// or by its ticks, and leaves it out: the listing then says how many it left out.
pub fn records(repo: &Repo, filter: &Filter, form: Form, voice: &mut Voice) -> Result<String, ExitCode> {
    of_done_cases(filter, voice)?;
    let words = filter.words(voice)?;
    let cases = filter.cases(repo)?;
    let every = filter.asks_nothing();
    let by_name = words.filter(|_| !filter.asks_beside_words());
    let fits = |record: &Record| {
        let name = record.name.as_str();
        cases.iter().any(|case| case.records_read().contains(&name))
            && filter.tick.as_ref().is_none_or(|tick| record.shape.iter().flatten().any(|found| found == tick))
            && words.is_none_or(|words| text::has_words(&format!("{name} {}", record.title.as_deref().unwrap_or_default()), words))
    };
    let listed: Vec<(&str, Option<&Record>)> = repo
        .record_files
        .iter()
        .map(|name| (name.as_str(), repo.records.iter().find(|record| record.name == *name)))
        .filter(|(name, record)| match record {
            _ if every => true,
            Some(record) => fits(record),
            None => by_name.is_some_and(|words| text::has_words(name, words)),
        })
        .collect();
    let unread = repo.record_files.iter().filter(|name| !repo.records.iter().any(|record| record.name == **name)).count();
    let left_out = if every || by_name.is_some() { 0 } else { unread };
    if left_out > 0 && form != Form::Text {
        voice.warn(&unread_left_out(left_out, true));
    }

    // Every done case that reads the record, whichever cases were asked for.
    let read_by = |name: &str| {
        repo.cases.iter().filter(|case| case.records_read().contains(&name)).map(|case| case.id.as_str()).collect::<Vec<&str>>()
    };
    let ticks = |record: &Record| {
        record.shape.as_ref().filter(|ticks| !ticks.is_empty()).map_or("not ticked".to_string(), |ticks| ticks.join(", "))
    };
    let said = |record: &Record| {
        let publish = record.publish.as_ref().map(|publish| publish.decision.as_str());
        [record.access.as_deref(), record.licence.as_deref(), publish].map(|value| or_dash(value.unwrap_or_default()))
    };
    Ok(match form {
        Form::Text => {
            let rows: Vec<(Vec<String>, String)> = listed
                .iter()
                .map(|(name, record)| match record {
                    Some(record) => {
                        let mut cells = vec![name.to_string(), text::counted(read_by(name).len(), "case", "cases")];
                        cells.extend(said(record));
                        (cells, ticks(record))
                    }
                    None => (vec![name.to_string(), "not read by a closed case".to_string()], String::new()),
                })
                .collect();
            let mut closing = text::counted(listed.len(), "record", "records");
            if every && !listed.is_empty() {
                closing.push_str(&format!(", {} read by a closed case", listed.iter().filter(|(_, record)| record.is_some()).count()));
            }
            if left_out > 0 {
                closing.push_str(&format!(" ({})", unread_left_out(left_out, false)));
            }
            closed(&text::rows(&rows, ""), &closing)
        }
        Form::Json => as_json(listed.iter().map(|(name, record)| record_value(name, *record, &read_by(name))).collect()),
        Form::Md => table(
            &["Record", "Read by", "Ticks", "Access", "Licence", "Publish"],
            listed
                .iter()
                .map(|(name, record)| match record {
                    Some(record) => {
                        let mut cells = vec![name.to_string(), read_by(name).join(", "), ticks(record)];
                        cells.extend(said(record));
                        cells
                    }
                    None => {
                        let mut cells = vec![name.to_string(), "no closed case".to_string()];
                        cells.extend(["-"; 4].map(String::from));
                        cells
                    }
                })
                .collect(),
        ),
    })
}

/// What a listing says of the records that no done case reads, when a filter leaves them out.
/// Where the line has just counted records, the noun goes unsaid.
fn unread_left_out(n: usize, named: bool) -> String {
    let (record, records) = if named { (" record", " records") } else { ("", "") };
    match n {
        1 => format!("the one{record} that no closed case reads is left out"),
        _ => format!("the {n}{records} that no closed case reads are left out"),
    }
}

/// The unfinished cases that have a status: each by its folder and the status, and no more.
fn in_progress(repo: &Repo, status: Status, form: Form) -> String {
    let folders: Vec<&str> = repo.in_progress.iter().filter(|(_, found)| *found == status).map(|(folder, _)| folder.as_str()).collect();
    let rows: Vec<Vec<String>> = folders.iter().map(|folder| vec![folder.to_string(), status.word().to_string()]).collect();
    match form {
        Form::Text if folders.is_empty() => format!("no case in progress has the status {}\n", status.word()),
        Form::Text => closed(&text::columns(&rows, ""), &text::counted(folders.len(), "case in progress", "cases in progress")),
        Form::Json => as_json(folders.iter().map(|folder| json!({"id": folder, "status": status.word()})).collect()),
        Form::Md => table(&["Case", "Status"], rows),
    }
}

/// Hypotheses and records are those of done cases: an unfinished case has none that are read.
fn of_done_cases(filter: &Filter, voice: &mut Voice) -> Result<(), ExitCode> {
    if filter.lists_done_cases() {
        return Ok(());
    }
    voice.warn("--status: a case that is not done is read for its status alone, so only ea cases lists it");
    Err(ExitCode::from(2))
}

/// The short name of a case on one line, or a dash when its tags give none.
fn short_name(case: &Case) -> String {
    or_dash(case.tags.as_ref().map_or("", |tags| tags.short.as_str()))
}

/// Text on one line, or a dash when there is none.
fn or_dash(text: &str) -> String {
    let text = text::one_line(text);
    if text.is_empty() { "-".to_string() } else { text }
}

fn count(verdicts: &[Option<Verdict>], verdict: Verdict) -> usize {
    verdicts.iter().filter(|found| **found == Some(verdict)).count()
}

/// How hypotheses ended: `3 hypotheses: 1 supported, 2 rejected, 0 cannot tell`, and how many
/// have no verdict when any has none. Each number is held to its words, so that a line breaks
/// between two counts and not inside one; the text is for `text::wrap`, which writes it plain.
fn tally(verdicts: &[Option<Verdict>]) -> String {
    if verdicts.is_empty() {
        return text::whole(&text::counted(0, "hypothesis", "hypotheses"));
    }
    let [supported, rejected, cannot_tell] =
        [Verdict::Supported, Verdict::Rejected, Verdict::CannotTell].map(|verdict| count(verdicts, verdict));
    let mut counts = vec![format!("{supported} supported"), format!("{rejected} rejected"), format!("{cannot_tell} cannot tell")];
    let without = verdicts.iter().filter(|found| found.is_none()).count();
    if without > 0 {
        counts.push(format!("{without} without a verdict"));
    }
    let counts: Vec<String> = counts.iter().map(|count| text::whole(count)).collect();
    let all = text::whole(&format!("{}:", text::counted(verdicts.len(), "hypothesis", "hypotheses")));
    format!("{all} {}", counts.join(", "))
}

/// The rows of a text listing and its closing line, a blank line between them. With no rows the
/// closing line stands alone. The closing line is wrapped as the rows are.
fn closed(rows: &str, closing: &str) -> String {
    let closing = text::wrap(closing, "", "");
    if rows.is_empty() { closing } else { format!("{rows}\n{closing}") }
}

/// One case as JSON: the same entry `ea cases --json` prints, shared with `ea export`.
pub(crate) fn case_value(case: &Case, lists: Option<&Lists>) -> Value {
    let verdicts: Vec<Option<Verdict>> = case.hypotheses.iter().map(|hypothesis| verdict_of(case, hypothesis)).collect();
    let tags = case.tags.as_ref();
    let mut entry = Map::new();
    let mut put = |key: &str, value: Value| entry.insert(key.to_string(), value);
    put("id", json!(case.id));
    if let Some(tags) = tags {
        put("short", json!(tags.short));
    }
    put("title", json!(case.title));
    put("status", json!(Status::Done.word()));
    put("questions", json!(case.questions()));
    if let Some(tags) = tags {
        put("machine", json!(tags.machine));
        if let Some(group) = lists.and_then(|lists| lists.group_of(&tags.machine)) {
            put("group", json!(group.id));
        }
        put("part", json!(tags.part));
        put("parts", json!(tags.parts));
        put("goes_wrong", json!(tags.goes_wrong));
        put("faults_from", json!(tags.faults_from));
        put("hold_back", json!(tags.hold_back));
        put("methods", json!(tags.methods));
    }
    put("records", json!(case.records_read()));
    put("hypotheses", json!(verdicts.len()));
    for verdict in [Verdict::Supported, Verdict::Rejected, Verdict::CannotTell] {
        put(verdict.word(), json!(count(&verdicts, verdict)));
    }
    Value::Object(entry)
}

/// One hypothesis as JSON: the same entry `ea hypotheses --json` prints, shared with `ea export`.
pub(crate) fn hypothesis_value(case: &Case, hypothesis: &Hypothesis) -> Value {
    let entry_of = case.verdict_of(&hypothesis.id);
    let mut entry = Map::new();
    let mut put = |key: &str, value: Value| entry.insert(key.to_string(), value);
    put("case", json!(case.id));
    put("id", json!(hypothesis.id));
    if let Some(kind) = case.kind_of(&hypothesis.id) {
        put("kind", json!(kind));
    }
    if let Some(found) = entry_of {
        put("verdict", json!(found.verdict.word()));
    }
    put("statement", json!(hypothesis.statement));
    if let Some(said) = entry_of.and_then(|found| found.deciding_text.as_deref()) {
        put("deciding_text", json!(said));
    }
    Value::Object(entry)
}

/// One record as JSON: the same entry `ea records --json` prints, shared with `ea export`.
/// `read_by` is given, so `ea export` may name only the cases it exported.
pub(crate) fn record_value(name: &str, record: Option<&Record>, read_by: &[&str]) -> Value {
    let mut entry = Map::new();
    let mut put = |key: &str, value: Value| entry.insert(key.to_string(), value);
    put("name", json!(name));
    if let Some(title) = record.and_then(|record| record.title.as_deref()) {
        put("title", json!(title));
    }
    put("read_by", json!(read_by));
    if let Some(record) = record {
        let publish = record.publish.as_ref().map(|publish| publish.decision.clone());
        let fields =
            [("shape", record.shape.as_ref().map(|ticks| json!(ticks))), ("access", record.access.as_ref().map(|access| json!(access)))];
        let more =
            [("licence", record.licence.as_ref().map(|licence| json!(licence))), ("publish", publish.map(|decision| json!(decision)))];
        for (key, value) in fields.into_iter().chain(more) {
            if let Some(value) = value {
                put(key, value);
            }
        }
    }
    Value::Object(entry)
}

/// A listing as JSON: a list, an entry a row.
pub(crate) fn as_json(list: Vec<Value>) -> String {
    format!("{:#}\n", Value::Array(list))
}

/// A listing as a Markdown table: a head, the line under it, and a row for each entry.
fn table(head: &[&str], rows: Vec<Vec<String>>) -> String {
    let head: Vec<String> = head.iter().map(|cell| cell.to_string()).collect();
    let mut out = row(&head);
    out.push_str(&format!("|{}\n", "---|".repeat(head.len())));
    out.extend(rows.iter().map(|cells| row(cells)));
    out
}
