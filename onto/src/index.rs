//! The books compiled into one read-only SQLite file, `.onto/index.sqlite`.
//!
//! The index holds the books as the files have them: sources with their hashes, lists and items
//! with the other names (`same_as`) each item is known by, records, uses and links, counts,
//! problems, and every text in full-text search with the trigram tokenizer, so that Korean is
//! found by any three letters of it.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use frame::markdown::{headings, in_fences};
use frame::problem::Problem;
use rusqlite::{Connection, OpenFlags, params};
use sha2::{Digest, Sha256};

use crate::books::{self, Books, Role};
use crate::counts::Counts;
use crate::declaration;
use crate::files;
use crate::path::leaves;

/// The schema's version, in `meta`.
pub const SCHEMA: &str = "2";
/// Where the index lies, from the root.
pub const PATH: &str = ".onto/index.sqlite";

const DDL: &str = "
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE source(path TEXT PRIMARY KEY, sha256 TEXT NOT NULL, bytes INTEGER NOT NULL, role TEXT NOT NULL);
CREATE TABLE list(name TEXT PRIMARY KEY, file TEXT, id_path TEXT, records TEXT);
CREATE TABLE item(list TEXT NOT NULL, id TEXT NOT NULL, ord INTEGER NOT NULL, under TEXT NOT NULL, body TEXT, PRIMARY KEY(list, id));
CREATE TABLE same_as(list TEXT NOT NULL, id TEXT NOT NULL, target TEXT NOT NULL, PRIMARY KEY(list, id, target));
CREATE TABLE record(path TEXT PRIMARY KEY, kind TEXT NOT NULL, id TEXT NOT NULL, folder TEXT NOT NULL, body TEXT NOT NULL);
CREATE TABLE use(id TEXT PRIMARY KEY, pattern TEXT NOT NULL, field_path TEXT NOT NULL, list TEXT NOT NULL, when_file TEXT, when_field TEXT, when_value TEXT);
CREATE TABLE link(record TEXT NOT NULL, field TEXT NOT NULL, use TEXT NOT NULL, value TEXT NOT NULL, list TEXT NOT NULL, on_list INTEGER NOT NULL);
CREATE TABLE count(name TEXT NOT NULL, split TEXT NOT NULL, n INTEGER NOT NULL, PRIMARY KEY(name, split));
CREATE TABLE problem(file TEXT NOT NULL, field TEXT NOT NULL, what TEXT NOT NULL);
CREATE VIRTUAL TABLE text USING fts5(path, heading, body, tokenize = 'trigram');
CREATE VIEW value AS SELECT r.path AS record, j.fullkey AS path, j.atom AS value
  FROM record AS r, json_tree(r.body) AS j WHERE j.type NOT IN ('object', 'array');
CREATE VIEW item_use AS SELECT l.list AS list, l.value AS id, l.use AS use, count(DISTINCT l.record) AS records
  FROM link AS l WHERE l.on_list = 1 GROUP BY l.list, l.value, l.use;
";

/// One file the index was built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub path: String,
    pub role: Role,
    /// Lower-case hex of the file's bytes.
    pub sha256: String,
    pub bytes: u64,
}

/// What an index holds, by number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Built {
    pub records: usize,
    pub items: usize,
    pub links: usize,
    pub texts: usize,
}

/// The files the books stand on, one role each, in path order. A file that cannot be read is left out.
pub fn sources(root: &Path, books: &Books) -> Vec<Source> {
    let mut roles: BTreeMap<String, Role> = BTreeMap::new();
    let mut add = |path: String, role: Role| {
        let slot = roles.entry(path).or_insert(role);
        *slot = (*slot).min(role);
    };
    add(declaration::FILE.to_string(), Role::Declaration);
    for (path, role) in &books.roles {
        add(path.clone(), *role);
    }
    for path in files::select(root, &books.decl.texts.include, &books.decl.texts.exclude) {
        add(path, Role::Text);
    }
    for path in files::select(root, &books.decl.documents.include, &books.decl.documents.exclude) {
        add(path, Role::Document);
    }
    roles
        .into_iter()
        .filter_map(|(path, role)| {
            let bytes = fs::read(root.join(&path)).ok()?;
            let sha256 = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            Some(Source { path, role, sha256, bytes: bytes.len() as u64 })
        })
        .collect()
}

/// The sections of a Markdown text: (heading, body). A heading is an ATX heading outside fences;
/// a body runs to the next heading, with blank lines trimmed at both ends. The text before the
/// first heading is a section with an empty heading, kept when it is not blank.
pub fn sections(markdown: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = markdown.lines().collect();
    let fenced = in_fences(&lines);
    let mut out: Vec<(String, Vec<&str>)> = vec![(String::new(), Vec::new())];
    for (line, in_code) in lines.iter().zip(fenced) {
        let heading = if in_code { None } else { headings(&[*line]).into_iter().next() };
        match heading {
            Some(text) => out.push((text, Vec::new())),
            None => out.last_mut().expect("one section at least").1.push(line),
        }
    }
    let mut result = Vec::new();
    for (i, (heading, mut body)) in out.into_iter().enumerate() {
        while body.first().is_some_and(|l| l.trim().is_empty()) {
            body.remove(0);
        }
        while body.last().is_some_and(|l| l.trim().is_empty()) {
            body.pop();
        }
        if i == 0 && body.is_empty() {
            continue;
        }
        result.push((heading, body.join("\n")));
    }
    result
}

/// The commit this program was built from, or `unknown`.
pub fn onto_id() -> String {
    option_env!("ONTO_COMMIT").unwrap_or("unknown").to_string()
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Declaration => "declaration",
        Role::List => "list",
        Role::Record => "record",
        Role::Text => "text",
        Role::Document => "document",
    }
}

fn json(value: &serde_json::Value) -> String {
    serde_json::to_string(value).expect("a value serializes")
}

/// Builds the index into a file beside `PATH` and renames it over `PATH`. A failure leaves no
/// temporary file behind.
pub fn build(root: &Path, books: &Books, counts: &Counts, problems: &[Problem]) -> Result<Built, String> {
    let dir = root.join(".onto");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let temp = dir.join(format!(".index.sqlite.onto-{}", std::process::id()));
    let _ = fs::remove_file(&temp);
    let result = fill(root, &temp, books, counts, problems).and_then(|built| {
        fs::rename(&temp, root.join(PATH)).map_err(|e| e.to_string())?;
        Ok(built)
    });
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn fill(root: &Path, temp: &Path, books: &Books, counts: &Counts, problems: &[Problem]) -> Result<Built, String> {
    let mut db = Connection::open(temp).map_err(|e| e.to_string())?;
    db.execute_batch(DDL).map_err(|e| e.to_string())?;
    let tx = db.transaction().map_err(|e| e.to_string())?;
    let e = |e: rusqlite::Error| e.to_string();

    let built_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let named = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let repository = root
        .canonicalize()
        .ok()
        .and_then(|p| named(&p))
        .or_else(|| std::path::absolute(root).ok().and_then(|p| named(&p)))
        .unwrap_or_default();
    for (key, value) in [("schema", SCHEMA.to_string()), ("onto", onto_id()), ("built", built_at.to_string()), ("repository", repository)] {
        tx.execute("INSERT INTO meta(key, value) VALUES (?1, ?2)", params![key, value]).map_err(e)?;
    }

    let srcs = sources(root, books);
    for s in &srcs {
        tx.execute(
            "INSERT INTO source(path, sha256, bytes, role) VALUES (?1, ?2, ?3, ?4)",
            params![s.path, s.sha256, s.bytes as i64, role_name(s.role)],
        )
        .map_err(e)?;
    }

    let mut items = 0;
    for list in &books.lists {
        tx.execute(
            "INSERT OR IGNORE INTO list(name, file, id_path, records) VALUES (?1, ?2, ?3, ?4)",
            params![list.name, list.file, list.id_path, list.kind],
        )
        .map_err(e)?;
        for item in &list.items {
            let body = item.body.as_ref().map(json);
            items += tx
                .execute(
                    "INSERT OR IGNORE INTO item(list, id, ord, under, body) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![list.name, item.id, item.ord as i64, item.under, body],
                )
                .map_err(e)?;
            for target in &item.same_as {
                tx.execute("INSERT OR IGNORE INTO same_as(list, id, target) VALUES (?1, ?2, ?3)", params![list.name, item.id, target])
                    .map_err(e)?;
            }
        }
    }

    for r in &books.records {
        tx.execute(
            "INSERT OR IGNORE INTO record(path, kind, id, folder, body) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![r.path, r.kind, r.id, r.folder, json(&r.body)],
        )
        .map_err(e)?;
    }

    for u in &books.decl.uses {
        let (file, field, value) = match &u.when {
            Some(w) => (w.file.clone(), Some(w.field.text().to_string()), Some(json(&w.equals))),
            None => (None, None, None),
        };
        tx.execute(
            "INSERT OR IGNORE INTO use(id, pattern, field_path, list, when_file, when_field, when_value) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![u.id(), u.files, u.field.text(), u.list, file, field, value],
        )
        .map_err(e)?;
    }

    let mut linked: HashSet<(&str, &str)> = HashSet::new();
    for l in &books.links {
        linked.insert((l.record.as_str(), l.pointer.as_str()));
        tx.execute(
            "INSERT INTO link(record, field, use, value, list, on_list) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![l.record, l.field, l.use_id, l.value, l.list, l.on_list as i64],
        )
        .map_err(e)?;
    }

    for row in &counts.rows {
        tx.execute("INSERT OR IGNORE INTO count(name, split, n) VALUES (?1, ?2, ?3)", params![row.declared, row.split, row.n as i64])
            .map_err(e)?;
    }
    for p in problems {
        tx.execute("INSERT INTO problem(file, field, what) VALUES (?1, ?2, ?3)", params![p.file, p.field, p.what]).map_err(e)?;
    }

    let mut texts = 0;
    for s in srcs.iter().filter(|s| s.role == Role::Text) {
        let Ok(markdown) = fs::read_to_string(root.join(&s.path)) else { continue };
        for (heading, body) in sections(&markdown) {
            tx.execute("INSERT INTO text(path, heading, body) VALUES (?1, ?2, ?3)", params![s.path, heading, body]).map_err(e)?;
            texts += 1;
        }
    }
    for r in &books.records {
        for (field, pointer, text) in leaves(&r.body) {
            if linked.contains(&(r.path.as_str(), pointer.as_str())) {
                continue;
            }
            tx.execute("INSERT INTO text(path, heading, body) VALUES (?1, ?2, ?3)", params![r.path, field, text]).map_err(e)?;
            texts += 1;
        }
    }

    tx.commit().map_err(e)?;
    db.close().map_err(|(_, err)| err.to_string())?;
    Ok(Built { records: books.records.len(), items, links: books.links.len(), texts })
}

/// Whether an index still matches the files it was built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Staleness {
    UpToDate,
    /// What moved, one line each: added, removed and changed files in path order, then the schema
    /// and the `onto` lines. The closing "stale, run onto index" is the command's.
    Stale(Vec<String>),
    /// No file at `PATH`, or one that is no index.
    NoIndex,
    /// The declaration does not read.
    Unreadable,
}

/// What an index holds that `staleness` compares: path to sha256, the schema and the onto.
struct Stored {
    held: BTreeMap<String, String>,
    schema: Option<String>,
    onto: Option<String>,
}

/// The index's sources and the two meta values it was built with, or `None` when the file is no index.
fn stored(root: &Path) -> Option<Stored> {
    let db = Connection::open_with_flags(root.join(PATH), OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let mut stmt = db.prepare("SELECT path, sha256 FROM source").ok()?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))).ok()?;
    let mut held = BTreeMap::new();
    for row in rows {
        let (path, sha) = row.ok()?;
        held.insert(path, sha);
    }
    drop(stmt);
    let meta = |key: &str| -> Option<String> {
        let mut stmt = db.prepare("SELECT value FROM meta WHERE key = ?1").ok()?;
        stmt.query_row([key], |row| row.get::<_, String>(0)).ok()
    };
    let (schema, onto) = (meta("schema"), meta("onto"));
    Some(Stored { held, schema, onto })
}

/// Compares the index at `PATH` with the files the declaration reaches now. Writes nothing.
pub fn staleness(root: &Path) -> Staleness {
    let Ok(decl) = declaration::read(root) else { return Staleness::Unreadable };
    if !root.join(PATH).exists() {
        return Staleness::NoIndex;
    }
    let Some(Stored { held, schema, onto }) = stored(root) else { return Staleness::NoIndex };
    let books = books::read(root, decl);
    let now: BTreeMap<String, String> = sources(root, &books).into_iter().map(|s| (s.path, s.sha256)).collect();
    let mut lines: Vec<String> = Vec::new();
    lines.extend(now.keys().filter(|p| !held.contains_key(*p)).map(|p| format!("added: {p}")));
    lines.extend(held.keys().filter(|p| !now.contains_key(*p)).map(|p| format!("removed: {p}")));
    lines.extend(now.iter().filter(|(p, sha)| held.get(*p).is_some_and(|h| h != *sha)).map(|(p, _)| format!("changed: {p}")));
    let schema = schema.unwrap_or_default();
    if schema != SCHEMA {
        lines.push(format!("built by schema {schema}, this onto writes schema {SCHEMA}"));
    }
    let onto = onto.unwrap_or_default();
    if onto != onto_id() {
        lines.push(format!("built by onto {onto}, this is onto {}", onto_id()));
    }
    if lines.is_empty() { Staleness::UpToDate } else { Staleness::Stale(lines) }
}
