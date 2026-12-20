//! The books a declaration names: its lists, its records, and the links from records to lists,
//! with every problem found in them.
//!
//! Each JSON file is read once. A declared list's file is a list; any other file that a kind, a
//! use, a count or a condition names is a record's file. A list that is missing or does not read
//! is not usable: its uses wait, and give no problem and no link.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use frame::problem::{Note, Problem, not_on, sort_dedup};
use serde_json::Value;

use crate::declaration::{Declaration, KindId, ListSource, UseDecl, When};
use crate::files;
use crate::path::{FieldPath, Reached};

/// The books as the files have them.
#[derive(Debug)]
pub struct Books {
    pub decl: Declaration,
    /// In the declaration's order.
    pub lists: Vec<List>,
    /// Kind by kind, each kind in path order.
    pub records: Vec<Record>,
    /// Use by use, file by file, value by value.
    pub links: Vec<Link>,
    /// Every JSON file that read, by its path.
    pub json: BTreeMap<String, Value>,
    /// Every JSON file reached that exists: `List` or `Record`.
    pub roles: BTreeMap<String, Role>,
    /// Sorted, without repeats.
    pub problems: Vec<Problem>,
    /// A note for each `same_as` target that two items of one list share, list by list, then one
    /// for each use that reaches no value, in the declaration's order.
    pub notes: Vec<Note>,
    /// A list file is missing, or a file does not read.
    pub unread: bool,
}

/// A declared list and its items.
#[derive(Debug, Clone, PartialEq)]
pub struct List {
    pub name: String,
    /// The list's file, for a list from a file.
    pub file: Option<String>,
    /// The path to its ids, for a list from a file.
    pub id_path: Option<String>,
    /// The kind of record, for a list of records.
    pub kind: Option<String>,
    /// How a problem names the list: its file, or the kind's pattern.
    pub shown_as: String,
    pub items: Vec<Item>,
    /// False when the list's file is missing or does not read, or a file of its kind does not read.
    pub usable: bool,
}

/// One id on a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    /// From 0, in the order the ids were reached.
    pub ord: usize,
    /// The enclosing elements, by their `id` or `[n]`, joined by `/`; empty for a plain list.
    pub under: String,
    /// The object the id was read from, or the id itself; `None` for a list of records.
    pub body: Option<Value>,
    /// The entries of the object's `same_as` that are well formed, in the file's order, each
    /// once: other names for the same thing, as a URI or a `scheme:value`. Empty when the key is
    /// absent, and for a list of records.
    pub same_as: Vec<String>,
}

/// One file of a kind, that read and has an id.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub path: String,
    pub kind: String,
    pub id: String,
    /// The folder holding the file, from the root; empty at the root.
    pub folder: String,
    pub body: Value,
}

/// One value a use reached.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// The path of the file the value is in.
    pub record: String,
    pub field: String,
    pub pointer: String,
    /// The use's id: its files, a space, its field.
    pub use_id: String,
    /// A string as itself; any other value as its JSON text.
    pub value: String,
    pub list: String,
    pub on_list: bool,
}

/// What a file is to the books. A path has one role, the first of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Declaration,
    List,
    Record,
    Text,
    Document,
}

/// The note for the use at `index` when it reaches no value: a misspelt field or files pattern
/// would otherwise pass without a word. It is said only of a use whose list is usable and every
/// one of whose files read.
pub(crate) fn reaches_nothing(index: usize, u: &UseDecl) -> Note {
    Note::new(crate::declaration::FILE, format!("uses[{index}]"), format!("{} reaches no value", u.id()))
}

/// Whether the plain file `path` is reached from the root, by the rules of `files::matching`.
pub(crate) fn reached(root: &Path, path: &str) -> bool {
    files::matching(root, path).iter().any(|p| p == path)
}

/// The folder holding `path`, from the root; empty at the root.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The file `name` in the folder that holds `path`.
pub(crate) fn beside(path: &str, name: &str) -> String {
    match folder_of(path) {
        "" => name.to_string(),
        folder => format!("{folder}/{name}"),
    }
}

/// The file's JSON, or the problem that says why it cannot be had.
pub(crate) fn read_json(root: &Path, path: &str) -> Result<Value, Problem> {
    match fs::read_to_string(root.join(path)) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| Problem::new(path, "file", format!("not valid JSON ({e})"))),
        Err(e) => Err(Problem::new(path, "file", format!("cannot be read ({:?})", e.kind()))),
    }
}

/// `holds`, on the files that read.
pub(crate) fn holds_in(json: &BTreeMap<String, Value>, record: &str, when: &When) -> bool {
    let file = match &when.file {
        Some(name) => beside(record, name),
        None => record.to_string(),
    };
    let Some(value) = json.get(&file) else {
        return false;
    };
    let reach = when.field.reach(value);
    reach.found.len() == 1 && *reach.found[0].value == when.equals
}

/// Whether a condition holds for the file at `record`: its file (the record itself, or `when.file`
/// in the record's folder) read, and `when.field` reaches exactly one value, equal to `when.equals`.
/// It reports nothing.
pub fn holds(books: &Books, record: &str, when: &When) -> bool {
    holds_in(&books.json, record, when)
}

/// Each array a pointer steps through, from the top: the element it steps into, and its index.
fn arrays_on_the_way<'v>(top: &'v Value, pointer: &str) -> Vec<(&'v Value, usize)> {
    let mut out = Vec::new();
    let mut here = top;
    for part in pointer.split('/').skip(1) {
        here = match here {
            Value::Array(items) => {
                let Some((i, element)) = part.parse::<usize>().ok().and_then(|i| items.get(i).map(|v| (i, v))) else { break };
                out.push((element, i));
                element
            }
            Value::Object(map) => {
                let Some(inner) = map.get(&part.replace("~1", "/").replace("~0", "~")) else { break };
                inner
            }
            _ => break,
        };
    }
    out
}

/// Whether a path ends in `[]`, `[id]` or `*`: its last step is not a name.
fn ends_in_many(ids: &FieldPath) -> bool {
    ids.text().ends_with(']') || ids.text().ends_with('*')
}

/// The elements that enclose an item, by their `id` when that is a string and `[n]` otherwise,
/// joined by `/`: every array the path steps through before the item's own. The item's own
/// level is the path's last `[]`, `[id]` or `*`; when that is an array, it is the last array.
fn under(top: &Value, ids: &FieldPath, pointer: &str) -> String {
    let mut arrays = arrays_on_the_way(top, pointer);
    let text = ids.text();
    // Names hold no `]` and no `*`, so the later of the two marks the last step that is not a name
    // (`None`, no such step, sorts first).
    if text.rfind(']') > text.rfind('*') {
        arrays.pop();
    }
    arrays
        .iter()
        .map(|(element, i)| match element.get("id") {
            Some(Value::String(id)) => id.clone(),
            _ => format!("[{i}]"),
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The object the path's last name stepped from; for a path that ends in `[]`, `[id]` or `*`,
/// the id itself.
fn body(top: &Value, ids: &FieldPath, at: &Reached) -> Value {
    if ends_in_many(ids) {
        return at.value.clone();
    }
    let parent = at.pointer.rsplit_once('/').map_or("", |(p, _)| p);
    top.pointer(parent).cloned().unwrap_or(Value::Null)
}

/// Whether a `same_as` entry is an absolute `http://` or `https://` URI with something after the
/// scheme, or a `scheme:value` whose scheme is `[a-z][a-z0-9+.-]*` and whose value is not empty
/// (a `urn:` among them).
fn is_same_as(text: &str) -> bool {
    if let Some(rest) = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://")) {
        return !rest.is_empty();
    }
    let Some((scheme, value)) = text.split_once(':') else { return false };
    let mut chars = scheme.chars();
    !value.is_empty()
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '.' | '-'))
}

/// The field of the `same_as` beside the id at `id_field`: the id's last name replaced.
fn same_as_field(id_field: &str) -> String {
    match id_field.rsplit_once('.') {
        Some((parent, _)) => format!("{parent}.same_as"),
        None => "same_as".to_string(),
    }
}

/// The well-formed entries of an item's `same_as`, each once, and a problem for each that is not.
/// `field` is where the key is said.
fn same_as_of(file: &str, field: &str, body: &Value, problems: &mut Vec<Problem>) -> Vec<String> {
    let Some(value) = body.as_object().and_then(|object| object.get("same_as")) else { return Vec::new() };
    let Value::Array(entries) = value else {
        problems.push(Problem::new(file, field, "must be a list of strings"));
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let at = format!("{field}[{i}]");
        let what = match entry {
            Value::String(s) if s.trim().is_empty() => "is blank".to_string(),
            Value::String(s) if s.trim() != s => "has a space at the start or the end".to_string(),
            Value::String(s) if s.chars().any(char::is_whitespace) => "has a space inside".to_string(),
            Value::String(s) if !is_same_as(s) => format!("{s:?} is not a URI or a scheme:value"),
            Value::String(s) if out.contains(s) => format!("duplicate same_as entry {s:?}"),
            Value::String(s) => {
                out.push(s.clone());
                continue;
            }
            _ => "not a string".to_string(),
        };
        problems.push(Problem::new(file, at, what));
    }
    out
}

/// The items of a list from a file, and the problems of its ids and of their `same_as`. A
/// `same_as` target that an earlier item of the list has too is a note: two names on one list may
/// well stand for one broader thing elsewhere.
pub(crate) fn items_of_a_file(file: &str, ids: &FieldPath, top: &Value, problems: &mut Vec<Problem>, notes: &mut Vec<Note>) -> Vec<Item> {
    let reach = ids.reach(top);
    for fault in &reach.faults {
        problems.push(Problem::new(file, &fault.field, fault.what));
    }
    if reach.found.is_empty() && reach.faults.is_empty() {
        problems.push(Problem::new(file, "list", format!("no id at {}", ids.text())));
    }
    let mut items: Vec<Item> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut claimed: BTreeMap<String, String> = BTreeMap::new();
    for at in &reach.found {
        let Value::String(id) = at.value else {
            problems.push(Problem::new(file, &at.field, "not a string"));
            continue;
        };
        if id.trim().is_empty() {
            problems.push(Problem::new(file, &at.field, "is blank"));
            continue;
        }
        if !seen.insert(id) {
            problems.push(Problem::new(file, &at.field, format!("{id:?} is already used")));
            continue;
        }
        let body = body(top, ids, at);
        let field = same_as_field(&at.field);
        let same_as = same_as_of(file, &field, &body, problems);
        if let Some(Value::Array(entries)) = body.get("same_as") {
            // Each kept entry once, at its first place: ids on a list are unique, so an earlier
            // claim is another item's.
            let mut done: HashSet<&str> = HashSet::new();
            for (i, entry) in entries.iter().enumerate() {
                let Some(target) = entry.as_str().filter(|t| same_as.iter().any(|s| s == t)) else { continue };
                if !done.insert(target) {
                    continue;
                }
                match claimed.get(target) {
                    Some(first) => {
                        notes.push(Note::new(file, format!("{field}[{i}]"), format!("{target:?} is also the same_as of {first:?}")))
                    }
                    None => {
                        claimed.insert(target.to_string(), id.clone());
                    }
                }
            }
        }
        items.push(Item { id: id.clone(), ord: items.len(), under: under(top, ids, &at.pointer), body: Some(body), same_as });
    }
    items
}

/// A record's id, or `None` with its problems said.
fn record_id(path: &str, how: &KindId, body: &Value, problems: &mut Vec<Problem>) -> Option<String> {
    match how {
        KindId::File => {
            let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
            Some(name.strip_suffix(".json").unwrap_or(name).to_string())
        }
        KindId::Folder => match folder_of(path).rsplit('/').next() {
            Some(name) if !name.is_empty() => Some(name.to_string()),
            _ => {
                problems.push(Problem::new(path, "folder", "missing"));
                None
            }
        },
        KindId::Field(id_path) => {
            let reach = id_path.reach(body);
            for fault in &reach.faults {
                problems.push(Problem::new(path, &fault.field, fault.what));
            }
            if reach.found.is_empty() && reach.faults.is_empty() {
                problems.push(Problem::new(path, id_path.text(), "missing"));
            }
            let mut id = None;
            for at in &reach.found {
                match at.value {
                    Value::String(s) => id = id.or_else(|| Some(s.clone())),
                    _ => problems.push(Problem::new(path, &at.field, "not a string")),
                }
            }
            id
        }
    }
}

/// The field a record's id is said at: `file`, `folder` or the id path.
fn id_field(how: &KindId) -> &str {
    match how {
        KindId::File => "file",
        KindId::Folder => "folder",
        KindId::Field(p) => p.text(),
    }
}

/// The problem of a declared list file that is not reached: a symbolic link, or missing.
pub(crate) fn list_file_missing(root: &Path, file: &str) -> Problem {
    let linked = fs::symlink_metadata(root.join(file)).is_ok_and(|m| m.file_type().is_symlink());
    Problem::new(file, "list", if linked { "is a symbolic link, which is not followed" } else { "missing" })
}

/// One value a use reached: blank (empty after `trim`), off the list, or not a string, each a
/// problem. Returns the link's text and whether it is on the list.
pub(crate) fn judge(path: &str, at: &Reached, list: &str, ids: &HashSet<&str>, problems: &mut Vec<Problem>) -> (String, bool) {
    match at.value {
        Value::String(s) if s.trim().is_empty() => {
            problems.push(Problem::new(path, &at.field, "is blank"));
            (s.clone(), false)
        }
        Value::String(s) => {
            let on = ids.contains(s.as_str());
            if !on {
                problems.push(Problem::new(path, &at.field, not_on(s, list)));
            }
            (s.clone(), on)
        }
        other => {
            problems.push(Problem::new(path, &at.field, "not a string"));
            (other.to_string(), false)
        }
    }
}

/// Reads the books that `decl` names under `root`.
pub fn read(root: &Path, decl: Declaration) -> Books {
    let mut problems = Vec::new();
    let mut unread = false;
    let mut roles: BTreeMap<String, Role> = BTreeMap::new();

    // The declared lists' files.
    let list_files: Vec<&str> = decl
        .lists
        .iter()
        .filter_map(|l| match &l.source {
            ListSource::File { file, .. } => Some(file.as_str()),
            ListSource::Records { .. } => None,
        })
        .collect();
    for file in &list_files {
        if reached(root, file) {
            roles.insert(file.to_string(), Role::List);
        } else {
            problems.push(list_file_missing(root, file));
            unread = true;
        }
    }

    // The files of each kind; a file taken by an earlier kind is not taken again.
    let mut of_kind: Vec<(usize, String)> = Vec::new();
    let mut taken: HashSet<String> = HashSet::new();
    for (k, kind) in decl.kinds.iter().enumerate() {
        for path in files::matching(root, &kind.files) {
            if !list_files.contains(&path.as_str()) && taken.insert(path.clone()) {
                roles.entry(path.clone()).or_insert(Role::Record);
                of_kind.push((k, path));
            }
        }
    }

    // The files the uses and counts name, and their conditions' files.
    let named = decl.uses.iter().map(|u| (&u.files, &u.when)).chain(decl.counts.iter().map(|c| (&c.files, &c.when)));
    for (pattern, when) in named {
        for path in files::matching(root, pattern) {
            if let Some(name) = when.as_ref().and_then(|w| w.file.as_ref()) {
                let condition = beside(&path, name);
                if reached(root, &condition) {
                    roles.entry(condition).or_insert(Role::Record);
                }
            }
            roles.entry(path).or_insert(Role::Record);
        }
    }

    // Each file is read once.
    let mut json: BTreeMap<String, Value> = BTreeMap::new();
    for path in roles.keys() {
        match read_json(root, path) {
            Ok(value) => {
                json.insert(path.clone(), value);
            }
            Err(problem) => {
                problems.push(problem);
                unread = true;
            }
        }
    }

    // The records, kind by kind.
    let mut records: Vec<Record> = Vec::new();
    let mut kind_unread = vec![false; decl.kinds.len()];
    let mut ids_of_kind: Vec<HashSet<String>> = vec![HashSet::new(); decl.kinds.len()];
    for (k, path) in &of_kind {
        let kind = &decl.kinds[*k];
        let Some(body) = json.get(path) else {
            kind_unread[*k] = true;
            continue;
        };
        let Some(id) = record_id(path, &kind.id, body, &mut problems) else { continue };
        // A repeated id is a problem only in a kind declared under `records`. A derived kind takes
        // ids by `"file"`, which repeat whenever its pattern has a `*` in a folder (every
        // `cases/*/tags.json` is `tags`), and nobody declared them unique. A list of records naming
        // it keeps the first, silently.
        if !ids_of_kind[*k].insert(id.clone()) && kind.declared {
            problems.push(Problem::new(path, id_field(&kind.id), format!("{id:?} is already used")));
        }
        records.push(Record { path: path.clone(), kind: kind.name.clone(), id, folder: folder_of(path).to_string(), body: body.clone() });
    }

    // The lists, in the declaration's order.
    let mut lists: Vec<List> = Vec::new();
    let mut notes: Vec<Note> = Vec::new();
    for decl_list in &decl.lists {
        let list = match &decl_list.source {
            ListSource::File { file, ids } => {
                let items = json.get(file).map(|top| items_of_a_file(file, ids, top, &mut problems, &mut notes));
                List {
                    name: decl_list.name.clone(),
                    file: Some(file.clone()),
                    id_path: Some(ids.text().to_string()),
                    kind: None,
                    shown_as: file.clone(),
                    usable: items.is_some(),
                    items: items.unwrap_or_default(),
                }
            }
            ListSource::Records { kind } => {
                let k = decl.kinds.iter().position(|x| &x.name == kind);
                let mut items: Vec<Item> = Vec::new();
                let mut seen: HashSet<&str> = HashSet::new();
                for r in records.iter().filter(|r| &r.kind == kind) {
                    if seen.insert(r.id.as_str()) {
                        items.push(Item { id: r.id.clone(), ord: items.len(), under: String::new(), body: None, same_as: Vec::new() });
                    }
                }
                List {
                    name: decl_list.name.clone(),
                    file: None,
                    id_path: None,
                    kind: Some(kind.clone()),
                    shown_as: k.map_or_else(|| kind.clone(), |k| decl.kinds[k].files.clone()),
                    usable: k.is_some_and(|k| !kind_unread[k]),
                    items,
                }
            }
        };
        lists.push(list);
    }

    // The uses: a link for each value reached, and a problem for each that is not on its list.
    let mut links: Vec<Link> = Vec::new();
    for (index, u) in decl.uses.iter().enumerate() {
        let Some(list) = lists.iter().find(|l| l.name == u.list).filter(|l| l.usable) else { continue };
        let on_the_list: HashSet<&str> = list.items.iter().map(|i| i.id.as_str()).collect();
        let use_id = u.id();
        let (before, mut all_read) = (links.len(), true);
        for path in files::matching(root, &u.files) {
            let Some(value) = json.get(&path) else {
                all_read = false;
                continue;
            };
            if let Some(w) = &u.when {
                let file = w.file.as_deref().map_or_else(|| path.clone(), |name| beside(&path, name));
                if reached(root, &file) && !json.contains_key(&file) {
                    all_read = false;
                }
                if !holds_in(&json, &path, w) {
                    continue;
                }
            }
            let reach = u.field.reach(value);
            for fault in &reach.faults {
                problems.push(Problem::new(&path, &fault.field, fault.what));
            }
            for at in &reach.found {
                let (text, on_list) = judge(&path, at, &list.shown_as, &on_the_list, &mut problems);
                links.push(Link {
                    record: path.clone(),
                    field: at.field.clone(),
                    pointer: at.pointer.clone(),
                    use_id: use_id.clone(),
                    value: text,
                    list: list.name.clone(),
                    on_list,
                });
            }
        }
        if all_read && links.len() == before {
            notes.push(reaches_nothing(index, u));
        }
    }

    sort_dedup(&mut problems);
    Books { decl, lists, records, links, json, roles, problems, notes, unread }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declaration;
    use serde_json::json;
    use std::path::PathBuf;

    fn track() -> Books {
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/track"));
        let decl = declaration::read(&root).expect("the track's declaration reads");
        read(&root, decl)
    }

    fn list<'b>(books: &'b Books, name: &str) -> &'b List {
        books.lists.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("no list {name}"))
    }

    #[test]
    fn under_names_the_enclosing_item() {
        let books = track();
        assert!(books.problems.is_empty(), "{:?}", books.problems);
        let steps = list(&books, "steps");
        let got: Vec<(&str, usize, &str)> = steps.items.iter().map(|i| (i.id.as_str(), i.ord, i.under.as_str())).collect();
        assert_eq!(got, [("state", 0, "[0]"), ("solve", 1, "[0]"), ("check", 2, "[1]")]);
        assert_eq!(steps.items[0].body, Some(json!({"id": "state", "title": "State the model"})));
        let cards = list(&books, "cards");
        let ids: Vec<&str> = cards.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["01", "02", "03"]);
        assert!(cards.items.iter().all(|i| i.under.is_empty() && i.body.is_none()));
        assert_eq!(cards.shown_as, "cards/*.json");
        assert!(list(&books, "families").items.iter().all(|i| i.under.is_empty()));
        assert_eq!(books.lists.iter().map(|l| l.items.len()).sum::<usize>(), 15);
    }

    #[test]
    fn links_of_the_track() {
        let books = track();
        assert_eq!(books.links.len(), 17);
        assert!(books.links.iter().all(|l| l.on_list), "{:?}", books.links);
        let follows: Vec<&Link> =
            books.links.iter().filter(|l| l.record == "cards/02.json" && l.use_id == "cards/*.json follows[]").collect();
        assert_eq!(follows.len(), 1);
        let l = follows[0];
        assert_eq!((l.field.as_str(), l.pointer.as_str(), l.value.as_str(), l.list.as_str()), ("follows[0]", "/follows/0", "01", "cards"));
    }

    #[test]
    fn records_and_roles_of_the_track() {
        let books = track();
        let got: Vec<(&str, &str, &str, &str)> =
            books.records.iter().map(|r| (r.path.as_str(), r.kind.as_str(), r.id.as_str(), r.folder.as_str())).collect();
        assert_eq!(
            got,
            [("cards/01.json", "card", "01", "cards"), ("cards/02.json", "card", "02", "cards"), ("cards/03.json", "card", "03", "cards")]
        );
        let roles: Vec<(&str, Role)> = books.roles.iter().map(|(p, r)| (p.as_str(), *r)).collect();
        assert_eq!(
            roles,
            [
                ("cards/01.json", Role::Record),
                ("cards/02.json", Role::Record),
                ("cards/03.json", Role::Record),
                ("lists/concepts.json", Role::List),
                ("lists/families.json", Role::List),
                ("lists/steps.json", Role::List),
                ("lists/tools.json", Role::List),
            ]
        );
        assert_eq!(books.json.len(), 7);
        assert!(!books.unread);
    }

    /// A made-up folder under the system's temporary folder, with the files given.
    fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("onto-books-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        root
    }

    #[test]
    fn a_condition_file_is_read_in_the_record_s_folder() {
        let root = scratch(
            "when-file",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "or",
                  "records": [{"kind": "run", "files": "runs/*/model.json", "id": "folder"}],
                  "lists": [{"name": "solvers", "file": "lists/solvers.json", "ids": "[].id"}],
                  "uses": [{"files": "runs/*/model.json", "field": "solver", "list": "solvers",
                            "when": {"file": "run.json", "field": "status", "equals": "solved"}}]}"#,
                ),
                ("lists/solvers.json", r#"[{"id": "simplex"}]"#),
                ("runs/a/model.json", r#"{"solver": "simplex"}"#),
                ("runs/a/run.json", r#"{"status": "solved"}"#),
                ("runs/b/model.json", r#"{"solver": "barrier"}"#),
                ("runs/b/run.json", r#"{"status": "stopped"}"#),
                ("runs/c/model.json", r#"{"solver": "dual"}"#),
            ],
        );
        let decl = declaration::read(&root).unwrap();
        let when = decl.uses[0].when.clone().unwrap();
        let books = read(&root, decl);
        assert!(books.problems.is_empty(), "{:?}", books.problems);
        assert!(holds(&books, "runs/a/model.json", &when));
        assert!(!holds(&books, "runs/b/model.json", &when));
        assert!(!holds(&books, "runs/c/model.json", &when));
        let ids: Vec<(&str, &str)> = books.records.iter().map(|r| (r.id.as_str(), r.folder.as_str())).collect();
        assert_eq!(ids, [("a", "runs/a"), ("b", "runs/b"), ("c", "runs/c")]);
        assert_eq!(books.roles.get("runs/a/run.json"), Some(&Role::Record));
        assert_eq!(books.links.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_use_that_reaches_no_value_is_a_note_of_the_books() {
        let root = scratch(
            "unreached",
            &[
                (
                    "ontology.json",
                    r#"{"version": 1, "prefix": "or",
                  "lists": [{"name": "t", "file": "lists/t.json", "ids": "[].id"}],
                  "uses": [{"files": "cases/*/tags.json", "field": "tags[]", "list": "t"},
                           {"files": "cases/*/tags.json", "field": "tgas[]", "list": "t"}]}"#,
                ),
                ("lists/t.json", r#"[{"id": "lp"}]"#),
                ("cases/a/tags.json", r#"{"tags": ["lp"]}"#),
            ],
        );
        let books = read(&root, declaration::read(&root).unwrap());
        assert!(books.problems.is_empty(), "{:?}", books.problems);
        let notes: Vec<String> = books.notes.iter().map(|note| note.to_string()).collect();
        assert_eq!(notes, ["ontology.json: uses[1]: cases/*/tags.json tgas[] reaches no value"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Two cases, each with a `tags.json`, a list of families and a list `c` of the records of the
    /// kind named `kind`. With `kind` `None`, there is no `records` key and the kind is derived;
    /// otherwise the kind is declared, under that name.
    fn two_cases(name: &str, kind: Option<&str>) -> PathBuf {
        let records = match kind {
            Some(k) => format!(r#""records": [{{"kind": "{k}", "files": "cases/*/tags.json", "id": "file"}}],"#),
            None => String::new(),
        };
        let declaration = format!(
            r#"{{"version": 1, "prefix": "or", {records}
                "lists": [{{"name": "t", "file": "lists/t.json", "ids": "[].id"}}, {{"name": "c", "records": "{}"}}],
                "uses": [{{"files": "cases/*/tags.json", "field": "tags[]", "list": "t"}}]}}"#,
            kind.unwrap_or("cases/*/tags.json")
        );
        scratch(
            name,
            &[
                ("ontology.json", &declaration),
                ("lists/t.json", r#"[{"id": "lp"}, {"id": "graph"}]"#),
                ("cases/a/tags.json", r#"{"tags": ["lp"]}"#),
                ("cases/b/tags.json", r#"{"tags": ["graph", "lp"]}"#),
            ],
        )
    }

    #[test]
    fn a_derived_kind_s_ids_may_repeat() {
        let root = two_cases("derived-repeat", None);
        let books = read(&root, declaration::read(&root).unwrap());
        assert!(books.problems.is_empty(), "{:?}", books.problems);
        let got: Vec<(&str, &str, &str)> = books.records.iter().map(|r| (r.path.as_str(), r.kind.as_str(), r.id.as_str())).collect();
        assert_eq!(got, [("cases/a/tags.json", "cases/*/tags.json", "tags"), ("cases/b/tags.json", "cases/*/tags.json", "tags")]);
        let links: Vec<(&str, &str, bool)> = books.links.iter().map(|l| (l.record.as_str(), l.value.as_str(), l.on_list)).collect();
        assert_eq!(links, [("cases/a/tags.json", "lp", true), ("cases/b/tags.json", "graph", true), ("cases/b/tags.json", "lp", true)]);
        let ids: Vec<&str> = list(&books, "c").items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["tags"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_declared_kind_s_repeated_id_is_a_problem() {
        // Also when the declared kind is named exactly as its own pattern, as a derived kind is.
        for (name, kind) in [("declared-repeat", "case"), ("declared-as-pattern", "cases/*/tags.json")] {
            let root = two_cases(name, Some(kind));
            let books = read(&root, declaration::read(&root).unwrap());
            let problems: Vec<String> = books.problems.iter().map(|p| p.to_string()).collect();
            assert_eq!(problems, ["cases/b/tags.json: file: \"tags\" is already used"], "kind {kind}");
            assert_eq!(books.records.len(), 2);
            assert_eq!(books.links.len(), 3);
            let ids: Vec<&str> = list(&books, "c").items.iter().map(|i| i.id.as_str()).collect();
            assert_eq!(ids, ["tags"]);
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    /// A declaration with one list, `kinds`, read from `lists/kinds.json` at `ids`, and that file.
    fn one_list(name: &str, ids: &str, list: &str) -> Books {
        let declaration =
            format!(r#"{{"version": 1, "prefix": "or", "lists": [{{"name": "kinds", "file": "lists/kinds.json", "ids": "{ids}"}}]}}"#);
        let root = scratch(name, &[("ontology.json", &declaration), ("lists/kinds.json", list)]);
        let books = read(&root, declaration::read(&root).unwrap());
        let _ = std::fs::remove_dir_all(&root);
        books
    }

    fn strings<T: ToString>(items: &[T]) -> Vec<String> {
        items.iter().map(T::to_string).collect()
    }

    #[test]
    fn same_as_is_read_onto_its_item() {
        let books = one_list(
            "same-as-read",
            "[].id",
            r#"[{"id": "pump", "same_as": ["std:PU-CE", "https://example.org/pump", "urn:x:pump", "ko:원심펌프"]},
                {"id": "fan", "same_as": []},
                {"id": "press"}]"#,
        );
        assert!(books.problems.is_empty(), "{:?}", books.problems);
        assert!(books.notes.is_empty(), "{:?}", books.notes);
        let got: Vec<(&str, Vec<&str>)> =
            list(&books, "kinds").items.iter().map(|i| (i.id.as_str(), i.same_as.iter().map(String::as_str).collect())).collect();
        assert_eq!(
            got,
            [("pump", vec!["std:PU-CE", "https://example.org/pump", "urn:x:pump", "ko:원심펌프"]), ("fan", vec![]), ("press", vec![]),]
        );
        // The body keeps the key as the file has it.
        assert_eq!(list(&books, "kinds").items[1].body, Some(json!({"id": "fan", "same_as": []})));
    }

    #[test]
    fn same_as_on_a_nested_list_and_a_list_of_records() {
        let books = one_list(
            "same-as-nested",
            "[].machines[].id",
            r#"[{"id": "g", "same_as": "not checked here", "machines": [{"id": "pump", "same_as": ["std:PU"]}, {"id": "fan", "same_as": [7]}]}]"#,
        );
        assert_eq!(strings(&books.problems), ["lists/kinds.json: [0].machines[1].same_as[0]: not a string"]);
        let got: Vec<Vec<String>> = list(&books, "kinds").items.iter().map(|i| i.same_as.clone()).collect();
        assert_eq!(got, [vec!["std:PU".to_string()], vec![]]);
        let cases = two_cases("same-as-records", Some("case"));
        let books = read(&cases, declaration::read(&cases).unwrap());
        assert!(list(&books, "c").items.iter().all(|i| i.same_as.is_empty()));
        let _ = std::fs::remove_dir_all(&cases);
    }

    #[test]
    fn every_fault_of_same_as_has_its_text() {
        let books = one_list(
            "same-as-faults",
            "[].id",
            r#"[{"id": "a", "same_as": "std:A"},
                {"id": "b", "same_as": {"std": "B"}},
                {"id": "c", "same_as": ["", "  ", " std:C", "std:C ", "std:C D", "std:C\tD", null]},
                {"id": "d", "same_as": ["std", "std:", ":D", "Std:D", "9d:D", "s_d:D", "https://", "http://", "urn:"]},
                {"id": "e", "same_as": ["std:E", "s.t-d+2:E", "std:E"]}]"#,
        );
        assert_eq!(
            strings(&books.problems),
            [
                "lists/kinds.json: [0].same_as: must be a list of strings",
                "lists/kinds.json: [1].same_as: must be a list of strings",
                "lists/kinds.json: [2].same_as[0]: is blank",
                "lists/kinds.json: [2].same_as[1]: is blank",
                "lists/kinds.json: [2].same_as[2]: has a space at the start or the end",
                "lists/kinds.json: [2].same_as[3]: has a space at the start or the end",
                "lists/kinds.json: [2].same_as[4]: has a space inside",
                "lists/kinds.json: [2].same_as[5]: has a space inside",
                "lists/kinds.json: [2].same_as[6]: not a string",
                "lists/kinds.json: [3].same_as[0]: \"std\" is not a URI or a scheme:value",
                "lists/kinds.json: [3].same_as[1]: \"std:\" is not a URI or a scheme:value",
                "lists/kinds.json: [3].same_as[2]: \":D\" is not a URI or a scheme:value",
                "lists/kinds.json: [3].same_as[3]: \"Std:D\" is not a URI or a scheme:value",
                "lists/kinds.json: [3].same_as[4]: \"9d:D\" is not a URI or a scheme:value",
                "lists/kinds.json: [3].same_as[5]: \"s_d:D\" is not a URI or a scheme:value",
                "lists/kinds.json: [3].same_as[6]: \"https://\" is not a URI or a scheme:value",
                "lists/kinds.json: [3].same_as[7]: \"http://\" is not a URI or a scheme:value",
                "lists/kinds.json: [3].same_as[8]: \"urn:\" is not a URI or a scheme:value",
                "lists/kinds.json: [4].same_as[2]: duplicate same_as entry \"std:E\"",
            ]
        );
        let e = &list(&books, "kinds").items[4];
        assert_eq!(e.same_as, ["std:E", "s.t-d+2:E"]);
        assert!(list(&books, "kinds").items[..4].iter().all(|i| i.same_as.is_empty()));
    }

    #[test]
    fn two_items_with_one_same_as_target_is_a_note() {
        let books = one_list(
            "same-as-shared",
            "[].id",
            r#"[{"id": "coarse", "same_as": ["std:PU", "std:X"]}, {"id": "fine", "same_as": ["std:PU"]}, {"id": "finer", "same_as": ["std:PU"]}]"#,
        );
        assert!(books.problems.is_empty(), "{:?}", books.problems);
        assert_eq!(
            strings(&books.notes),
            [
                "lists/kinds.json: [1].same_as[0]: \"std:PU\" is also the same_as of \"coarse\"",
                "lists/kinds.json: [2].same_as[0]: \"std:PU\" is also the same_as of \"coarse\"",
            ]
        );
    }
}
