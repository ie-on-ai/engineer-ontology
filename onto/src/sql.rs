//! `onto sql`: one read-only statement on the index, and on other repositories' indexes attached by name.

use std::path::{Path, PathBuf};

use rusqlite::types::ValueRef;
use rusqlite::{Connection, Error, OpenFlags};
use serde_json::{Map, Number, Value};

use crate::declaration;
use crate::index::{self, Staleness, staleness};

/// What the command line asks.
pub struct Ask {
    pub query: String,
    pub json: bool,
    /// Run on a stale index too, after saying so.
    pub stale_ok: bool,
    /// `--with NAME=ROOT`, in the order given.
    pub with: Vec<(String, PathBuf)>,
}

/// What a run gives: the rows as printed, and the notice for standard error (the stale lines of
/// an index that `--stale-ok` let through; empty otherwise).
pub struct Answer {
    pub rows: String,
    pub notice: String,
}

/// Runs the statement. `Ok` is the rows as printed on standard output; `Err` is the message for
/// standard error, exit 1. The notice that `--stale-ok` leaves is dropped here: `answer` keeps it.
pub fn run(root: &Path, ask: &Ask) -> Result<String, String> {
    answer(root, ask).map(|a| a.rows)
}

/// As `run`, with the notice for standard error beside the rows.
pub fn answer(root: &Path, ask: &Ask) -> Result<Answer, String> {
    for (name, with_root) in &ask.with {
        if !valid_name(name) {
            return Err(format!("onto: --with {name}={}: NAME is a letter or _, then letters, digits or _", with_root.display()));
        }
        if !with_root.join(declaration::FILE).is_file() {
            return Err(format!("onto: --with {name}: no {} in {}", declaration::FILE, with_root.display()));
        }
    }
    let mut refusal = Vec::new();
    let mut notice = String::new();
    let mut judge = |root: &Path, prefix: &str| -> Result<(), String> {
        match staleness(root) {
            Staleness::UpToDate => {}
            Staleness::Stale(lines) => {
                let text: String =
                    lines.iter().map(String::as_str).chain(["stale, run onto index"]).map(|l| format!("{prefix}{l}\n")).collect();
                if ask.stale_ok {
                    notice.push_str(&text);
                } else {
                    refusal.push(text);
                }
            }
            Staleness::NoIndex => return Err(format!("{prefix}no index, run onto index")),
            Staleness::Unreadable => return Err(format!("{prefix}ontology.json does not read, run onto check")),
        }
        Ok(())
    };
    judge(root, "")?;
    for (_, with_root) in &ask.with {
        judge(with_root, &format!("{}: ", with_root.display()))?;
    }
    if !refusal.is_empty() {
        return Err(refusal.concat().trim_end().to_string());
    }
    let rows = query(root, ask)?;
    Ok(Answer { rows, notice })
}

/// `[A-Za-z_][A-Za-z0-9_]*`, and not a name SQLite keeps for itself.
fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let start = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    start && chars.all(|c| c.is_ascii_alphanumeric() || c == '_') && !["main", "temp"].contains(&name.to_ascii_lowercase().as_str())
}

/// The `file:` URI of a repository's index, read-only, with `%`, `?` and `#` of the path encoded.
fn uri_of(root: &Path) -> String {
    let path = std::path::absolute(root.join(index::PATH)).unwrap_or_else(|_| root.join(index::PATH));
    let text = path.to_string_lossy().replace('%', "%25").replace('?', "%3f").replace('#', "%23");
    format!("file:{text}?mode=ro")
}

fn sql_error(e: Error) -> String {
    match e {
        Error::MultipleStatement => "onto: one statement at a time".to_string(),
        other => format!("onto: sql: {other}"),
    }
}

fn query(root: &Path, ask: &Ask) -> Result<String, String> {
    if ask.query.chars().all(|c| c.is_whitespace() || c == ';') {
        return Err("onto: no statement".to_string());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
    let db = Connection::open_with_flags(uri_of(root), flags).map_err(sql_error)?;
    for (name, with_root) in &ask.with {
        // NAME was checked as a plain name before it comes here.
        db.execute(&format!("ATTACH DATABASE ?1 AS {name}"), [uri_of(with_root)]).map_err(sql_error)?;
    }
    let mut stmt = db.prepare(&ask.query).map_err(sql_error)?;
    // A read-only file does not stop everything that writes (`VACUUM INTO` makes a new file), so
    // only a statement that reads and returns rows is run.
    if !stmt.readonly() || stmt.column_count() == 0 {
        return Err("onto: sql: only a statement that reads is run".to_string());
    }
    let columns: Vec<String> = stmt.column_names().map(String::from).collect();
    if ask.json
        && let Some(i) = (1..columns.len()).find(|&i| columns[..i].contains(&columns[i]))
    {
        return Err(format!("onto: sql: the column {} is named twice, rename one with AS", columns[i]));
    }
    let mut rows = stmt.query([]).map_err(sql_error)?;
    let mut table: Vec<Vec<Cell>> = Vec::new();
    while let Some(row) = rows.next().map_err(sql_error)? {
        table.push((0..columns.len()).map(|i| row.get_ref(i).map(Cell::from).map_err(sql_error)).collect::<Result<_, _>>()?);
    }
    Ok(if ask.json { as_json(&columns, &table) } else { as_text(&columns, &table) })
}

/// One value of a row.
enum Cell {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl From<ValueRef<'_>> for Cell {
    fn from(v: ValueRef<'_>) -> Self {
        match v {
            ValueRef::Null => Cell::Null,
            ValueRef::Integer(n) => Cell::Integer(n),
            ValueRef::Real(x) => Cell::Real(x),
            ValueRef::Text(t) => Cell::Text(String::from_utf8_lossy(t).into_owned()),
            ValueRef::Blob(b) => Cell::Blob(b.to_vec()),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn as_text(columns: &[String], table: &[Vec<Cell>]) -> String {
    let escape = |s: &str| s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r");
    let mut out = columns.iter().map(|c| escape(c)).collect::<Vec<_>>().join("\t") + "\n";
    for row in table {
        let cells: Vec<String> = row
            .iter()
            .map(|cell| match cell {
                Cell::Null => String::new(),
                Cell::Integer(n) => n.to_string(),
                Cell::Real(x) => x.to_string(),
                Cell::Text(t) => escape(t),
                Cell::Blob(b) => hex(b),
            })
            .collect();
        out.push_str(&cells.join("\t"));
        out.push('\n');
    }
    out
}

fn as_json(columns: &[String], table: &[Vec<Cell>]) -> String {
    let rows: Vec<Value> = table
        .iter()
        .map(|row| {
            let mut object = Map::new();
            for (name, cell) in columns.iter().zip(row) {
                let value = match cell {
                    Cell::Null => Value::Null,
                    Cell::Integer(n) => Value::from(*n),
                    Cell::Real(x) => Number::from_f64(*x).map_or(Value::Null, Value::Number),
                    Cell::Text(t) => Value::String(t.clone()),
                    Cell::Blob(b) => Value::String(hex(b)),
                };
                object.insert(name.clone(), value);
            }
            Value::Object(object)
        })
        .collect();
    serde_json::to_string_pretty(&rows).unwrap_or_default() + "\n"
}
