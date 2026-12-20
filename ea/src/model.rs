//! Plain data: what the files say, once read.
//!
//! Some fields are read strictly, so that a malformed file fails, and are first used by a later
//! stage (a hypothesis's statement is printed by the look-up). Hence the allowance below.
#![allow(dead_code)]

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Context,
    Checkpoint,
    Testing,
    Done,
}

impl Status {
    /// The word as the case files write it.
    pub fn word(self) -> &'static str {
        match self {
            Status::Context => "context",
            Status::Checkpoint => "checkpoint",
            Status::Testing => "testing",
            Status::Done => "done",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Supported,
    Rejected,
    CannotTell,
}

impl Verdict {
    /// The word as the case files write it.
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Supported => "supported",
            Verdict::Rejected => "rejected",
            Verdict::CannotTell => "cannot_tell",
        }
    }

    /// The word as a reader is shown it.
    pub fn plain(self) -> &'static str {
        match self {
            Verdict::Supported => "supported",
            Verdict::Rejected => "rejected",
            Verdict::CannotTell => "cannot tell",
        }
    }
}

pub struct Hypothesis {
    pub id: String,
    pub statement: String,
    /// `proposed`, `agreed` or `tested`.
    pub status: String,
}

/// One entry of `verdicts` in a case file.
pub struct VerdictEntry {
    pub hypothesis: String,
    pub verdict: Verdict,
    pub deciding_number: Option<f64>,
    /// The entry's `deciding_text`, when it has one that is text. It is read freely.
    pub deciding_text: Option<String>,
    pub test: String,
}

pub struct Finding {
    pub id: String,
    pub statement: String,
}

/// One `out/verdict-<id>.csv` that read cleanly: its name and its one row.
pub struct VerdictFile {
    /// The part of the file's name between `verdict-` and `.csv`.
    pub named_for: String,
    pub hypothesis: String,
    pub verdict: String,
    pub deciding_number: Option<f64>,
    /// The number's cell as the file has it, for a problem's text.
    pub number_as_written: String,
}

/// A done case. An unfinished case never becomes one.
pub struct Case {
    /// The folder's name.
    pub id: String,
    /// The id written in `case.json`.
    pub declared_id: String,
    pub title: String,
    pub question: u8,
    pub dataset: String,
    pub hypotheses: Vec<Hypothesis>,
    /// The ids of the entries of `tests` in `case.json`.
    pub test_ids: Vec<String>,
    pub verdicts: Vec<VerdictEntry>,
    pub findings: Vec<Finding>,
    /// The case file's `context` as it comes: free text and free shapes. Null when there is none.
    pub context: serde_json::Value,
    /// `inferred`, `actions` and `open_items` as they come: those the case file has, in that
    /// order, each with its name.
    pub more: Vec<(String, serde_json::Value)>,
    /// One per `out/verdict-*.csv` that read cleanly.
    pub verdict_files: Vec<VerdictFile>,
    /// What the verdict files that did not read are named for. Their problems are already said.
    pub verdict_files_unread: Vec<String>,
    /// The files matching `cases/<id>/tests/test-*.R`.
    pub tests: usize,
    /// The record names in the case's `reads.json`, when it has one that read cleanly.
    pub reads: Option<Vec<String>>,
    /// The case's `tags.json`, when it has one that read cleanly.
    pub tags: Option<Tags>,
    /// Whether the case has a `tags.json` at all. One that did not read has its problems said.
    pub has_tags_file: bool,
    /// The case's `card.json`, when it has one that read cleanly.
    pub card: Option<Card>,
    /// Whether the case has a `card.json` at all. One that did not read has its problems said.
    pub has_card_file: bool,
    /// The case's `desk.json`, when it has one that read cleanly.
    pub desk: Option<Desk>,
    /// The entries of the case's `decisions.json`, oldest first. Empty when there is none, or
    /// when it did not read.
    pub decisions: Vec<Decision>,
}

impl Case {
    /// What the context says the equipment is, when it says so in text.
    pub fn equipment(&self) -> &str {
        self.context.get("equipment").and_then(serde_json::Value::as_str).unwrap_or("")
    }

    /// The records the case reads: the list in its `reads.json`, else the one in `case.json`.
    pub fn records_read(&self) -> Vec<&str> {
        match &self.reads {
            Some(names) => names.iter().map(String::as_str).collect(),
            None => vec![self.dataset.as_str()],
        }
    }

    /// The kind of a hypothesis, as the case's tags name it.
    pub fn kind_of(&self, hypothesis: &str) -> Option<&str> {
        let tags = self.tags.as_ref()?;
        tags.hypotheses.iter().find(|(id, _)| id == hypothesis).map(|(_, kind)| kind.as_str())
    }

    /// The verdict entry of a hypothesis, when the case file has one.
    pub fn verdict_of(&self, hypothesis: &str) -> Option<&VerdictEntry> {
        self.verdicts.iter().find(|entry| entry.hypothesis == hypothesis)
    }

    /// The questions the case answers, in rising order and each once: those its tags list,
    /// else the one in `case.json`.
    pub fn questions(&self) -> Vec<u8> {
        let mut questions = self.tags.as_ref().map(|tags| tags.questions.clone()).unwrap_or_default();
        if questions.is_empty() {
            questions.push(self.question);
        }
        questions.sort_unstable();
        questions.dedup();
        questions
    }
}

/// A case's `tags.json`: what the case file does not say and what a look-up needs.
pub struct Tags {
    pub short: String,
    pub data: String,
    pub questions: Vec<u8>,
    pub machine: String,
    pub part: String,
    pub goes_wrong: Vec<String>,
    pub faults_from: Vec<String>,
    pub hold_back: Vec<String>,
    pub methods: Vec<String>,
    /// Method id and note, in the order of the file.
    pub method_notes: Vec<(String, String)>,
    /// Hypothesis id and kind id, in the order of the file.
    pub hypotheses: Vec<(String, String)>,
    pub review: Vec<String>,
    pub rules_added: Vec<String>,
    /// The rules this case extended, which an earlier case added: empty when the field is left out.
    pub rules_extended: Vec<String>,
    /// The parts this case studied, ids on `lists/parts.json`: empty when the field is left out.
    pub parts: Vec<String>,
}

impl Tags {
    /// The case's note on a method, when it has one that says something.
    pub fn note(&self, method: &str) -> Option<&str> {
        self.method_notes.iter().find(|(noted, _)| noted == method).map(|(_, note)| note.trim()).filter(|note| !note.is_empty())
    }
}

/// Where publishing a record stands. A yes or a no is the owner's decision and has its date.
#[derive(Clone)]
pub struct Publish {
    /// `yes`, `no` or `undecided`.
    pub decision: String,
    pub date: Option<String>,
    pub note: Option<String>,
}

/// A record that a done case reads, or one named on the command line, once it read cleanly. The
/// fields this tool added are None where the record does not have them yet.
#[derive(Clone)]
pub struct Record {
    /// The file's name without `.json`.
    pub name: String,
    /// The name written in the record.
    pub declared_name: String,
    /// The record's `title`, when it has one that is text. It is read freely.
    pub title: Option<String>,
    /// `open`, `sign-in` or `by-hand`.
    pub access: Option<String>,
    pub fetch_note: Option<String>,
    pub licence: Option<String>,
    pub publish: Option<Publish>,
    pub shape: Option<Vec<String>>,
    pub listing_holds_outcome: Option<bool>,
}

pub struct Rule {
    /// The rule file's name without `.md`: `measuring`.
    pub file: String,
    pub id: String,
    /// The text after the first colon of the heading, trimmed; empty when the heading has none.
    pub title: String,
    /// The text after `**Last used:**`, when the rule has such a line.
    pub last_used: Option<String>,
}

/// Bilingual (`ko` / `en`) text on a public card.
pub struct Bilingual<T> {
    pub ko: T,
    pub en: T,
}

/// A done case's `card.json`: its domain, its parts and its mechanism in Korean and English.
pub struct Card {
    pub domain: String,
    pub parts: Bilingual<Vec<String>>,
    pub mechanism: Bilingual<String>,
}

/// An item of `lists/domains.json`: a domain with its Korean and English labels.
pub struct Domain {
    pub id: String,
    pub title: String,
    pub ko: String,
    pub en: String,
    pub means: String,
}

/// An item of a plain list: what goes wrong, where the faults came from, how the hold-back was
/// drawn, the kinds of hypothesis.
pub struct Item {
    pub id: String,
    pub title: String,
    pub means: String,
}

/// A group of machine kinds, by what the machines do.
pub struct Group {
    pub id: String,
    pub title: String,
    pub does: String,
    /// The id and the title of each machine kind.
    pub machines: Vec<(String, String)>,
}

pub struct Method {
    pub id: String,
    pub title: String,
    pub when: String,
    pub questions: Vec<u8>,
    /// Every entry is needed; within an entry, any one tick will do.
    pub needs: Vec<Vec<String>>,
}

/// One question about the shape of a dataset, and the ticks that answer it.
pub struct ShapeQuestion {
    pub question: String,
    pub asks: String,
    /// The id and the title of each tick.
    pub ticks: Vec<(String, String)>,
}

/// The seven name lists. A list that did not read is None: its problems are already said, and
/// nothing is checked against it.
pub struct Lists {
    pub equipment: Option<Vec<Group>>,
    pub goes_wrong: Option<Vec<Item>>,
    pub methods: Option<Vec<Method>>,
    pub data_shape: Option<Vec<ShapeQuestion>>,
    pub faults_from: Option<Vec<Item>>,
    pub hold_back: Option<Vec<Item>>,
    pub hypothesis_kinds: Option<Vec<Item>>,
    /// The list of signal kinds. It is not one of the seven: None when `lists/signals.json` is not
    /// there, or did not read.
    pub signals: Option<Vec<Item>>,
    /// The list of domains. It is not one of the seven: None when `lists/domains.json` is not
    /// there, or did not read.
    pub domains: Option<Vec<Domain>>,
    /// The list of parts. It is not one of the seven: None when `lists/parts.json` is not there,
    /// or did not read.
    pub parts: Option<Vec<Part>>,
}

/// A part of a machine, and the machine kinds that have it.
pub struct Part {
    pub id: String,
    pub title: String,
    /// Ids on `lists/equipment.json`.
    pub machines: Vec<String>,
}

impl Lists {
    /// The id of every machine kind, over all groups.
    pub fn machine_kinds(&self) -> Option<Vec<&str>> {
        let groups = self.equipment.as_ref()?;
        Some(groups.iter().flat_map(|group| group.machines.iter().map(|(id, _)| id.as_str())).collect())
    }

    /// The id of every tick, over all questions.
    pub fn ticks(&self) -> Option<Vec<&str>> {
        let questions = self.data_shape.as_ref()?;
        Some(questions.iter().flat_map(|question| question.ticks.iter().map(|(id, _)| id.as_str())).collect())
    }

    /// The group that holds a machine kind. None for a kind that is on no list.
    pub fn group_of(&self, kind: &str) -> Option<&Group> {
        self.equipment.iter().flatten().find(|group| group.machines.iter().any(|(id, _)| id == kind))
    }

    /// The title of a machine kind. A kind that is on no list, or has no title, stands as written.
    pub fn kind_title<'a>(&'a self, kind: &'a str) -> &'a str {
        let kinds = self.equipment.iter().flatten().flat_map(|group| group.machines.iter());
        kinds.filter(|(id, _)| id == kind).map(|(_, title)| title.trim()).find(|title| !title.is_empty()).unwrap_or(kind)
    }
}

/// The title of an item of a plain list. An id that is not on the list, or has no title, stands
/// as written.
pub fn title_of<'a>(items: &'a Option<Vec<Item>>, id: &'a str) -> &'a str {
    items.iter().flatten().filter(|item| item.id == id).map(|item| item.title.trim()).find(|title| !title.is_empty()).unwrap_or(id)
}

/// One entry of a signal dictionary: a column, or `count` like columns.
#[derive(Clone, Debug)]
pub struct Signal {
    pub column: String,
    pub file: Option<String>,
    pub count: Option<u64>,
    pub means: String,
    pub kind: String,
    pub unit: String,
    pub rate: String,
    pub source: String,
}

/// `datasets/NAME.signals.json`, read.
#[derive(Clone, Debug)]
pub struct Dictionary {
    pub record: String,
    pub draft: bool,
    pub read_on: Option<String>,
    pub signals: Vec<Signal>,
}

#[derive(Default)]
pub struct Repo {
    pub root: PathBuf,
    /// Every folder under `cases/` that holds a `case.json`, in name order.
    pub case_folders: Vec<String>,
    /// The done cases that read cleanly, in id order.
    pub cases: Vec<Case>,
    /// The folder and the status of each unfinished case.
    pub in_progress: Vec<(String, Status)>,
    /// The name of every `datasets/*.json`, without `.json`.
    pub record_files: Vec<String>,
    /// The records that a done case reads, when they read cleanly.
    pub records: Vec<Record>,
    /// The record name `X` of every `datasets/X.signals.json`, in name order.
    pub signal_files: Vec<String>,
    /// The signal dictionaries that read cleanly, in name order.
    pub dictionaries: Vec<Dictionary>,
    pub rules: Vec<Rule>,
    /// The files matching `tests/test-*.R` and `tests/test-*.sh`, the patterns of `tests/run.sh`.
    pub shared_tests: usize,
    /// The name lists. None when there is no `lists/` folder.
    pub lists: Option<Lists>,
}

impl Repo {
    /// The ticks of the records a case reads, as those records have them.
    pub fn ticks_of(&self, case: &Case) -> Vec<&str> {
        let read = case.records_read();
        let records = self.records.iter().filter(|record| read.contains(&record.name.as_str()));
        records.flat_map(|record| record.shape.iter().flatten()).map(String::as_str).collect()
    }
}

/// Where a checklist line comes from: one of the case's review lines, counted from 1, or a rule it
/// added, by id.
pub enum Source {
    Review(usize),
    Rule(String),
}

/// One yes/no item of a case's checklist: what a plan does, and the review line or rule it is
/// drawn from.
pub struct ChecklistItem {
    pub id: String,
    pub text: String,
    pub from: Source,
}

/// A review line or rule that gave no item, and why no plan could have foreseen it.
pub struct DroppedLine {
    pub from: Source,
    pub why: String,
}

/// A case's `trial/<id>/checklist.json`.
pub struct Checklist {
    pub items: Vec<ChecklistItem>,
    pub dropped: Vec<DroppedLine>,
}

/// A plan's `form.json`: the fields of a case's tags, as list ids.
pub struct Form {
    pub methods: Vec<String>,
    pub hold_back: Vec<String>,
    pub goes_wrong: Vec<String>,
    pub faults_from: Vec<String>,
    /// Hypothesis name and kind id, in the order of the file.
    pub hypotheses: Vec<(String, String)>,
}

/// The name a plan is judged under, so that the judge does not know which plan had the look-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    X,
    Y,
}

/// A case's `key.json`, once opened: which label had the look-up.
pub struct Key {
    pub look_up: Label,
    /// The SHA-256 of the file's bytes, as lowercase hex.
    pub sha256: String,
}

/// One folder under `trial/`: a case planned twice and judged. A file that is not there, or that
/// did not read, is None.
pub struct TrialCase {
    /// The folder's name, which is the case's.
    pub id: String,
    pub checklist: Option<Checklist>,
    /// The plans' forms: X, then Y.
    pub forms: [Option<Form>; 2],
    /// The judgments of X, then of Y: item id and yes, in the order of the file.
    pub judgments: Option<[Vec<(String, bool)>; 2]>,
    pub key: Option<Key>,
    /// The hash committed before the key was opened: the first 64 characters of `key.sha256`.
    pub committed: Option<String>,
}

/// `cases/<id>/desk.json`: a chart of a closed case, and what on it needs a person.
#[derive(Debug, Clone, PartialEq)]
pub struct Desk {
    pub title: String,
    pub chart: Chart,
    pub points: Vec<Point>,
    /// The same desk with its words in Korean, when the file gives them.
    pub ko: Option<Box<Desk>>,
}

/// The chart of a desk: one dot for each row of one CSV file of the case.
#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    /// The file, from the case's folder.
    pub file: String,
    pub about: String,
    pub x: Axis,
    pub y: Axis,
    /// The column that names each row's group.
    pub group_column: String,
    pub groups: Vec<DeskGroup>,
    /// Further columns, shown when a dot is selected.
    pub facts: Vec<Fact>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Axis {
    pub column: String,
    pub kind: AxisKind,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisKind {
    Date,
    Number,
    /// A fraction from 0 to 1, shown as a percentage.
    Share,
}

impl AxisKind {
    pub fn word(self) -> &'static str {
        match self {
            AxisKind::Date => "date",
            AxisKind::Number => "number",
            AxisKind::Share => "share",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskGroup {
    pub id: String,
    pub title: String,
    pub mark: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub column: String,
    pub title: String,
}

/// One thing on a desk: a question with two to four choices, and a line to drag when a choice
/// takes one. With a pick it is the agent's decision, which a person may overrule; with none it
/// is a question that only a person can answer, and `needs` says what they have for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub id: String,
    /// The findings of the case it comes from.
    pub from: Vec<String>,
    /// The files of the case that its numbers come from.
    pub sources: Vec<String>,
    pub say: String,
    /// What the person has and the data has not. A point has this or a pick.
    pub needs: Option<String>,
    pub line: Option<Line>,
    pub choices: Vec<Choice>,
    /// A picture the case draws, shown beside the question.
    pub picture: Option<Picture>,
}

/// A PNG of the case, and what it shows, in words that stand for it when it cannot be seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The file, from the case's folder.
    pub file: String,
    pub about: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub start: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub title: String,
    pub why: String,
    /// The agent's decision. A point has one, or none and `needs`.
    pub pick: bool,
    /// Whether the choice is saved with the line's value.
    pub takes_line: bool,
    /// How the choice previews: the dots of one group drawn as another's.
    pub show: Vec<(String, String)>,
}

/// One entry of `cases/<id>/decisions.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub at: String,
    pub point: String,
    pub via: Via,
    /// What the person said. Always there when the decision was made in the conversation.
    pub words: Option<String>,
    pub what: What,
}

/// Where a decision was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Screen,
    Chat,
}

impl Via {
    pub fn word(self) -> &'static str {
        match self {
            Via::Screen => "screen",
            Via::Chat => "chat",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// A choice, with the question and the choice as they read that day.
    Chose { choice: String, say: String, title: String, line: Option<f64> },
    /// The decision before it is taken back.
    Withdrew,
}

// ---- what one stage of a case hands to the next ----

/// One file of `cases/<id>/handoffs/`: what a stage handed over, and what it says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// The file, from the case's folder.
    pub file: String,
    /// The SHA-256 of the file as it stands.
    pub sha256: String,
    /// The stage's place in the case.
    pub number: u64,
    pub stage: String,
    pub rev: u64,
    pub by: String,
    pub made: String,
    /// The manifest of the revision before, by its SHA-256.
    pub supersedes: Option<String>,
    pub upstream: Vec<Upstream>,
    pub carries: Vec<Carried>,
    pub claims: Vec<Claim>,
    pub obligations: Vec<Obligation>,
}

impl Manifest {
    /// The folder beside the manifest, from the case's folder.
    pub fn folder(&self) -> &str {
        self.file.trim_end_matches(".json")
    }
}

/// A manifest that another one builds on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upstream {
    pub stage: String,
    pub rev: u64,
    pub sha256: String,
}

/// A file handed over: its path from the case's folder, and what it was then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// What a stage says of a hypothesis, and the files it rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub id: String,
    pub hypothesis: String,
    pub kind: ClaimKind,
    pub from: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimKind {
    Predicted,
    Measured,
    Decided,
    /// Made up for a demonstration.
    DemoFixture,
}

/// Something a stage owes or warns of, carried on until a file meets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    pub id: String,
    pub kind: String,
    pub opened_by: String,
    pub state: Owed,
    pub text_sha256: String,
    pub text: Option<String>,
    /// The file that met it, when it is met.
    pub met_by: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owed {
    Open,
    Carried,
    Met,
}
