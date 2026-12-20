//! `ea mcp`: a Model Context Protocol server on standard input and output, and the configuration
//! that AI tools need to start it.
//!
//! The protocol is JSON-RPC 2.0, one message a line, and it owns standard output: every line
//! written there is a message. The tools run in this process, each with a voice of its own whose
//! answer and lines beside it are kept in buffers and given back as the tool's result, so nothing
//! a command says reaches standard output. Every tool only reads, unless the server is started
//! with `--decide`: then two more save what a person decided to a case's `decisions.json`, and a
//! third keeps, in memory alone, what the page of a desk has not saved yet.
//!
//! The server needs no repository. The tools that read books take a root: the call's `root`,
//! else the one the server found as `ea` finds it (`--root`, `EA_ROOT`, or the nearest root above
//! where it started). Without one they answer with an error and the server goes on. The guides
//! are Markdown files read from a folder of guides: `--guides`, else `EA_GUIDES_DIR`, then the
//! repository and the folder of the program.

use crate::decide::Asked;
use crate::listing::{self, Filter, Form};
use crate::model::{Status, Verdict, Via};
use crate::voice::Voice;
use crate::{like, root};
use clap::ValueEnum;
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The AI tools whose configuration `--print-config` prints.
#[derive(Clone, Copy, ValueEnum)]
pub enum Harness {
    /// Claude Code, Codex and Antigravity, each under its name.
    All,
    /// The `claude mcp add` command line and a project's `.mcp.json`.
    ClaudeCode,
    /// The `[mcp_servers.ea]` table of `~/.codex/config.toml`.
    Codex,
    /// The `mcpServers` entry of Antigravity's MCP configuration.
    Antigravity,
    /// The `mcpServers` JSON alone.
    Json,
}

/// The versions of the protocol this server speaks, the newest first.
const PROTOCOL_VERSIONS: [&str; 2] = ["2025-03-26", "2024-11-05"];

/// Where a guide is found as a resource: this, then its id.
const GUIDE_URI: &str = "ontology://guide/";

/// Where the page of a desk is found as a resource, and the name under which a result carries
/// the page's data. Both are for a host that shows MCP Apps; others pass over them.
const DESK_URI: &str = "ui://ea/desk";
const DESK_DATA: &str = "ea/desk";
const DESK_PAGE: &str = include_str!("../desk/desk.html");

const PREFLIGHT: &str = "equipment-preflight";

/// `ea mcp`: the configuration, or the server.
pub fn run(root: Option<PathBuf>, guides: Option<PathBuf>, print_config: Option<Harness>, decide: bool) -> ExitCode {
    match print_config {
        Some(harness) => print_config_for(harness, root, guides, decide),
        None => serve(root, guides, decide),
    }
}

// ---------------------------------------------------------------------------------------------
// The configuration

/// Prints what an AI tool needs to start this server: this program, and `mcp` with the root and
/// the guides given, each as an absolute path so that the tool may start it from anywhere.
fn print_config_for(harness: Harness, root: Option<PathBuf>, guides: Option<PathBuf>, decide: bool) -> ExitCode {
    let program =
        std::env::current_exe().map(|exe| exe.canonicalize().unwrap_or(exe).display().to_string()).unwrap_or_else(|_| "ea".to_string());
    let mut args = vec!["mcp".to_string()];
    for (option, given, fits, what) in
        [("--root", root, root::is_root as fn(&Path) -> bool, "not a repository root"), ("--guides", guides, Path::is_dir, "not a folder")]
    {
        let Some(dir) = given else { continue };
        if !fits(&dir) {
            eprintln!("ea: {option}: {}: {what}", dir.display());
            return ExitCode::from(2);
        }
        args.extend([option.to_string(), absolute(&dir).display().to_string()]);
    }
    if decide {
        args.push("--decide".to_string());
    }
    let server = json!({"command": program, "args": args});
    let servers = serde_json::to_string_pretty(&json!({"mcpServers": {"ea": server}})).unwrap_or_default() + "\n";
    let shell: Vec<String> = std::iter::once(program.as_str()).chain(args.iter().map(String::as_str)).map(shell_word).collect();
    let claude = format!(
        "Claude Code: add the server with\n\n    claude mcp add ea -- {}\n\nor give a project this .mcp.json:\n\n{servers}",
        shell.join(" ")
    );
    let args_toml: Vec<String> = args.iter().map(|arg| json!(arg).to_string()).collect();
    let codex = format!(
        "Codex: add this to ~/.codex/config.toml:\n\n[mcp_servers.ea]\ncommand = {}\nargs = [{}]\n",
        json!(program),
        args_toml.join(", ")
    );
    let antigravity = format!("Antigravity: add this to the mcpServers of its MCP configuration (mcp_config.json):\n\n{servers}");
    crate::say(&match harness {
        Harness::All => [claude, codex, antigravity].join("\n"),
        Harness::ClaudeCode => claude,
        Harness::Codex => codex,
        Harness::Antigravity => antigravity,
        Harness::Json => servers,
    });
    ExitCode::SUCCESS
}

fn absolute(dir: &Path) -> PathBuf {
    dir.canonicalize().or_else(|_| std::path::absolute(dir)).unwrap_or_else(|_| dir.to_path_buf())
}

/// A word for a POSIX shell: as it is when nothing in it is special, else in single quotes.
fn shell_word(word: &str) -> String {
    let plain = !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+=:,@%".contains(c));
    if plain { word.to_string() } else { format!("'{}'", word.replace('\'', "'\\''")) }
}

// ---------------------------------------------------------------------------------------------
// The server

struct Server {
    /// The root of the tools that read books when a call names none, or why there is none.
    root: Result<PathBuf, String>,
    /// The folder of guides named by `--guides` or `EA_GUIDES_DIR`.
    guides: Option<PathBuf>,
    /// Whether decisions may be saved.
    decide: bool,
    /// What the page of a desk has not saved yet, by its case; under "", what its list holds.
    /// It is gone when the server stops.
    held: RefCell<BTreeMap<String, Value>>,
    /// The language a person chose on the page, for the pages opened after it.
    lang: RefCell<Option<String>>,
}

/// A JSON-RPC error: its code and its message.
struct Fault {
    code: i64,
    message: String,
}

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const INTERNAL_ERROR: i64 = -32603;

fn fault(code: i64, message: impl Into<String>) -> Fault {
    Fault { code, message: message.into() }
}

fn invalid(message: impl Into<String>) -> Fault {
    fault(INVALID_PARAMS, message)
}

/// Reads one message a line until the input ends, and writes each answer as a line of its own.
/// A root or a folder of guides named by hand that is not one is said on standard error once,
/// and the server starts all the same.
fn serve(root: Option<PathBuf>, guides: Option<PathBuf>, decide: bool) -> ExitCode {
    let by_hand = root.is_some() || std::env::var_os("EA_ROOT").is_some_and(|v| !v.is_empty());
    let root = crate::the_root(root).map_err(|what| format!("{what}; give the tool a \"root\", or start the server with --root"));
    if let (true, Err(what)) = (by_hand, &root) {
        eprintln!("ea: mcp: {what}");
    }
    let guides = guides.or_else(|| std::env::var_os("EA_GUIDES_DIR").filter(|v| !v.is_empty()).map(PathBuf::from));
    if let Some(dir) = guides.as_ref().filter(|dir| !dir.is_dir()) {
        eprintln!("ea: mcp: guides: {}: not a folder", dir.display());
    }
    let server = Server { root, guides, decide, held: RefCell::default(), lang: RefCell::default() };

    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        match input.read_until(b'\n', &mut line) {
            Ok(0) => return ExitCode::SUCCESS,
            Ok(_) => {}
            Err(e) => {
                eprintln!("ea: mcp: the input cannot be read ({e})");
                return ExitCode::from(1);
            }
        }
        let answer = match std::str::from_utf8(&line) {
            Ok(text) if text.trim().is_empty() => continue,
            Ok(text) => server.answer_line(text.trim()),
            Err(_) => Some(error(Value::Null, fault(PARSE_ERROR, "the line is not UTF-8"))),
        };
        if let Some(answer) = answer
            && writeln!(output, "{answer}").and_then(|()| output.flush()).is_err()
        {
            // The client has gone away.
            return ExitCode::SUCCESS;
        }
    }
}

fn error(id: Value, fault: Fault) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": fault.code, "message": fault.message}})
}

impl Server {
    /// The answer to a line: to a message, or to a batch of them. Notifications get none.
    fn answer_line(&self, text: &str) -> Option<Value> {
        let message: Value = match serde_json::from_str(text) {
            Ok(message) => message,
            Err(e) => return Some(error(Value::Null, fault(PARSE_ERROR, format!("not JSON: {e}")))),
        };
        match message {
            Value::Array(batch) if batch.is_empty() => Some(error(Value::Null, fault(INVALID_REQUEST, "an empty batch"))),
            Value::Array(batch) => {
                let answers: Vec<Value> = batch.into_iter().filter_map(|message| self.answer(message)).collect();
                (!answers.is_empty()).then_some(Value::Array(answers))
            }
            message => self.answer(message),
        }
    }

    /// The answer to one message. A notification, and an answer from the client, get none.
    fn answer(&self, message: Value) -> Option<Value> {
        let Value::Object(message) = message else {
            return Some(error(Value::Null, fault(INVALID_REQUEST, "a message is a JSON object")));
        };
        let id = match message.get("id") {
            None => None,
            Some(id @ (Value::String(_) | Value::Number(_))) => Some(id.clone()),
            Some(_) => return Some(error(Value::Null, fault(INVALID_REQUEST, "an id is a string or a number"))),
        };
        let refuse = |what: &str| Some(error(id.clone().unwrap_or(Value::Null), fault(INVALID_REQUEST, what)));
        if message.get("jsonrpc") != Some(&json!("2.0")) {
            return refuse("\"jsonrpc\" must be \"2.0\"");
        }
        let method = match message.get("method") {
            Some(Value::String(method)) => method.as_str(),
            Some(_) => return refuse("\"method\" is a string"),
            // An answer to a request of the server's: it sends none, so there is nothing to do.
            None if id.is_some() && (message.contains_key("result") || message.contains_key("error")) => return None,
            None => return refuse("a request has a \"method\""),
        };
        let params = match message.get("params") {
            None => Value::Object(Map::new()),
            Some(params @ (Value::Object(_) | Value::Array(_))) => params.clone(),
            Some(_) => return refuse("\"params\" is an object"),
        };
        // A notification asks for no answer: initialized and cancelled need nothing done.
        let id = id?;
        Some(match self.call(method, &params) {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err(fault) => error(id, fault),
        })
    }

    fn call(&self, method: &str, params: &Value) -> Result<Value, Fault> {
        match method {
            "initialize" => Ok(initialize(object(params)?, self.decide)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": self.tools().map(Tool::listed).collect::<Vec<Value>>()})),
            "tools/call" => self.call_tool(object(params)?),
            "resources/list" => Ok(json!({"resources": self.guides().iter().map(Guide::resource).collect::<Vec<Value>>()})),
            "resources/templates/list" => Ok(json!({"resourceTemplates": []})),
            "resources/read" => self.read_resource(object(params)?),
            "prompts/list" => Ok(json!({"prompts": [preflight_listed()]})),
            "prompts/get" => preflight(object(params)?),
            _ => Err(fault(METHOD_NOT_FOUND, format!("no method {method:?}"))),
        }
    }
}

fn object(params: &Value) -> Result<&Map<String, Value>, Fault> {
    params.as_object().ok_or_else(|| invalid("params must be an object"))
}

fn initialize(params: &Map<String, Value>, decide: bool) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked.filter(|asked| PROTOCOL_VERSIONS.contains(asked)).unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": {"tools": {}, "resources": {}, "prompts": {}},
        "serverInfo": {"name": "ea", "version": env!("CARGO_PKG_VERSION")},
        "instructions": if decide { INSTRUCTIONS.replace(ONLY_READS, TWO_WRITE) } else { INSTRUCTIONS.to_string() },
    })
}

/// What the instructions say of writing, without `--decide` and with it.
const ONLY_READS: &str = "Every tool only reads; none changes a file.";
const TWO_WRITE: &str = "ea_decide writes what the person has just decided in this conversation to the decisions.json \
of a closed case, and the page that ea_desk opens writes there what they save on it; every other tool only reads.";

const INSTRUCTIONS: &str = "ea reads the books of an equipment-analysis repository: its cases, dataset records, name \
lists and rules. When the person asks what needs them (\"what needs me?\", \"what do I need to do today?\"), call ea_desk \
with no case: it shows them what only they can answer on the closed cases, what the agents decided there, which they \
may overrule, and what they decided themselves. Every tool only reads; none changes a file. Before a new case: ea_check (do the books agree?), then \
ea_like (the closed cases like it), ea_methods (the methods its data allows, and who used them), ea_lessons and \
ea_hypotheses (what closed cases learned and tested). ea_show gives one case in full, ea_coverage what has been done. \
The tools that read books take an optional \"root\", the repository's folder; without it the server's own root is \
used. The guides need no repository: ea_list_guides and ea_read_guide, or the resources at ontology://guide/<id>. \
The prompt equipment-preflight walks through all of this before a case starts.";

// ---------------------------------------------------------------------------------------------
// The tools

/// What an argument holds.
#[derive(Clone, Copy)]
enum Kind {
    Text,
    Flag,
    /// Strings: a list, or one string alone.
    Texts,
    /// A question, 1 to 5.
    Question,
    Verdict,
    Status,
    Limit,
    Number,
    /// A whole number, 0 or more.
    Count,
    /// What the page saves: a list of `ANSWER`.
    Answers,
    /// What the agent saves: a list of `DECISION`.
    Decisions,
    /// An object of at most `HELD_MAX` bytes.
    Held,
}

/// The fields of one answer on the page and of one decision made in the conversation, and those
/// that each must have. The page names a question and an answer as they read on the desk, since
/// a person may be shown the call before it is made.
const ANSWER: (&[Param], &[&str]) = (
    &[
        ("question", Kind::Text, "The question, as it reads on the desk."),
        ("answer", Kind::Text, "The answer chosen, as it reads on the desk."),
        ("line", Kind::Number, "Where the line was put, for an answer that takes one."),
        ("withdraw", Kind::Flag, "True to take the decision back, in place of an answer."),
    ],
    &["question"],
);
const DECISION: (&[Param], &[&str]) = (
    &[
        ("point", Kind::Text, "The point: its id, as ea_desk gives it."),
        ("choice", Kind::Text, "The choice: its id, as ea_desk gives it."),
        ("line", Kind::Number, "Where the person put the line, for a choice that takes one. A share is a fraction: 0.4 for 40%."),
        ("withdraw", Kind::Flag, "True to take the decision back, in place of a choice."),
        ("words", Kind::Text, "What the person said, in their own words and their own language."),
    ],
    &["point", "words"],
);

const HELD_MAX: usize = 16 * 1024;

/// The schema of an object with these fields and no others.
fn object_schema<'a>(fields: impl Iterator<Item = &'a Param>, required: &[&str]) -> Value {
    let properties: Map<String, Value> = fields.map(|(name, kind, about)| (name.to_string(), kind.schema(about))).collect();
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
}

impl Kind {
    /// The fields of one entry, for a kind that is a list of them.
    fn entry(self) -> Option<(&'static [Param], &'static [&'static str])> {
        match self {
            Kind::Answers => Some(ANSWER),
            Kind::Decisions => Some(DECISION),
            _ => None,
        }
    }

    /// What a value must be, in words.
    fn in_words(self) -> String {
        match self {
            Kind::Text => "a string".to_string(),
            Kind::Flag => "true or false".to_string(),
            Kind::Texts => "a string or a list of strings".to_string(),
            Kind::Question => "a whole number from 1 to 5".to_string(),
            Kind::Number => "a number".to_string(),
            Kind::Count => "a whole number, 0 or more".to_string(),
            Kind::Held => format!("an object of at most {} KB", HELD_MAX / 1024),
            Kind::Answers | Kind::Decisions => {
                let (fields, required) = self.entry().unwrap_or_default();
                let names: Vec<&str> = fields.iter().map(|(name, ..)| *name).collect();
                format!("a list of objects with {} and no other field; needed in each: {}", names.join(", "), required.join(", "))
            }
            Kind::Verdict | Kind::Status | Kind::Limit => format!("one of {}", self.choices().unwrap_or_default().join(", ")),
        }
    }

    /// The words a choice may be.
    fn choices(self) -> Option<Vec<String>> {
        let words = |values: &[&str]| values.iter().map(|value| value.to_string()).collect();
        let named = |values: Vec<Option<clap::builder::PossibleValue>>| {
            values.into_iter().flatten().map(|value| value.get_name().to_string()).collect::<Vec<String>>()
        };
        match self {
            Kind::Verdict => Some(named(Verdict::value_variants().iter().map(ValueEnum::to_possible_value).collect())),
            Kind::Status => Some(named(Status::value_variants().iter().map(ValueEnum::to_possible_value).collect())),
            Kind::Limit => Some(words(&listing::LIMIT_KINDS)),
            _ => None,
        }
    }

    fn schema(self, about: &str) -> Value {
        let mut schema = match self {
            Kind::Text => json!({"type": "string"}),
            Kind::Flag => json!({"type": "boolean"}),
            Kind::Texts => json!({"type": "array", "items": {"type": "string"}}),
            Kind::Question => json!({"type": "integer", "minimum": 1, "maximum": 5}),
            Kind::Verdict | Kind::Status | Kind::Limit => json!({"type": "string", "enum": self.choices()}),
            Kind::Number => json!({"type": "number"}),
            Kind::Count => json!({"type": "integer", "minimum": 0}),
            Kind::Held => json!({"type": "object"}),
            Kind::Answers | Kind::Decisions => {
                let (fields, required) = self.entry().unwrap_or_default();
                json!({"type": "array", "items": object_schema(fields.iter(), required)})
            }
        };
        schema["description"] = json!(about);
        schema
    }

    /// Whether a value is one this kind holds.
    fn holds(self, value: &Value) -> bool {
        match self {
            Kind::Text => value.is_string(),
            Kind::Flag => value.is_boolean(),
            Kind::Texts => value.is_string() || value.as_array().is_some_and(|items| items.iter().all(Value::is_string)),
            Kind::Question => value.as_u64().is_some_and(|n| (1..=5).contains(&n)),
            Kind::Number => value.is_number(),
            Kind::Count => value.is_u64(),
            Kind::Held => value.is_object() && value.to_string().len() <= HELD_MAX,
            Kind::Answers | Kind::Decisions => {
                let (fields, required) = self.entry().unwrap_or_default();
                let holds = |entry: &Map<String, Value>| {
                    let fits = |(name, value): (&String, &Value)| {
                        fields.iter().any(|(field, kind, _)| field == name && (value.is_null() || kind.holds(value)))
                    };
                    entry.iter().all(fits) && required.iter().all(|name| entry.get(*name).is_some_and(|value| !value.is_null()))
                };
                value.as_array().is_some_and(|entries| entries.iter().all(|entry| entry.as_object().is_some_and(holds)))
            }
            Kind::Verdict | Kind::Status | Kind::Limit => {
                value.as_str().is_some_and(|word| self.choices().is_some_and(|choices| choices.iter().any(|choice| choice == word)))
            }
        }
    }
}

/// An argument of a tool: its name, what it holds, and what it is for.
type Param = (&'static str, Kind, &'static str);

struct Tool {
    name: &'static str,
    about: &'static str,
    params: &'static [Param],
    required: &'static [&'static str],
    /// Whether it reads books, and so takes a root.
    reads_books: bool,
    screen: Screen,
    /// Whether it writes a file.
    writes: bool,
}

/// What a tool has to do with the page of the desk, for a host that shows it.
enum Screen {
    None,
    /// The page is shown with the tool's result.
    OpensDesk,
    /// Only the page may call the tool, and the agent does not see it.
    PageOnly,
    /// Only the agent may call the tool.
    AgentOnly,
}

const ROOT: Param = ("root", Kind::Text, "The repository's root: a folder that holds cases/ and datasets/. Without it: the server's own.");

/// The filters that `ea lessons` and `ea hypotheses` share, and their forms.
const FILTER: [Param; 16] = [
    ("question", Kind::Question, "Answering this question, 1 to 5."),
    ("group", Kind::Text, "In this group of machine kinds: an id on lists/equipment.json."),
    ("machine", Kind::Text, "On this machine kind: an id on lists/equipment.json."),
    ("fails", Kind::Text, "With this failure: an id on lists/goes-wrong.json."),
    ("method", Kind::Text, "Using this method: an id on lists/methods.json."),
    ("part", Kind::Text, "Studying this part: an id on lists/parts.json."),
    ("hold_back", Kind::Text, "With a hold-back drawn this way: an id on lists/hold-back.json."),
    ("faults_from", Kind::Text, "With faults that came from here: an id on lists/faults-from.json."),
    ("tick", Kind::Text, "Reading a record that has this tick: an id on lists/data-shape.json."),
    ("limit_kind", Kind::Limit, "With a limit of this kind: the kind of an entry of context.limits in the case file."),
    ("kind", Kind::Text, "With a hypothesis of this kind: an id on lists/hypothesis-kinds.json."),
    ("verdict", Kind::Verdict, "With a hypothesis that ended in this verdict. With kind: one hypothesis that is both."),
    ("status", Kind::Status, "Cases with this status. Only done cases have lessons and hypotheses to list."),
    ("text", Kind::Text, "With these words: in a review line or a rule's id and title (lessons), in a statement (hypotheses)."),
    ("json", Kind::Flag, "The listing as JSON."),
    ("md", Kind::Flag, "The listing as a Markdown table."),
];

const TOOLS: [Tool; 10] = [
    Tool {
        name: "ea_check",
        about: "Check that the books agree with each other: one line per problem, or `books ok`. As `ea check`.",
        params: &[],
        required: &[],
        reads_books: true,
        screen: Screen::None,
        writes: false,
    },
    Tool {
        name: "ea_methods",
        about: "List the methods with the closed cases that used each. As `ea methods`.",
        params: &[
            ("for", Kind::Text, "Only the methods that the ticks of this record allow: the name of a file in datasets/."),
            ("not_yet", Kind::Flag, "Only the methods that no closed case has used."),
            ("json", Kind::Flag, "The methods as JSON."),
        ],
        required: &[],
        reads_books: true,
        screen: Screen::None,
        writes: false,
    },
    Tool {
        name: "ea_like",
        about: "Show the closed cases that are like a new one, the nearest first. Give at least one of machine, group, \
                fails, record and text. As `ea like`.",
        params: &[
            ("machine", Kind::Texts, "On these machine kinds, then in their groups: ids on lists/equipment.json."),
            ("group", Kind::Texts, "In these groups of machine kinds: ids on lists/equipment.json."),
            ("fails", Kind::Texts, "With these failures: ids on lists/goes-wrong.json."),
            ("record", Kind::Text, "With data like this record's: the name of a file in datasets/ whose shape is ticked."),
            ("text", Kind::Text, "By the dataset's own words: looked for in the lists and in the cases already tagged."),
            ("all", Kind::Flag, "Show every case: open the folded band, and list every case that shares a tick."),
        ],
        required: &[],
        reads_books: true,
        screen: Screen::None,
        writes: false,
    },
    Tool {
        name: "ea_lessons",
        about: "List the lessons of the closed cases: each review line, rule added and rule extended, with its case, its \
                machine kind and its methods. As `ea lessons`.",
        params: &FILTER,
        required: &[],
        reads_books: true,
        screen: Screen::None,
        writes: false,
    },
    Tool {
        name: "ea_hypotheses",
        about: "List the hypotheses of the closed cases, each with its kind, its verdict and its statement. As `ea hypotheses`.",
        params: &FILTER,
        required: &[],
        reads_books: true,
        screen: Screen::None,
        writes: false,
    },
    Tool {
        name: "ea_show",
        about: "Show one case in full: its tags, context, hypotheses with verdicts, findings and review notes. As `ea show`.",
        params: &[("case", Kind::Text, "The case: its folder's name under cases/, or a part of the name that no other case holds.")],
        required: &["case"],
        reads_books: true,
        screen: Screen::None,
        writes: false,
    },
    Tool {
        name: "ea_desk",
        about: "\"What needs me?\" \"What do I need to do today?\" Show the desk of a closed case: its chart and one to three \
                points, each with its choices. A point is decided by the person, or by the agent (its pick, which stands \
                until the person overrules it), or it is a question that only the person can answer. Without a case: every \
                point of every desk, under who decided it. Call it when the person asks what needs them, or wants to see, \
                overrule or decide a case. Say first how many points only they can answer, then how many the agent \
                decided; never put a decision of the agent to them as a question. The person sees no page \
                and no chart unless you know that you run inside T3 Code or Claude Desktop, which show them with this tool's \
                result. There, answer in a sentence or two and do not repeat the points. Anywhere else, as in a terminal, \
                never speak of a page above: give every point and its choices in words, and say that to see the chart, open \
                the case in T3 Code or Claude Desktop. `ea desk` on the command line prints this same text, with no chart.",
        params: &[(
            "case",
            Kind::Text,
            "The case: its folder's name under cases/, or a part of the name that no other case holds. Without it: every \
             point of every desk.",
        )],
        required: &[],
        reads_books: true,
        screen: Screen::OpensDesk,
        writes: false,
    },
    Tool {
        name: "ea_coverage",
        about: "Show what has been done, as four grids: cases by group and question, methods by use, hypotheses by kind \
                and verdict, and ticks by record. As `ea coverage`.",
        params: &[("json", Kind::Flag, "The four grids as JSON: every row and column, by ids, and the cases left out.")],
        required: &[],
        reads_books: true,
        screen: Screen::None,
        writes: false,
    },
    Tool {
        name: "ea_list_guides",
        about: "List the ontology guides: the skill, the docs and the rules, each with its id, \
                title and resource URI, as JSON. Needs no repository.",
        params: &[],
        required: &[],
        reads_books: false,
        screen: Screen::None,
        writes: false,
    },
    Tool {
        name: "ea_read_guide",
        about: "Read one ontology guide, as Markdown. Needs no repository.",
        params: &[("id", Kind::Text, "The guide: its id from ea_list_guides, such as docs/five-questions, or its ontology://guide/ URI.")],
        required: &["id"],
        reads_books: false,
        screen: Screen::None,
        writes: false,
    },
];

const SEEN: Param = (
    "seen",
    Kind::Count,
    "How many entries decisions.json had when the desk was read, as ea_desk gives it: a point decided since then is refused.",
);

/// The tools there are with `--decide`. They take no root: they write in the server's own alone.
const DECIDING: [Tool; 3] = [
    Tool {
        name: "save_answers",
        about: "Save the answers a person chose on the page of a case's desk. Only the page calls it, when Save is pressed.",
        params: &[
            ("case", Kind::Text, "The case."),
            ("answers", Kind::Answers, "The answers to save: all of them are saved, or none."),
            SEEN,
        ],
        required: &["case", "answers", "seen"],
        reads_books: false,
        screen: Screen::PageOnly,
        writes: true,
    },
    Tool {
        name: "ea_decide",
        about: "Save what the person has just decided about a closed case, with their own words. Call it only when the \
                person has said it in this conversation. Never decide for them, and never call it on your own judgement: \
                ask first. Where you work in the repository, commit the decisions.json it names afterwards, and that file alone.",
        params: &[
            ("case", Kind::Text, "The case: its folder's name under cases/, or a part of the name that no other case holds."),
            ("decisions", Kind::Decisions, "The decisions to save, one for each point: all of them are saved, or none."),
            SEEN,
        ],
        required: &["case", "decisions", "seen"],
        reads_books: false,
        screen: Screen::AgentOnly,
        writes: true,
    },
    Tool {
        name: "ea_hold",
        about: "Keep what the page of a desk has not saved yet, until the server stops. Only the page calls it. It writes no file.",
        params: &[
            ("case", Kind::Text, "The case. Without it: what the list of cases holds."),
            ("held", Kind::Held, "What to keep in place of what was kept before. An empty object keeps nothing."),
            ("lang", Kind::Text, "The language the person chose, for the pages opened after this one. Either held or this is needed."),
        ],
        required: &[],
        reads_books: false,
        screen: Screen::PageOnly,
        writes: false,
    },
];

impl Tool {
    fn params(&self) -> impl Iterator<Item = &Param> {
        self.params.iter().chain(self.reads_books.then_some(&ROOT))
    }

    fn listed(&self) -> Value {
        let mut listed = json!({
            "name": self.name,
            "description": self.about,
            "inputSchema": object_schema(self.params(), self.required),
            "annotations": {
                "readOnlyHint": !self.writes, "destructiveHint": false, "idempotentHint": !self.writes, "openWorldHint": false,
            },
        });
        match self.screen {
            Screen::None => {}
            Screen::OpensDesk => listed["_meta"] = json!({"ui": {"resourceUri": DESK_URI}}),
            Screen::PageOnly => listed["_meta"] = json!({"ui": {"visibility": ["app"]}}),
            Screen::AgentOnly => listed["_meta"] = json!({"ui": {"visibility": ["model"]}}),
        }
        listed
    }

    /// The arguments of a call, each of a kind this tool takes, with every one it requires. A
    /// null is taken as an argument not given.
    fn given<'a>(&self, arguments: &'a Map<String, Value>) -> Result<Given<'a>, Fault> {
        for (name, value) in arguments {
            let Some((_, kind, _)) = self.params().find(|(param, _, _)| param == name) else {
                return Err(invalid(format!("{}: no argument named {name:?}", self.name)));
            };
            if !value.is_null() && !kind.holds(value) {
                return Err(invalid(format!("{}: {name} must be {}", self.name, kind.in_words())));
            }
        }
        let given = Given(arguments);
        if let Some(missing) = self.required.iter().find(|name| given.0.get(**name).is_none_or(Value::is_null)) {
            return Err(invalid(format!("{}: {missing} is required", self.name)));
        }
        Ok(given)
    }
}

/// The arguments of a call, checked against the tool's.
struct Given<'a>(&'a Map<String, Value>);

impl Given<'_> {
    fn text(&self, name: &str) -> Option<String> {
        self.0.get(name).and_then(Value::as_str).map(String::from)
    }

    fn flag(&self, name: &str) -> bool {
        self.0.get(name).and_then(Value::as_bool).unwrap_or(false)
    }

    fn texts(&self, name: &str) -> Vec<String> {
        match self.0.get(name) {
            Some(Value::String(one)) => vec![one.clone()],
            Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).map(String::from).collect(),
            _ => Vec::new(),
        }
    }

    /// The decisions to save, with the names that this tool's entries give a point and a choice.
    fn asked(&self, list: &str, point: &str, choice: &str) -> Vec<Asked> {
        let entries = self.0.get(list).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object).map(Given);
        entries
            .map(|entry| Asked {
                point: entry.text(point).unwrap_or_default(),
                choice: entry.text(choice),
                line: entry.0.get("line").and_then(Value::as_f64),
                withdraw: entry.flag("withdraw"),
                words: entry.text("words"),
            })
            .collect()
    }

    fn filter(&self) -> Filter {
        let text = |name: &str| self.text(name);
        Filter {
            question: self.0.get("question").and_then(Value::as_u64).and_then(|n| u8::try_from(n).ok()),
            group: text("group"),
            machine: text("machine"),
            fails: text("fails"),
            method: text("method"),
            part: text("part"),
            hold_back: text("hold_back"),
            faults_from: text("faults_from"),
            tick: text("tick"),
            limit_kind: text("limit_kind"),
            kind: text("kind"),
            verdict: text("verdict").and_then(|word| Verdict::from_str(&word, false).ok()),
            status: text("status").and_then(|word| Status::from_str(&word, false).ok()),
            text: text("text"),
        }
    }

    fn form(&self) -> Form {
        if self.flag("json") {
            Form::Json
        } else if self.flag("md") {
            Form::Md
        } else {
            Form::Text
        }
    }
}

/// A tool's result: its text, and whether it is an error.
fn tool_result(text: String, is_error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": is_error})
}

impl Server {
    fn tools(&self) -> impl Iterator<Item = &'static Tool> {
        TOOLS.iter().chain(DECIDING.iter().filter(|_| self.decide))
    }

    fn call_tool(&self, params: &Map<String, Value>) -> Result<Value, Fault> {
        let name = params.get("name").and_then(Value::as_str).ok_or_else(|| invalid("tools/call needs the tool's \"name\""))?;
        let tool = self.tools().find(|tool| tool.name == name).ok_or_else(|| invalid(format!("no tool named {name:?}")))?;
        let empty = Map::new();
        let arguments = match params.get("arguments") {
            None | Some(Value::Null) => &empty,
            Some(Value::Object(arguments)) => arguments,
            Some(_) => return Err(invalid(format!("{name}: the arguments are an object"))),
        };
        let given = tool.given(arguments)?;
        match tool.name {
            "ea_list_guides" => {
                let listed: Vec<Value> =
                    self.guides().iter().map(|guide| json!({"id": guide.id, "title": guide.title, "uri": guide.uri()})).collect();
                Ok(tool_result(serde_json::to_string_pretty(&listed).unwrap_or_default() + "\n", false))
            }
            "ea_read_guide" => {
                let asked = given.text("id").unwrap_or_default();
                let guide = self.guide(asked.strip_prefix(GUIDE_URI).unwrap_or(&asked))?;
                Ok(match guide.read() {
                    Ok(text) => tool_result(text, false),
                    Err(what) => tool_result(format!("ea: {what}\n"), true),
                })
            }
            "save_answers" => Ok(self.save(&given, Via::Screen, &given.asked("answers", "question", "answer"))),
            "ea_decide" => Ok(self.save(&given, Via::Chat, &given.asked("decisions", "point", "choice"))),
            "ea_hold" => {
                let (case, held, lang) =
                    (given.text("case").unwrap_or_default(), given.0.get("held").and_then(Value::as_object), given.text("lang"));
                if held.is_none() && lang.is_none() {
                    return Err(invalid("ea_hold: held or lang is required"));
                }
                if lang.is_some() {
                    *self.lang.borrow_mut() = lang;
                }
                let mut all = self.held.borrow_mut();
                match held {
                    None => None,
                    Some(held) if held.is_empty() => all.remove(&case),
                    Some(held) => all.insert(case, json!(held)),
                };
                Ok(tool_result("held, not saved\n".to_string(), false))
            }
            _ => {
                if tool.name == "ea_like"
                    && ["machine", "group", "fails", "record", "text"].iter().all(|name| given.0.get(*name).is_none_or(Value::is_null))
                {
                    return Err(invalid("ea_like: give at least one of machine, group, fails, record and text"));
                }
                if given.flag("json") && given.flag("md") {
                    return Err(invalid(format!("{name}: json and md cannot both be asked for")));
                }
                Ok(self.read_books(tool, &given))
            }
        }
    }

    /// Runs a tool that reads books, on the call's root or the server's.
    fn read_books(&self, tool: &Tool, given: &Given) -> Value {
        let named = given.text("root");
        let root = match &named {
            Some(dir) if root::is_root(Path::new(dir)) => Ok(PathBuf::from(dir)),
            Some(dir) => Err(format!("root: {dir}: not a repository root ({})", crate::A_ROOT_HOLDS)),
            None => self.root.clone(),
        };
        // The books of another root can be seen here, and not saved to.
        let elsewhere = named.filter(|dir| self.root.as_ref().map_or(true, |own| absolute(own) != absolute(Path::new(dir))));
        self.run_on(root, |root, voice| {
            let data = run_tool(tool.name, given, root, voice)?;
            if self.decide && data.is_some() && elsewhere.is_some() {
                let own = match &self.root {
                    Ok(own) => format!("saves in {} alone", absolute(own).display()),
                    Err(_) => "has no books of its own to save in".to_string(),
                };
                voice.say(&format!(
                    "\nthese are the books at {}, and this server {own}: nothing on this desk can be decided here\n",
                    absolute(root).display()
                ));
            }
            Ok(data.map(|data| self.for_the_page(data, elsewhere)))
        })
    }

    /// Saves decisions in the server's own root. A save from the page lets go of what it held of the case.
    fn save(&self, given: &Given, via: Via, asked: &[Asked]) -> Value {
        let case = given.text("case").unwrap_or_default();
        let seen = given.0.get("seen").and_then(Value::as_u64).and_then(|seen| usize::try_from(seen).ok()).unwrap_or(usize::MAX);
        self.run_on(self.root.clone(), |root, voice| {
            let shown = crate::save_decisions(root, &case, via, seen, asked, voice)?;
            // The whole path: the agent may work in another copy of the books, and look there.
            let file = absolute(root).join(shown.data["file"].as_str().unwrap_or_default());
            voice.say(&format!("{}\nsaved in {}\n", shown.words, file.display()));
            // What was said in the conversation may be on one point alone: the page still holds the rest.
            if via == Via::Screen {
                self.held.borrow_mut().remove(shown.data["case"].as_str().unwrap_or_default());
            }
            Ok(Some(self.for_the_page(shown.data, None)))
        })
    }

    /// The data of a desk with what only the server knows: whether the page can save, what it
    /// has not saved yet, the whole path of the file it saves in, and the root when it is not the
    /// server's own.
    fn for_the_page(&self, mut data: Value, elsewhere: Option<String>) -> Value {
        if let (true, None, Ok(own)) = (self.decide, &elsewhere, &self.root) {
            data["can_save"] = json!(true);
            if let Some(file) = data["file"].as_str() {
                data["path"] = json!(absolute(own).join(file));
            }
            data["held"] = json!(self.held.borrow().get(data["case"].as_str().unwrap_or_default()));
        }
        data["root"] = json!(elsewhere);
        data["lang"] = json!(*self.lang.borrow());
        data
    }

    /// Runs a tool on a root, with a voice of its own. Its answer comes first in the result and
    /// the lines it said beside it after; it is an error when its command would have failed.
    /// What it gives back is for the page alone.
    fn run_on(&self, root: Result<PathBuf, String>, run: impl FnOnce(&Path, &mut Voice) -> Result<Option<Value>, ExitCode>) -> Value {
        let root = match root {
            Ok(root) => root,
            Err(what) => return tool_result(format!("ea: {what}\n"), true),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let ran = {
            let mut voice = Voice::new(&mut out, &mut err);
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&root, &mut voice)))
        };
        let mut text = String::from_utf8_lossy(&out).into_owned();
        text.push_str(&String::from_utf8_lossy(&err));
        match ran {
            Ok(Ok(Some(data))) => {
                let mut result = tool_result(text, false);
                // Never as `structuredContent`: a host may give that to the agent in place of the text.
                result["_meta"] = json!({DESK_DATA: data});
                result
            }
            Ok(result) => tool_result(text, result.is_err()),
            Err(_) => tool_result(text + "ea: the tool stopped on an error of its own\n", true),
        }
    }
}

/// A tool that reads books, run as its command line runs it. It speaks to the agent through the
/// voice; what it gives back is for the page alone.
fn run_tool(name: &str, given: &Given, root: &Path, voice: &mut Voice) -> Result<Option<Value>, ExitCode> {
    let ran = match name {
        "ea_check" => crate::check_the_books(root, voice),
        "ea_methods" => crate::list_the_methods(root, given.text("for").as_deref(), given.flag("not_yet"), given.flag("json"), voice),
        "ea_like" => {
            let asked = like::Ask {
                machines: given.texts("machine"),
                groups: given.texts("group"),
                fails: given.texts("fails"),
                record: None,
                all: given.flag("all"),
            };
            crate::show_what_is_like(root, asked, given.text("record").as_deref(), given.text("text").as_deref(), voice)
        }
        "ea_lessons" => crate::print_a_listing(root, (listing::of_done_cases_asked, listing::lessons), given.filter(), given.form(), voice),
        "ea_hypotheses" => {
            crate::print_a_listing(root, (listing::of_done_cases_asked, listing::hypotheses), given.filter(), given.form(), voice)
        }
        "ea_show" => crate::show_a_case(root, &given.text("case").unwrap_or_default(), voice),
        "ea_coverage" => crate::show_the_coverage(root, given.flag("json"), voice),
        "ea_desk" => {
            let shown = crate::the_desk(root, given.text("case").as_deref(), voice)?;
            voice.say(&shown.words);
            return Ok(Some(shown.data));
        }
        _ => unreachable!("{name} is not a tool that reads books"),
    };
    ran.map(|()| None)
}

// ---------------------------------------------------------------------------------------------
// The guides

/// A guide: its id, its title and the file it is read from.
struct Guide {
    id: String,
    title: String,
    path: PathBuf,
}

impl Guide {
    fn uri(&self) -> String {
        format!("{GUIDE_URI}{}", self.id)
    }

    fn resource(&self) -> Value {
        json!({"uri": self.uri(), "name": self.id, "title": self.title, "description": self.title, "mimeType": "text/markdown"})
    }

    fn read(&self) -> Result<String, String> {
        std::fs::read_to_string(&self.path).map_err(|e| format!("{}: cannot be read ({e})", self.id))
    }
}

impl Server {
    /// The folders guides are looked for in, the first first: the folder named by hand, the
    /// repository and its `workbench/`, and the program's folder, its `workbench/` and the folder
    /// above it.
    fn guide_folders(&self) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = self.guides.iter().cloned().collect();
        if let Ok(root) = &self.root {
            folders.extend([root.clone(), root.join("workbench")]);
        }
        let program = std::env::current_exe().ok().map(|exe| exe.canonicalize().unwrap_or(exe));
        if let Some(dir) = program.as_deref().and_then(Path::parent) {
            folders.extend([dir.to_path_buf(), dir.join("workbench")]);
            folders.extend(dir.parent().map(Path::to_path_buf));
        }
        folders
    }

    /// Every guide, by its id. An id found in two folders is read from the first.
    fn guides(&self) -> Vec<Guide> {
        let mut found: BTreeMap<String, Guide> = BTreeMap::new();
        for folder in self.guide_folders() {
            for guide in guides_in(&folder) {
                found.entry(guide.id.clone()).or_insert(guide);
            }
        }
        found.into_values().collect()
    }

    fn guide(&self, id: &str) -> Result<Guide, Fault> {
        self.guides().into_iter().find(|guide| guide.id == id).ok_or_else(|| invalid(format!("no guide {id:?}")))
    }

    fn read_resource(&self, params: &Map<String, Value>) -> Result<Value, Fault> {
        let uri = params.get("uri").and_then(Value::as_str).ok_or_else(|| invalid("resources/read needs a \"uri\""))?;
        if uri == DESK_URI {
            return Ok(json!({"contents": [{"uri": uri, "mimeType": "text/html;profile=mcp-app", "text": DESK_PAGE}]}));
        }
        let id = uri.strip_prefix(GUIDE_URI).ok_or_else(|| invalid(format!("no resource {uri:?}")))?;
        let guide = self.guide(id).map_err(|_| invalid(format!("no resource {uri:?}")))?;
        let text = guide.read().map_err(|what| fault(INTERNAL_ERROR, what))?;
        Ok(json!({"contents": [{"uri": uri, "mimeType": "text/markdown", "text": text}]}))
    }
}

/// The guides in one folder: `skills/equipment-analysis/SKILL.md`, and each
/// Markdown file of `docs/` and of `rules/`. A file is a guide only when it is a file and lies
/// inside the folder, links followed: a link that leads out of it is no guide.
fn guides_in(folder: &Path) -> Vec<Guide> {
    let Ok(base) = folder.canonicalize() else { return Vec::new() };
    let mut candidates = vec![("skill/equipment-analysis".to_string(), base.join("skills/equipment-analysis/SKILL.md"))];
    for part in ["docs", "rules"] {
        let Ok(entries) = std::fs::read_dir(base.join(part)) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()).filter(|stem| plain_name(stem)) else { continue };
            if path.extension().is_some_and(|extension| extension == "md") {
                candidates.push((format!("{part}/{stem}"), path));
            }
        }
    }
    candidates
        .into_iter()
        .filter_map(|(id, path)| {
            let real = path.canonicalize().ok().filter(|real| real.starts_with(&base) && real.is_file())?;
            let title = std::fs::read_to_string(&real).ok().and_then(|text| title_of(&text)).unwrap_or_else(|| id.clone());
            Some(Guide { id, title, path: real })
        })
        .collect()
}

/// A name that may stand in an id: letters, digits, `-`, `_` and `.`, and not hidden.
fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))
}

/// The first heading of the first level, outside front matter and code blocks.
fn title_of(text: &str) -> Option<String> {
    let mut lines = text.lines().peekable();
    if lines.peek().is_some_and(|line| line.trim_end() == "---") {
        lines.next();
        lines.by_ref().find(|line| line.trim_end() == "---");
    }
    let mut fenced = false;
    for line in lines {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
        } else if !fenced && let Some(title) = line.strip_prefix("# ") {
            let title = title.trim();
            if !title.is_empty() {
                return Some(title.to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// The prompt

fn preflight_listed() -> Value {
    json!({
        "name": PREFLIGHT,
        "description": "Before an equipment case starts: the five questions, the casebook and the rules, then ea_check, \
                        ea_like, ea_methods, ea_lessons and ea_hypotheses, and a plan that cites only what they gave.",
        "arguments": [
            {"name": "case", "description": "The case, when it has a folder under cases/ already.", "required": false},
            {"name": "question", "description": "What the case is to decide, in the asker's words.", "required": false},
        ],
    })
}

fn preflight(params: &Map<String, Value>) -> Result<Value, Fault> {
    let name = params.get("name").and_then(Value::as_str).ok_or_else(|| invalid("prompts/get needs the prompt's \"name\""))?;
    if name != PREFLIGHT {
        return Err(invalid(format!("no prompt named {name:?}")));
    }
    let mut given: BTreeMap<&str, &str> = BTreeMap::new();
    match params.get("arguments") {
        None | Some(Value::Null) => {}
        Some(Value::Object(arguments)) => {
            for (key, value) in arguments {
                if !["case", "question"].contains(&key.as_str()) {
                    return Err(invalid(format!("{PREFLIGHT}: no argument named {key:?}")));
                }
                let value = value.as_str().ok_or_else(|| invalid(format!("{PREFLIGHT}: {key} must be a string")))?;
                if !value.trim().is_empty() {
                    given.insert(key, value.trim());
                }
            }
        }
        Some(_) => return Err(invalid(format!("{PREFLIGHT}: the arguments are an object"))),
    }
    let case = given.get("case").map_or("none named yet: a new case".to_string(), |case| case.to_string());
    let question = given.get("question").map_or("not given: ask what the case is to decide".to_string(), |question| question.to_string());
    let show = if given.contains_key("case") { "\n   Call ea_show with this case first, and read it in full." } else { "" };
    let text = format!(
        "Run the preflight of an equipment case before any analysis. The ea tools it uses only read: none changes a file.

Case: {case}
Question: {question}

1. Guides. Call ea_list_guides, then read with ea_read_guide what is listed: the skill \
(skill/equipment-analysis), the five questions (docs/five-questions), the \
casebook (docs/casebook) and the rules (rules/...). Say which of the five questions this case answers.{show}
2. Books. Call ea_check. When it reports problems, say them first: a look-up over books that disagree can mislead.
3. Like cases. Call ea_like with the machine kind, its group, the failure, the record or the dataset's own words \
(text). Read the nearest closed cases with ea_show, and their entries in the casebook.
4. Methods. Call ea_methods, with \"for\" set to the record when its shape is ticked: the methods its data allows, \
and the closed cases that used each. \"not_yet\": true gives those that no case has used.
5. Lessons. Call ea_lessons for the review lines and the rules that closed cases left, narrowed to the machine kind \
or the method, and ea_hypotheses for what was tested before and how it ended.
6. Plan. Write, before any analysis: the question and which of the five questions it is; the like cases; the method \
and why; each hypothesis with the rule that will decide it; and the rules that apply. Cite only what the tools and \
the guides gave: never invent a case, a record, a count or a finding. Where they give nothing, say so.
"
    );
    Ok(json!({
        "description": "The preflight of an equipment case",
        "messages": [{"role": "user", "content": {"type": "text", "text": text}}],
    }))
}
