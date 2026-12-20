//! The declaration: `ontology.json`, read into types, with every fault named by its place.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use frame::problem::{Problem, sort_dedup};
use serde_json::{Map, Value};

use crate::files;
use crate::path::{self, FieldPath};

/// The declaration's file name, at the root.
pub const FILE: &str = "ontology.json";

#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    pub prefix: String,
    pub documents: Selection,
    /// `documents` when the key is absent.
    pub texts: Selection,
    /// As declared, or derived from the uses and counts.
    pub kinds: Vec<Kind>,
    pub lists: Vec<ListDecl>,
    pub uses: Vec<UseDecl>,
    pub counts: Vec<CountDecl>,
    pub tables: Vec<TableDecl>,
    /// The short names a `same_as` entry may begin with, each to the URI it stands for; empty
    /// when the key is absent. Nothing here is fetched: the bases are for the views derived from
    /// the books.
    pub prefixes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Selection {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Kind {
    pub name: String,
    pub files: String,
    pub id: KindId,
    /// True for a kind under `records`, false for one derived from the uses and counts. Only a
    /// declared kind's ids are held to be unique: a derived kind's ids are file names, which repeat
    /// whenever its pattern has a `*` in a folder.
    pub declared: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KindId {
    File,
    Folder,
    Field(FieldPath),
}

impl Declaration {
    /// Whether a use with no `when` checks `field` of `files` against a list read from `list_file`.
    pub fn checks(&self, files: &str, field: &str, list_file: &str) -> bool {
        self.uses.iter().any(|u| {
            u.when.is_none()
                && u.files == files
                && u.field.text() == field
                && self.lists.iter().any(|l| l.name == u.list && matches!(&l.source, ListSource::File { file, .. } if file == list_file))
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListDecl {
    pub name: String,
    pub source: ListSource,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ListSource {
    File { file: String, ids: FieldPath },
    Records { kind: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct When {
    pub file: Option<String>,
    pub field: FieldPath,
    pub equals: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UseDecl {
    pub files: String,
    pub field: FieldPath,
    pub list: String,
    pub when: Option<When>,
}

impl UseDecl {
    /// The files, a space, the field's text.
    pub fn id(&self) -> String {
        format!("{} {}", self.files, self.field.text())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountDecl {
    pub name: String,
    pub files: String,
    pub when: Option<When>,
    pub of: Option<FieldPath>,
    pub split: Option<FieldPath>,
    pub zeros: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableDecl {
    pub name: String,
    pub kind: String,
    pub filter: Option<(FieldPath, Value)>,
    pub order: Option<FieldPath>,
    pub columns: Vec<Column>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub title: String,
    pub field: FieldPath,
    /// The list and the field of its items to show.
    pub show: Option<(String, String)>,
    pub code: bool,
}

fn at(key: &str, name: &str) -> String {
    if key.is_empty() { name.to_string() } else { format!("{key}.{name}") }
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && !text.contains('=') && !text.chars().any(char::is_whitespace)
}

/// `[a-z][a-z0-9_-]*`: the name of a prefix under `prefixes`.
fn is_prefix_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// An absolute `http://` or `https://` URI with something after the scheme, and no space.
fn is_base(text: &str) -> bool {
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|rest| !rest.is_empty()) && !text.chars().any(char::is_whitespace)
}

struct Ctx {
    problems: Vec<Problem>,
}

impl Ctx {
    fn add(&mut self, key: &str, what: impl Into<String>) {
        self.problems.push(Problem::new(FILE, key, what));
    }

    /// An object with only the allowed keys and all the required ones.
    fn object<'a>(&mut self, key: &str, v: &'a Value, allowed: &[&str], required: &[&str]) -> Option<&'a Map<String, Value>> {
        let Some(map) = v.as_object() else {
            self.add(key, "not an object");
            return None;
        };
        for k in map.keys() {
            if !allowed.contains(&k.as_str()) {
                self.add(&at(key, k), "not a key of the declaration");
            }
        }
        for r in required {
            if !map.contains_key(*r) {
                self.add(&at(key, r), "missing");
            }
        }
        Some(map)
    }

    fn string<'a>(&mut self, key: &str, map: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
        let v = map.get(name)?;
        if let Some(s) = v.as_str() {
            Some(s)
        } else {
            self.add(&at(key, name), "not a string");
            None
        }
    }

    fn name(&mut self, key: &str, map: &Map<String, Value>, name: &str) -> Option<String> {
        let s = self.string(key, map, name)?;
        if is_name(s) {
            Some(s.to_string())
        } else {
            self.add(&at(key, name), "not a name: no space, no =, not empty");
            None
        }
    }

    fn field(&mut self, key: &str, map: &Map<String, Value>, name: &str) -> Option<FieldPath> {
        let s = self.string(key, map, name)?;
        let parsed = path::parse(s);
        if parsed.is_none() {
            self.add(&at(key, name), "not a field path");
        }
        parsed
    }

    fn file(&mut self, key: &str, map: &Map<String, Value>, name: &str) -> Option<String> {
        let s = self.string(key, map, name)?;
        if files::is_path(s) {
            Some(s.to_string())
        } else {
            self.add(&at(key, name), "not a path from the root");
            None
        }
    }

    fn array<'a>(&mut self, key: &str, map: &'a Map<String, Value>, name: &str) -> Option<&'a Vec<Value>> {
        let v = map.get(name)?;
        if let Some(a) = v.as_array() {
            Some(a)
        } else {
            self.add(&at(key, name), "not an array");
            None
        }
    }

    /// The entries of an array of objects, each with its key (`lists[2]`).
    fn entries<'a>(
        &mut self,
        map: &'a Map<String, Value>,
        name: &str,
        allowed: &[&str],
        required: &[&str],
    ) -> Vec<(String, &'a Map<String, Value>)> {
        let mut out = Vec::new();
        if let Some(arr) = self.array("", map, name) {
            for (i, v) in arr.iter().enumerate() {
                let key = format!("{name}[{i}]");
                if let Some(m) = self.object(&key, v, allowed, required) {
                    out.push((key, m));
                }
            }
        }
        out
    }

    fn selection(&mut self, key: &str, v: &Value) -> Selection {
        let mut sel = Selection::default();
        let Some(map) = self.object(key, v, &["include", "exclude"], &["include"]) else {
            return sel;
        };
        for (name, target) in [("include", &mut sel.include), ("exclude", &mut sel.exclude)] {
            let Some(arr) = self.array(key, map, name) else { continue };
            for (i, item) in arr.iter().enumerate() {
                let ik = format!("{}[{i}]", at(key, name));
                match item.as_str() {
                    None => self.add(&ik, "not a string"),
                    Some(s) => {
                        if !files::is_path(s.strip_suffix('/').unwrap_or(s)) {
                            self.add(&ik, "not a path from the root");
                        } else if s.ends_with('/') && s.contains('*') {
                            self.add(&ik, "a folder from the root, without *");
                        } else {
                            target.push(s.to_string());
                        }
                    }
                }
            }
        }
        sel
    }

    /// `{"file"?, "field", "equals"}`. `None` when absent or faulty.
    fn when(&mut self, key: &str, map: &Map<String, Value>, name: &str, with_file: bool) -> Option<When> {
        let v = map.get(name)?;
        let wk = at(key, name);
        let allowed: &[&str] = if with_file { &["file", "field", "equals"] } else { &["field", "equals"] };
        let m = self.object(&wk, v, allowed, &["field", "equals"])?;
        let mut file = None;
        if with_file && let Some(f) = self.string(&wk, m, "file") {
            if f.contains('/') {
                self.add(&at(&wk, "file"), "a file in the same folder, without /");
            } else if f.contains('*') && files::is_path(f) {
                self.add(&at(&wk, "file"), "a file in the same folder, without *");
            } else if files::is_path(f) {
                file = Some(f.to_string());
            } else {
                self.add(&at(&wk, "file"), "not a path from the root");
            }
        }
        let field = self.field(&wk, m, "field")?;
        let equals = m.get("equals")?.clone();
        Some(When { file, field, equals })
    }
}

fn derive_kinds(uses: &[UseDecl], counts: &[CountDecl], lists: &[ListDecl]) -> Vec<Kind> {
    let list_files: Vec<&str> = lists
        .iter()
        .filter_map(|l| match &l.source {
            ListSource::File { file, .. } => Some(file.as_str()),
            ListSource::Records { .. } => None,
        })
        .collect();
    let mut names: Vec<String> = Vec::new();
    let mut push = |name: String| {
        if !list_files.contains(&name.as_str()) && !names.contains(&name) {
            names.push(name);
        }
    };
    let when_pattern = |files: &str, w: &Option<When>| -> Option<String> {
        let f = w.as_ref()?.file.as_ref()?;
        Some(match files.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{f}"),
            None => f.clone(),
        })
    };
    for u in uses {
        push(u.files.clone());
        if let Some(p) = when_pattern(&u.files, &u.when) {
            push(p);
        }
    }
    for c in counts {
        push(c.files.clone());
        if let Some(p) = when_pattern(&c.files, &c.when) {
            push(p);
        }
    }
    names.into_iter().map(|n| Kind { files: n.clone(), name: n, id: KindId::File, declared: false }).collect()
}

/// Reads the declaration's text, or every problem found in it.
pub fn parse(text: &str) -> Result<Declaration, Vec<Problem>> {
    let mut cx = Ctx { problems: Vec::new() };
    let result = parse_into(&mut cx, text);
    if cx.problems.is_empty() {
        Ok(result.expect("no problem, so a declaration"))
    } else {
        sort_dedup(&mut cx.problems);
        Err(cx.problems)
    }
}

fn parse_into(cx: &mut Ctx, text: &str) -> Option<Declaration> {
    let value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            cx.add("file", format!("not valid JSON ({e})"));
            return None;
        }
    };
    if !value.is_object() {
        cx.add("file", "not an object");
        return None;
    }
    let top = cx.object(
        "",
        &value,
        &["version", "prefix", "prefixes", "documents", "texts", "records", "lists", "uses", "counts", "tables"],
        &["version", "prefix"],
    )?;

    if let Some(v) = top.get("version")
        && v.as_u64() != Some(1)
    {
        cx.add("version", "onto reads version 1");
    }
    let mut prefix = String::new();
    if let Some(p) = cx.string("", top, "prefix") {
        if !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            prefix = p.to_string();
        } else {
            cx.add("prefix", "not a prefix: letters, digits, - and _");
        }
    }
    let mut prefixes = BTreeMap::new();
    if let Some(v) = top.get("prefixes") {
        match v.as_object() {
            None => cx.add("prefixes", "not an object"),
            Some(map) => {
                for (name, base) in map {
                    let key = at("prefixes", name);
                    if !is_prefix_name(name) {
                        cx.add(&key, "not a prefix name: a lowercase letter, then lowercase letters, digits, - and _");
                    }
                    match base.as_str() {
                        None => cx.add(&key, "not a string"),
                        Some(b) if !is_base(b) => cx.add(&key, "not a base: an absolute http:// or https:// URI, without spaces"),
                        Some(b) => {
                            prefixes.insert(name.clone(), b.to_string());
                        }
                    }
                }
            }
        }
    }
    let documents = top.get("documents").map(|v| cx.selection("documents", v)).unwrap_or_default();
    let texts = match top.get("texts") {
        Some(v) => cx.selection("texts", v),
        None => documents.clone(),
    };

    // records
    let has_records = top.contains_key("records");
    let mut declared: Vec<Kind> = Vec::new();
    let mut declared_names: HashSet<String> = HashSet::new();
    for (key, m) in cx.entries(top, "records", &["kind", "files", "id"], &["kind", "files", "id"]) {
        let kind = cx.name(&key, m, "kind");
        if let Some(k) = &kind
            && !declared_names.insert(k.clone())
        {
            cx.add(&at(&key, "kind"), format!("{k:?} is already used"));
        }
        let files = cx.file(&key, m, "files");
        let id = match cx.string(&key, m, "id") {
            Some("file") => Some(KindId::File),
            Some("folder") => Some(KindId::Folder),
            Some(s) => match path::parse(s) {
                Some(p) if p.is_single() => Some(KindId::Field(p)),
                Some(_) => {
                    cx.add(&at(&key, "id"), "a field path of names only, which reaches one value");
                    None
                }
                None => {
                    cx.add(&at(&key, "id"), "not a field path");
                    None
                }
            },
            None => None,
        };
        if let (Some(name), Some(files), Some(id)) = (kind, files, id) {
            declared.push(Kind { name, files, id, declared: true });
        }
    }

    // lists
    let mut lists = Vec::new();
    let mut list_names: HashSet<String> = HashSet::new();
    let mut kind_refs: Vec<(String, String)> = Vec::new();
    let mut list_refs: Vec<(String, String)> = Vec::new();
    for (key, m) in cx.entries(top, "lists", &["name", "file", "ids", "records"], &["name"]) {
        let name = cx.name(&key, m, "name");
        if let Some(n) = &name
            && !list_names.insert(n.clone())
        {
            cx.add(&at(&key, "name"), format!("{n:?} is already used"));
        }
        let (has_file, has_ids, has_records_key) = (m.contains_key("file"), m.contains_key("ids"), m.contains_key("records"));
        let by_file = has_file && has_ids && !has_records_key;
        let by_records = has_records_key && !has_file && !has_ids;
        let file = cx.file(&key, m, "file");
        let ids = cx.field(&key, m, "ids");
        let records = cx.string(&key, m, "records").map(str::to_string);
        if !by_file && !by_records {
            cx.add(&key, "give file and ids, or records");
        }
        let source = match (by_file, by_records, file, ids, records) {
            (true, false, Some(file), Some(ids), _) => Some(ListSource::File { file, ids }),
            (false, true, _, _, Some(kind)) => {
                kind_refs.push((at(&key, "records"), kind.clone()));
                Some(ListSource::Records { kind })
            }
            _ => None,
        };
        if let (Some(name), Some(source)) = (name, source) {
            lists.push(ListDecl { name, source });
        }
    }

    // uses
    let mut uses = Vec::new();
    let mut use_ids: HashSet<String> = HashSet::new();
    for (key, m) in cx.entries(top, "uses", &["files", "field", "list", "when"], &["files", "field", "list"]) {
        let files = cx.file(&key, m, "files");
        let field = cx.field(&key, m, "field");
        let list = cx.string(&key, m, "list").map(str::to_string);
        let when = cx.when(&key, m, "when", true);
        if let Some(l) = &list {
            list_refs.push((at(&key, "list"), l.clone()));
        }
        if let (Some(files), Some(field), Some(list)) = (files, field, list) {
            let u = UseDecl { files, field, list, when };
            if !use_ids.insert(u.id()) {
                cx.add(&key, format!("{:?} is already used", u.id()));
            }
            uses.push(u);
        }
    }

    // counts
    let mut counts = Vec::new();
    let mut count_names: HashSet<String> = HashSet::new();
    for (key, m) in cx.entries(top, "counts", &["name", "files", "when", "of", "split", "zeros"], &["name", "files"]) {
        let name = cx.string(&key, m, "name").map(str::to_string);
        let mut name_ok = false;
        if let Some(n) = &name {
            if !is_name(n) {
                cx.add(&at(&key, "name"), "not a name: no space, no =, not empty");
            } else {
                name_ok = true;
                if !count_names.insert(n.clone()) {
                    cx.add(&at(&key, "name"), format!("{n:?} is already used"));
                }
                let braces = n.matches("{}").count();
                if braces > 1 || (braces == 1) != m.contains_key("split") {
                    cx.add(&at(&key, "name"), "{} in the name goes with split");
                }
            }
        }
        let files = cx.file(&key, m, "files");
        let when = cx.when(&key, m, "when", true);
        let of = cx.field(&key, m, "of");
        let split = cx.field(&key, m, "split");
        if let Some(s) = &split
            && !s.is_single()
        {
            cx.add(&at(&key, "split"), "a split names one value, without [], [id] or *");
        }
        let zeros = cx.string(&key, m, "zeros").map(str::to_string);
        if let Some(z) = &zeros {
            list_refs.push((at(&key, "zeros"), z.clone()));
            if !m.contains_key("split") {
                cx.add(&at(&key, "zeros"), "zeros goes with split");
            }
        }
        if let (true, Some(name), Some(files)) = (name_ok, name, files) {
            counts.push(CountDecl { name, files, when, of, split, zeros });
        }
    }

    // tables
    let mut tables = Vec::new();
    let mut table_names: HashSet<String> = HashSet::new();
    for (key, m) in cx.entries(top, "tables", &["name", "records", "where", "order", "columns"], &["name", "records", "columns"]) {
        let name = cx.name(&key, m, "name");
        if let Some(n) = &name
            && !table_names.insert(n.clone())
        {
            cx.add(&at(&key, "name"), format!("{n:?} is already used"));
        }
        let kind = cx.string(&key, m, "records").map(str::to_string);
        if let Some(k) = &kind {
            kind_refs.push((at(&key, "records"), k.clone()));
        }
        let filter = cx.when(&key, m, "where", false).map(|w| (w.field, w.equals));
        let order = cx.field(&key, m, "order");
        let mut columns = Vec::new();
        if let Some(arr) = cx.array(&key, m, "columns") {
            for (j, v) in arr.iter().enumerate() {
                let ck = format!("{}[{j}]", at(&key, "columns"));
                let Some(cm) = cx.object(&ck, v, &["title", "field", "list", "show", "code"], &["title", "field"]) else {
                    continue;
                };
                let title = cx.string(&ck, cm, "title").map(str::to_string);
                let field = cx.field(&ck, cm, "field");
                let list = cx.string(&ck, cm, "list").map(str::to_string);
                let show = cx.string(&ck, cm, "show").map(str::to_string);
                if cm.contains_key("list") != cm.contains_key("show") {
                    cx.add(&ck, "list and show go together");
                }
                if let Some(l) = &list {
                    list_refs.push((at(&ck, "list"), l.clone()));
                }
                let code = match cm.get("code") {
                    None => false,
                    Some(Value::Bool(b)) => *b,
                    Some(_) => {
                        cx.add(&at(&ck, "code"), "not true or false");
                        false
                    }
                };
                if let (Some(title), Some(field)) = (title, field) {
                    let show = list.zip(show);
                    columns.push(Column { title, field, show, code });
                }
            }
        }
        if let (Some(name), Some(kind)) = (name, kind) {
            tables.push(TableDecl { name, kind, filter, order, columns });
        }
    }

    let kinds = if has_records { declared } else { derive_kinds(&uses, &counts, &lists) };
    let kind_names: HashSet<&str> =
        if has_records { declared_names.iter().map(String::as_str).collect() } else { kinds.iter().map(|k| k.name.as_str()).collect() };
    for (key, k) in &kind_refs {
        if !kind_names.contains(k.as_str()) {
            cx.add(key, format!("{k:?} is not a kind of record"));
        }
    }
    for (key, l) in &list_refs {
        if !list_names.contains(l) {
            cx.add(key, format!("{l:?} is not a declared list"));
        }
    }

    Some(Declaration { prefix, documents, texts, kinds, lists, uses, counts, tables, prefixes })
}

/// Reads `root/ontology.json` and parses it.
pub fn read(root: &Path) -> Result<Declaration, Vec<Problem>> {
    match fs::read_to_string(root.join(FILE)) {
        Ok(text) => parse(&text),
        Err(e) => Err(vec![Problem::new(FILE, "file", format!("cannot be read ({:?})", e.kind()))]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TRACK: &str = r##"{
  "version": 1,
  "prefix": "or",
  "documents": {"include": ["catalog.md"], "exclude": []},
  "texts": {"include": ["notes/", "catalog.md"], "exclude": ["notes/drafts/"]},
  "records": [
    {"kind": "card", "files": "cards/*.json", "id": "file"}
  ],
  "lists": [
    {"name": "families", "file": "lists/families.json", "ids": "[].id"},
    {"name": "tools", "file": "lists/tools.json", "ids": "[].id"},
    {"name": "concepts", "file": "lists/concepts.json", "ids": "[].id"},
    {"name": "steps", "file": "lists/steps.json", "ids": "[].steps[].id"},
    {"name": "cards", "records": "card"}
  ],
  "uses": [
    {"files": "cards/*.json", "field": "family", "list": "families"},
    {"files": "cards/*.json", "field": "tools[]", "list": "tools"},
    {"files": "cards/*.json", "field": "follows[]", "list": "cards"},
    {"files": "cards/*.json", "field": "teaches[]", "list": "concepts"},
    {"files": "cards/*.json", "field": "checks[id].step", "list": "steps", "when": {"field": "status", "equals": "released"}},
    {"files": "lists/concepts.json", "field": "[].family", "list": "families"}
  ],
  "counts": [
    {"name": "cards", "files": "cards/*.json"},
    {"name": "released", "files": "cards/*.json", "when": {"field": "status", "equals": "released"}},
    {"name": "cards.{}", "files": "cards/*.json", "split": "family", "zeros": "families"},
    {"name": "checks", "files": "cards/*.json", "of": "checks[]"},
    {"name": "checks.{}", "files": "cards/*.json", "of": "checks[]", "split": "step"}
  ],
  "tables": [
    {"name": "lp", "records": "card", "where": {"field": "family", "equals": "lp"}, "order": "number",
     "columns": [
       {"title": "#", "field": "number"},
       {"title": "Card", "field": "title"},
       {"title": "Tools", "field": "tools[]", "list": "tools", "show": "title"},
       {"title": "Folder", "field": "folder", "code": true}
     ]}
  ]
}"##;

    #[test]
    fn the_track_reads() {
        let d = parse(TRACK).unwrap();
        assert_eq!(d.prefix, "or");
        assert_eq!(d.kinds.len(), 1);
        assert_eq!(d.kinds[0].name, "card");
        assert!(d.kinds[0].declared, "a kind under records is declared");
        assert_eq!(d.lists.len(), 5);
        assert_eq!(d.lists[4].source, ListSource::Records { kind: "card".into() });
        assert_eq!(d.uses.len(), 6);
        let w = d.uses[4].when.as_ref().unwrap();
        assert_eq!(w.field.text(), "status");
        assert_eq!(w.equals, json!("released"));
        assert_eq!(d.counts.len(), 5);
        assert_eq!(d.tables.len(), 1);
        let cols = &d.tables[0].columns;
        assert_eq!(cols.len(), 4);
        assert_eq!(cols[2].show, Some(("tools".to_string(), "title".to_string())));
        assert!(cols[3].code);
        assert_eq!(d.texts.exclude, vec!["notes/drafts/".to_string()]);
        assert_eq!(d.uses[0].id(), "cards/*.json family");
    }

    #[test]
    fn derived_kinds_follow_uses_and_counts() {
        let text = r#"{"version": 1, "prefix": "or",
          "lists": [{"name": "t", "file": "lists/t.json", "ids": "[].id"}],
          "uses": [
            {"files": "cases/*/tags.json", "field": "tag", "list": "t",
             "when": {"file": "case.json", "field": "status", "equals": "done"}},
            {"files": "lists/t.json", "field": "[].parent", "list": "t"}],
          "counts": [{"name": "n", "files": "cases/*/notes.json"}]}"#;
        let d = parse(text).unwrap();
        let names: Vec<&str> = d.kinds.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, ["cases/*/tags.json", "cases/*/case.json", "cases/*/notes.json"]);
        assert!(d.kinds.iter().all(|k| k.id == KindId::File && k.files == k.name && !k.declared));
    }

    #[test]
    fn texts_default_to_documents() {
        let d = parse(r#"{"version": 1, "prefix": "or", "documents": {"include": ["a.md", "docs/"]}}"#).unwrap();
        assert_eq!(d.texts.include, d.documents.include);
        assert_eq!(d.texts.include, ["a.md", "docs/"]);
        assert!(d.texts.exclude.is_empty());
    }

    const LISTS: &str = r#""lists": [{"name": "l", "file": "lists/l.json", "ids": "[].id"}]"#;

    fn with(extra: &str) -> String {
        format!(r#"{{"version": 1, "prefix": "or", {LISTS}, {extra}}}"#)
    }

    #[test]
    fn every_fault_has_its_text() {
        let rows: Vec<(String, Vec<&str>)> = vec![
            (
                r#"{"version": 1, "prefix": "or", "lists": [{"name": "a", "fiel": "x"}]}"#.into(),
                vec![
                    "ontology.json: lists[0]: give file and ids, or records",
                    "ontology.json: lists[0].fiel: not a key of the declaration",
                ],
            ),
            (
                r#"{"version": 2, "prefix": "o r"}"#.into(),
                vec!["ontology.json: prefix: not a prefix: letters, digits, - and _", "ontology.json: version: onto reads version 1"],
            ),
            (r#"{"prefix": "or"}"#.into(), vec!["ontology.json: version: missing"]),
            (
                with(r#""uses": [{"files": "/abs/*.json", "field": "a..b", "list": "nope"}]"#),
                vec![
                    "ontology.json: uses[0].field: not a field path",
                    "ontology.json: uses[0].files: not a path from the root",
                    "ontology.json: uses[0].list: \"nope\" is not a declared list",
                ],
            ),
            (
                with(
                    r#""uses": [{"files": "cards/*.json", "field": "family", "list": "l"}, {"files": "cards/*.json", "field": "family", "list": "l"}]"#,
                ),
                vec!["ontology.json: uses[1]: \"cards/*.json family\" is already used"],
            ),
            (
                r#"{"version": 1, "prefix": "or", "records": [{"kind": "card", "files": "c/*.json", "id": "file"}], "lists": [{"name": "a", "file": "x.json", "records": "card"}, {"name": "b", "ids": "[].id", "records": "card"}, {"name": "c", "file": "x.json"}]}"#.into(),
                vec![
                    "ontology.json: lists[0]: give file and ids, or records",
                    "ontology.json: lists[1]: give file and ids, or records",
                    "ontology.json: lists[2]: give file and ids, or records",
                ],
            ),
            (
                with(r#""counts": [{"name": "c.{}", "files": "c/*.json"}]"#),
                vec!["ontology.json: counts[0].name: {} in the name goes with split"],
            ),
            (
                with(r#""counts": [{"name": "c", "files": "c/*.json", "split": "a"}]"#),
                vec!["ontology.json: counts[0].name: {} in the name goes with split"],
            ),
            (
                with(r#""counts": [{"name": "c.{}.{}", "files": "c/*.json", "split": "a"}]"#),
                vec!["ontology.json: counts[0].name: {} in the name goes with split"],
            ),
            (
                with(r#""counts": [{"name": "c.{}", "files": "c/*.json", "split": "a[]"}]"#),
                vec!["ontology.json: counts[0].split: a split names one value, without [], [id] or *"],
            ),
            (
                with(r#""counts": [{"name": "c", "files": "c/*.json", "zeros": "l"}]"#),
                vec!["ontology.json: counts[0].zeros: zeros goes with split"],
            ),
            (
                with(r#""counts": [{"name": "c", "files": "c/*.json"}, {"name": "c", "files": "d/*.json"}]"#),
                vec!["ontology.json: counts[1].name: \"c\" is already used"],
            ),
            (
                with(
                    r#""records": [{"kind": "card", "files": "cards/*.json", "id": "file"}], "tables": [{"name": "t", "records": "deck", "columns": []}]"#,
                ),
                vec!["ontology.json: tables[0].records: \"deck\" is not a kind of record"],
            ),
            (
                with(
                    r#""tables": [{"name": "t", "records": "r.json", "columns": [{"title": "A", "field": "a", "list": "l"}, {"title": "B", "field": "b", "show": "x"}]}], "uses": [{"files": "r.json", "field": "a", "list": "l"}]"#,
                ),
                vec![
                    "ontology.json: tables[0].columns[0]: list and show go together",
                    "ontology.json: tables[0].columns[1]: list and show go together",
                ],
            ),
            (
                with(
                    r#""uses": [{"files": "a/*.json", "field": "f", "list": "l", "when": {"file": "x/c.json", "field": "s", "equals": 1}}]"#,
                ),
                vec!["ontology.json: uses[0].when.file: a file in the same folder, without /"],
            ),
            (
                with(r#""uses": [{"files": "a/*.json", "field": "f", "list": "l", "when": {"field": "s"}}]"#),
                vec!["ontology.json: uses[0].when.equals: missing"],
            ),
            (
                with(r#""lists": [{"name": "x y", "records": "k"}]"#.trim_start_matches("")).replace(&format!("{LISTS}, "), ""),
                vec![
                    "ontology.json: lists[0].name: not a name: no space, no =, not empty",
                    "ontology.json: lists[0].records: \"k\" is not a kind of record",
                ],
            ),
            (
                with(r#""counts": "x", "documents": {"include": "a"}"#),
                vec!["ontology.json: counts: not an array", "ontology.json: documents.include: not an array"],
            ),
            (
                with(r#""documents": [], "texts": {"exclude": []}"#),
                vec!["ontology.json: documents: not an object", "ontology.json: texts.include: missing"],
            ),
            (
                with(
                    r#""tables": [{"name": "t", "records": "r.json", "columns": [{"title": 1, "field": "a", "code": "y"}]}], "uses": [{"files": "r.json", "field": "a", "list": "l"}]"#,
                ),
                vec![
                    "ontology.json: tables[0].columns[0].code: not true or false",
                    "ontology.json: tables[0].columns[0].title: not a string",
                ],
            ),
            ("[1]".into(), vec!["ontology.json: file: not an object"]),
        ];
        for (text, want) in rows {
            let got = parse(&text).expect_err(&text);
            let got: Vec<String> = got.iter().map(|p| p.to_string()).collect();
            assert_eq!(got, want, "for {text}");
        }
        let got = parse("{").unwrap_err();
        assert_eq!(got.len(), 1);
        assert!(got[0].to_string().starts_with("ontology.json: file: not valid JSON ("), "{}", got[0]);
    }

    fn problems(text: &str) -> Vec<String> {
        parse(text).expect_err(text).iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn a_folder_entry_holds_no_star() {
        let got = problems(r#"{"version": 1, "prefix": "or", "documents": {"include": ["notes/*/"]}}"#);
        assert_eq!(got, ["ontology.json: documents.include[0]: a folder from the root, without *"]);
    }

    #[test]
    fn a_condition_file_holds_no_star() {
        let got = problems(&with(
            r#""uses": [{"files": "a/*.json", "field": "f", "list": "l", "when": {"file": "*.json", "field": "status", "equals": "done"}}]"#,
        ));
        assert_eq!(got, ["ontology.json: uses[0].when.file: a file in the same folder, without *"]);
    }

    #[test]
    fn a_record_id_reaches_one_value() {
        let got = problems(r#"{"version": 1, "prefix": "or", "records": [{"kind": "k", "files": "k/*.json", "id": "names[]"}]}"#);
        assert_eq!(got, ["ontology.json: records[0].id: a field path of names only, which reaches one value"]);
        let ok = r#"{"version": 1, "prefix": "or", "records": [{"kind": "k", "files": "k/*.json", "id": "meta.code"}]}"#;
        assert!(parse(ok).is_ok());
    }

    #[test]
    fn read_reports_a_missing_file() {
        let got = read(Path::new("/nonexistent-root-for-onto")).unwrap_err();
        assert_eq!(got[0].to_string(), "ontology.json: file: cannot be read (NotFound)");
    }

    #[test]
    fn prefixes_read_and_are_none_when_absent() {
        let d = parse(&with(r#""prefixes": {"std": "https://example.org/standards/", "plant-2_b": "http://example.org/b#"}"#)).unwrap();
        let got: Vec<(&str, &str)> = d.prefixes.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(got, [("plant-2_b", "http://example.org/b#"), ("std", "https://example.org/standards/")]);
        assert!(parse(TRACK).unwrap().prefixes.is_empty());
        assert!(parse(&with(r#""prefixes": {}"#)).unwrap().prefixes.is_empty());
    }

    #[test]
    fn a_prefix_is_a_lowercase_name_for_an_http_base() {
        assert_eq!(problems(&with(r#""prefixes": ["std"]"#)), ["ontology.json: prefixes: not an object"]);
        let got = problems(&with(
            r#""prefixes": {"Std": "https://example.org/", "9x": "https://example.org/", "a b": "https://example.org/",
                "ok": "https://example.org/", "num": 1, "ftp": "ftp://example.org/", "bare": "https://",
                "spaced": "https://example.org/a b", "rel": "example.org/"}"#,
        ));
        let name = "not a prefix name: a lowercase letter, then lowercase letters, digits, - and _";
        let base = "not a base: an absolute http:// or https:// URI, without spaces";
        assert_eq!(
            got,
            [
                format!("ontology.json: prefixes.9x: {name}"),
                format!("ontology.json: prefixes.Std: {name}"),
                format!("ontology.json: prefixes.a b: {name}"),
                format!("ontology.json: prefixes.bare: {base}"),
                format!("ontology.json: prefixes.ftp: {base}"),
                "ontology.json: prefixes.num: not a string".to_string(),
                format!("ontology.json: prefixes.rel: {base}"),
                format!("ontology.json: prefixes.spaced: {base}"),
            ]
        );
    }

    #[test]
    fn checks_names_a_use_with_no_when_against_a_list_file() {
        let d = parse(
            r#"{"version": 1, "prefix": "x",
  "lists": [{"name": "kinds", "file": "lists/kinds.json", "ids": "[].id"}],
  "uses": [
    {"files": "a/*.json", "field": "kind", "list": "kinds"},
    {"files": "b/*.json", "field": "kind", "list": "kinds", "when": {"field": "status", "equals": "released"}}
  ]}"#,
        )
        .unwrap();
        assert!(d.checks("a/*.json", "kind", "lists/kinds.json"));
        assert!(!d.checks("b/*.json", "kind", "lists/kinds.json"));
        assert!(!d.checks("a/*.json", "kind", "lists/other.json"));
        assert!(!d.checks("a/*.json", "other", "lists/kinds.json"));
    }
}
