//! The books as RDF in Turtle 1.1: a view derived from the files, written one way. The JSON files
//! stay the source; nothing reads the Turtle back.
//!
//! Every resource of the repository is an IRI under one base: `list/L` for a list (a
//! `skos:ConceptScheme`), `item/L/ID` for an id on it (a `skos:Concept`), `kind/K` for a kind of
//! record (an `rdfs:Class`), `record/PATH` for a record's file, `field/NAME` for a field of it and
//! `use/USE` for a declared use. Each part after the base is percent-encoded, so any id gives an IRI
//! that a strict Turtle parser reads. A value a use reached that is on its list is a link to the
//! item; every other scalar of a record is a typed literal, and a nested object a blank node.
//!
//! The order is the books': lists, then each list's items, then the records by path, then the
//! links. The same books give the same text.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use ::books::books::Books;
use serde_json::{Map, Value};

/// The first line of every export.
const HEADER: &str = "# Derived by onto export from the books; the JSON files stay the source.\n";

/// The vocabularies the export uses, by their usual prefixes.
const VOCABULARIES: [(&str, &str); 5] = [
    ("owl", "http://www.w3.org/2002/07/owl#"),
    ("rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#"),
    ("rdfs", "http://www.w3.org/2000/01/rdf-schema#"),
    ("skos", "http://www.w3.org/2004/02/skos/core#"),
    ("xsd", "http://www.w3.org/2001/XMLSchema#"),
];

/// The prefix for the base, beside the vocabularies'.
const LOCAL: &str = "local";

/// Whether `text` is a URI scheme: a letter, then letters, digits, `+`, `.` and `-`.
fn is_scheme(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// Whether an IRI in Turtle cannot hold `c` as itself: controls, the space, `<>"{}|^` and the
/// backquote and backslash.
fn outside_iri(c: char) -> bool {
    c <= ' ' || c == '\u{7f}' || matches!(c, '<' | '>' | '"' | '{' | '}' | '|' | '^' | '`' | '\\')
}

/// `text` with every character an IRI cannot hold percent-encoded, byte by byte.
fn iri_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if outside_iri(c) {
            let mut bytes = [0u8; 4];
            for b in c.encode_utf8(&mut bytes).bytes() {
                let _ = write!(out, "%{b:02X}");
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// An IRI as Turtle writes it, between `<` and `>`.
fn iri(text: &str) -> String {
    format!("<{}>", iri_text(text))
}

/// One path segment, percent-encoded: letters, digits, `-`, `.`, `_` and `~` stay, every other
/// byte becomes `%XX`. A segment that is only dots is encoded whole, so no reader takes it for a
/// step in place or a step up.
pub fn segment(text: &str) -> String {
    if text == "." || text == ".." {
        return "%2E".repeat(text.len());
    }
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// A file's path, each segment encoded and the `/` between them kept.
fn path(text: &str) -> String {
    text.split('/').map(segment).collect::<Vec<_>>().join("/")
}

/// A Turtle string literal: between double quotes, with `"`, `\`, the line ends and the tab
/// escaped, other controls as `\uXXXX`, and every other character, Korean too, as itself.
pub fn literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A JSON number that is not an integer, as Turtle: a decimal as itself (an `xsd:decimal`), one
/// with an exponent as an `xsd:double`.
fn float(text: String) -> String {
    let digits = text.strip_prefix('-').unwrap_or(&text);
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    match digits.split_once('.') {
        Some((whole, part)) if !part.is_empty() && all_digits(whole) && all_digits(part) => text,
        None if !digits.is_empty() && all_digits(digits) => format!("{text}.0"),
        _ => format!("{}^^xsd:double", literal(&text)),
    }
}

/// A JSON scalar as a Turtle literal: a boolean and an integer as themselves, a decimal as
/// itself, a number with an exponent as an `xsd:double`, a string quoted. `None` for null, an
/// array and an object.
pub fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) if n.is_i64() || n.is_u64() => Some(n.to_string()),
        Value::Number(n) => Some(float(n.to_string())),
        Value::String(s) => Some(literal(s)),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// `path` with its `.` and `..` segments resolved, as RFC 3986 does; never above the top.
fn remove_dot_segments(path: &str) -> String {
    let segments: Vec<&str> = path.split('/').collect();
    let mut out: Vec<&str> = Vec::new();
    for (i, s) in segments.iter().enumerate() {
        let last = i + 1 == segments.len();
        match *s {
            "." => {}
            ".." => {
                if out.len() > 1 {
                    out.pop();
                }
            }
            s => out.push(s),
        }
        if last && matches!(*s, "." | "..") {
            out.push("");
        }
    }
    out.join("/")
}

/// The base for the repository's own resources: `given`, else `urn:onto:<prefix>:`, else
/// `urn:onto:repo:`. It must be an absolute IRI that Turtle can hold: a scheme, something after
/// it, and no space, control, `<`, `>`, `"`, `{`, `}`, `|`, `^`, backquote or backslash. The
/// scheme is put in lower case, the `.` and `..` segments of a hierarchical path are resolved,
/// and a `/` is added unless it ends in `/`, `:` or `#`.
pub fn base(given: Option<&str>, prefix: &str) -> Result<String, String> {
    let text = match given {
        Some(text) => text.to_string(),
        None if prefix.is_empty() => "urn:onto:repo:".to_string(),
        None => format!("urn:onto:{}:", segment(prefix)),
    };
    if text.is_empty() {
        return Err("is empty".to_string());
    }
    if let Some(c) = text.chars().find(|&c| outside_iri(c)) {
        return Err(format!("{c:?} cannot be in an IRI"));
    }
    let Some((scheme, rest)) = text.split_once(':').filter(|(scheme, _)| is_scheme(scheme)) else {
        return Err(format!("{text:?} has no scheme, as https: or urn: are"));
    };
    if rest.trim_start_matches('/').is_empty() {
        return Err(format!("{text:?} has nothing after its scheme"));
    }
    let rest = match rest.strip_prefix("//") {
        Some(hier) => {
            let (authority, after) = hier.split_at(hier.find(['/', '?', '#']).unwrap_or(hier.len()));
            let (path, tail) = after.split_at(after.find(['?', '#']).unwrap_or(after.len()));
            format!("//{authority}{}{tail}", remove_dot_segments(path))
        }
        None => rest.to_string(),
    };
    let mut out = format!("{}:{rest}", scheme.to_ascii_lowercase());
    if !out.ends_with(['/', ':', '#']) {
        out.push('/');
    }
    Ok(out)
}

/// Whether `name` may be a declared prefix: a lower-case letter, then lower-case letters, digits,
/// `_` and `-`; and none of the prefixes the export itself writes.
fn prefix_name_ok(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
        && name != LOCAL
        && VOCABULARIES.iter().all(|(known, _)| *known != name)
}

/// Whether `iri` may be a declared prefix's expansion: `http://` or `https://`, something after
/// it, and nothing an IRI cannot hold.
fn expansion_ok(iri: &str) -> bool {
    let rest = iri.strip_prefix("https://").or_else(|| iri.strip_prefix("http://"));
    rest.is_some_and(|rest| !rest.is_empty()) && !iri.chars().any(outside_iri)
}

/// The valid entries of the declaration's optional `prefixes` map, from prefix to expansion.
/// An entry that is not valid is left out here; checking the declaration is the reader's work.
pub fn declared_prefixes(declaration: &Value) -> BTreeMap<String, String> {
    let Some(map) = declaration.get("prefixes").and_then(Value::as_object) else {
        return BTreeMap::new();
    };
    map.iter()
        .filter_map(|(name, iri)| {
            let iri = iri.as_str()?;
            (prefix_name_ok(name) && expansion_ok(iri)).then(|| (name.clone(), iri.to_string()))
        })
        .collect()
}

/// The IRI a `same_as` entry stands for. An `http://`, `https://` or `urn:` entry is itself. A
/// compact `scheme:value` is expanded when the scheme is a declared prefix, and is otherwise kept
/// as `urn:onto-alias:scheme:value`; an entry with no scheme at all as `urn:onto-alias:entry`.
/// Characters an IRI cannot hold are percent-encoded. `None` for an empty entry.
pub fn same_as_target(entry: &str, prefixes: &BTreeMap<String, String>) -> Option<String> {
    if entry.is_empty() {
        return None;
    }
    if ["http://", "https://", "urn:"].iter().any(|s| entry.len() > s.len() && entry.starts_with(s)) {
        return Some(iri_text(entry));
    }
    match entry.split_once(':').filter(|(scheme, _)| is_scheme(scheme)) {
        Some((scheme, value)) => match prefixes.get(scheme).filter(|iri| prefix_name_ok(scheme) && expansion_ok(iri)) {
            Some(expansion) => Some(format!("{expansion}{}", iri_text(value))),
            None => Some(format!("urn:onto-alias:{scheme}:{}", iri_text(value))),
        },
        None => Some(format!("urn:onto-alias:{}", iri_text(entry))),
    }
}

/// The immediate enclosing element of an item, from its `under`: the longest id on the list
/// that `under` ends with, and whether it is on the list; else the last enclosing id, when it
/// is an id and not an index `[n]`.
fn parent_of<'u>(under: &'u str, ids: &HashSet<&str>) -> Option<(&'u str, bool)> {
    if under.is_empty() {
        return None;
    }
    let on = ids
        .iter()
        .filter(|id| !id.is_empty() && (under == **id || under.strip_suffix(**id).is_some_and(|head| head.ends_with('/'))))
        .map(|id| id.len())
        .max();
    if let Some(len) = on {
        return under.get(under.len() - len..).map(|p| (p, true));
    }
    let last = under.rsplit('/').next().unwrap_or(under);
    let index =
        last.strip_prefix('[').and_then(|s| s.strip_suffix(']')).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    (!index && !last.is_empty()).then_some((last, false))
}

/// The IRIs under one base.
struct Names<'b> {
    base: &'b str,
}

impl Names<'_> {
    fn under(&self, kind: &str, rest: &str) -> String {
        iri(&format!("{}{kind}/{rest}", self.base))
    }
    fn list(&self, name: &str) -> String {
        self.under("list", &segment(name))
    }
    fn item(&self, list: &str, id: &str) -> String {
        self.under("item", &format!("{}/{}", segment(list), segment(id)))
    }
    fn kind(&self, name: &str) -> String {
        self.under("kind", &segment(name))
    }
    fn record(&self, file: &str) -> String {
        self.under("record", &path(file))
    }
    fn field(&self, name: &str) -> String {
        self.under("field", &segment(name))
    }
    fn usage(&self, id: &str) -> String {
        self.under("use", &segment(id))
    }

    /// A JSON object's fields as predicate and object, in the object's order. `pointer` is the
    /// object's place; a place in `linked` is a link and is written as one, not here.
    fn properties(&self, map: &Map<String, Value>, pointer: &str, linked: &HashSet<&str>) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        for (key, value) in map {
            let here = format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"));
            let predicate = self.field(key);
            for object in self.objects(value, &here, linked) {
                pairs.push((predicate.clone(), object));
            }
        }
        pairs
    }

    /// A JSON value as the objects of one predicate: a scalar as a literal, an array as each of
    /// its elements, an object as a blank node, null as nothing.
    fn objects(&self, value: &Value, pointer: &str, linked: &HashSet<&str>) -> Vec<String> {
        if linked.contains(pointer) {
            return Vec::new();
        }
        match value {
            Value::Null => Vec::new(),
            Value::Array(items) => items.iter().enumerate().flat_map(|(i, v)| self.objects(v, &format!("{pointer}/{i}"), linked)).collect(),
            Value::Object(map) => {
                let inner = self.properties(map, pointer, linked);
                if inner.is_empty() {
                    vec!["[]".to_string()]
                } else {
                    vec![format!("[ {} ]", inner.iter().map(|(p, o)| format!("{p} {o}")).collect::<Vec<_>>().join(" ; "))]
                }
            }
            scalar_value => scalar(scalar_value).into_iter().collect(),
        }
    }
}

/// One subject and its predicates and objects, after a blank line.
fn block(out: &mut String, subject: &str, pairs: &[(String, String)]) {
    out.push('\n');
    out.push_str(subject);
    for (i, (predicate, object)) in pairs.iter().enumerate() {
        out.push_str(if i == 0 { " " } else { " ;\n    " });
        out.push_str(predicate);
        out.push(' ');
        out.push_str(object);
    }
    out.push_str(" .\n");
}

/// A predicate and object pair.
fn pair(predicate: &str, object: String) -> (String, String) {
    (predicate.to_string(), object)
}

/// The books as Turtle under `base`, which `base()` gave. `prefixes` are the declared ones; each
/// valid one is written as an `@prefix` and expands the `same_as` entries in its scheme.
pub fn write(books: &Books, base: &str, prefixes: &BTreeMap<String, String>) -> String {
    let names = Names { base };
    let prefixes: BTreeMap<String, String> =
        prefixes.iter().filter(|(n, i)| prefix_name_ok(n) && expansion_ok(i)).map(|(n, i)| (n.clone(), i.clone())).collect();
    let mut out = String::from(HEADER);

    let mut heads: BTreeMap<&str, &str> = VOCABULARIES.iter().copied().collect();
    heads.insert(LOCAL, base);
    for (name, expansion) in &prefixes {
        heads.entry(name.as_str()).or_insert(expansion.as_str());
    }
    for (name, expansion) in &heads {
        let _ = writeln!(out, "@prefix {name}: {} .", iri(expansion));
    }

    out.push_str("\n# lists\n");
    for list in &books.lists {
        block(&mut out, &names.list(&list.name), &[pair("a", "skos:ConceptScheme".into()), pair("rdfs:label", literal(&list.name))]);
    }

    out.push_str("\n# items\n");
    for list in &books.lists {
        let scheme = names.list(&list.name);
        let ids: HashSet<&str> = list.items.iter().map(|i| i.id.as_str()).collect();
        let mut parents: Vec<&str> = Vec::new();
        for item in &list.items {
            let mut pairs =
                vec![pair("a", "skos:Concept".into()), pair("skos:inScheme", scheme.clone()), pair("skos:notation", literal(&item.id))];
            let body = item.body.as_ref();
            if let Some(title) = body.and_then(|b| b.get("title")).and_then(Value::as_str) {
                pairs.push(pair("rdfs:label", literal(title)));
            }
            if let Some((parent, on_list)) = parent_of(&item.under, &ids).filter(|(p, _)| *p != item.id) {
                pairs.push(pair("skos:broader", names.item(&list.name, parent)));
                if !on_list && !parents.contains(&parent) {
                    parents.push(parent);
                }
            }
            if !item.same_as.is_empty() {
                let mut seen: HashSet<String> = HashSet::new();
                for target in item.same_as.iter().filter_map(|e| same_as_target(e, &prefixes)) {
                    if seen.insert(target.clone()) {
                        pairs.push(pair("owl:sameAs", iri(&target)));
                    }
                }
            }
            block(&mut out, &names.item(&list.name, &item.id), &pairs);
        }
        // An enclosing element that is not on the list is a concept too, though not of the list.
        for parent in parents {
            block(&mut out, &names.item(&list.name, parent), &[pair("a", "skos:Concept".into()), pair("skos:notation", literal(parent))]);
        }
    }

    out.push_str("\n# records\n");
    let mut kinds_seen: HashSet<&str> = HashSet::new();
    for kind in &books.decl.kinds {
        if books.records.iter().any(|r| r.kind == kind.name) && kinds_seen.insert(kind.name.as_str()) {
            block(&mut out, &names.kind(&kind.name), &[pair("a", "rdfs:Class".into()), pair("rdfs:label", literal(&kind.name))]);
        }
    }
    let mut linked: HashMap<&str, HashSet<&str>> = HashMap::new();
    for link in books.links.iter().filter(|l| l.on_list) {
        linked.entry(link.record.as_str()).or_default().insert(link.pointer.as_str());
    }
    let none = HashSet::new();
    let mut records: Vec<_> = books.records.iter().collect();
    records.sort_by(|a, b| a.path.cmp(&b.path));
    for record in records {
        let linked = linked.get(record.path.as_str()).unwrap_or(&none);
        let mut pairs = vec![pair("a", names.kind(&record.kind)), pair("rdfs:label", literal(&record.id))];
        match &record.body {
            Value::Object(map) => pairs.extend(names.properties(map, "", linked)),
            other => pairs.extend(names.objects(other, "", linked).into_iter().map(|o| pair("rdf:value", o))),
        }
        block(&mut out, &names.record(&record.path), &pairs);
    }

    out.push_str("\n# links\n");
    let mut uses_seen: HashSet<String> = HashSet::new();
    for u in &books.decl.uses {
        let id = u.id();
        if uses_seen.insert(id.clone()) {
            block(&mut out, &names.usage(&id), &[pair("a", "rdf:Property".into()), pair("rdfs:label", literal(&id))]);
        }
    }
    let mut lines: Vec<String> = Vec::new();
    let mut lines_seen: HashSet<String> = HashSet::new();
    for link in books.links.iter().filter(|l| l.on_list) {
        let line = format!("{} {} {} .\n", names.record(&link.record), names.usage(&link.use_id), names.item(&link.list, &link.value));
        if lines_seen.insert(line.clone()) {
            lines.push(line);
        }
    }
    if !lines.is_empty() {
        out.push('\n');
        lines.iter().for_each(|line| out.push_str(line));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::books::{books, declaration};
    use serde_json::json;
    use std::path::{Path, PathBuf};

    /// A made-up folder under the system's temporary folder, with the files given.
    fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("onto-turtle-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
            std::fs::write(path, text).expect("the file is written");
        }
        root
    }

    fn wiki() -> BTreeMap<String, String> {
        BTreeMap::from([("wikidata".to_string(), "https://www.wikidata.org/entity/".to_string())])
    }

    #[test]
    fn a_literal_escapes_quotes_backslashes_and_line_ends_and_keeps_korean() {
        assert_eq!(literal("plain"), "\"plain\"");
        assert_eq!(literal("a\"b\\c\nd\te\rf"), r#""a\"b\\c\nd\te\rf""#);
        assert_eq!(literal("원심펌프"), "\"원심펌프\"");
        assert_eq!(literal("bell\u{7}"), r#""bell\u0007""#);
    }

    #[test]
    fn a_segment_keeps_unreserved_characters_and_encodes_the_rest() {
        assert_eq!(segment("solver-a_1.x~"), "solver-a_1.x~");
        assert_eq!(segment("a b/c"), "a%20b%2Fc");
        assert_eq!(segment("쌍대"), "%EC%8C%8D%EB%8C%80");
        assert_eq!(segment("cards/*.json follows[]"), "cards%2F%2A.json%20follows%5B%5D");
        // A segment that is only dots would be read as a step up or a step in place.
        assert_eq!(segment("."), "%2E");
        assert_eq!(segment(".."), "%2E%2E");
    }

    #[test]
    fn scalars_are_typed_literals() {
        assert_eq!(scalar(&json!(true)).as_deref(), Some("true"));
        assert_eq!(scalar(&json!(false)).as_deref(), Some("false"));
        assert_eq!(scalar(&json!(42)).as_deref(), Some("42"));
        assert_eq!(scalar(&json!(-3)).as_deref(), Some("-3"));
        assert_eq!(scalar(&json!(u64::MAX)).as_deref(), Some("18446744073709551615"));
        assert_eq!(scalar(&json!(0.5)).as_deref(), Some("0.5"));
        assert_eq!(scalar(&json!(-2.0)).as_deref(), Some("-2.0"));
        assert_eq!(scalar(&json!(1e300)).as_deref(), Some("\"1e+300\"^^xsd:double"));
        assert_eq!(scalar(&json!("say \"hi\"")).as_deref(), Some(r#""say \"hi\"""#));
        assert_eq!(scalar(&json!(null)), None);
        assert_eq!(scalar(&json!([1])), None);
        assert_eq!(scalar(&json!({"a": 1})), None);
    }

    #[test]
    fn the_base_has_a_default_and_is_checked_and_normalised() {
        assert_eq!(base(None, "or"), Ok("urn:onto:or:".to_string()));
        assert_eq!(base(None, ""), Ok("urn:onto:repo:".to_string()));
        assert_eq!(base(Some("https://example.org/books/"), "or"), Ok("https://example.org/books/".to_string()));
        assert_eq!(base(Some("https://example.org/a/../b/./c"), "or"), Ok("https://example.org/b/c/".to_string()));
        assert_eq!(base(Some("HTTPS://example.org/x#"), "or"), Ok("https://example.org/x#".to_string()));
        assert_eq!(base(Some("urn:example:books"), "or"), Ok("urn:example:books/".to_string()));
        assert_eq!(base(Some("urn:example:"), "or"), Ok("urn:example:".to_string()));
        for bad in ["", "https://example.org/a b/", "<https://example.org/>", "https://example.org/>", "no-scheme/", "1http://x/", "http:"]
        {
            assert!(base(Some(bad), "or").is_err(), "{bad:?} passed");
        }
    }

    #[test]
    fn declared_prefixes_keep_only_valid_entries() {
        let declaration = json!({
            "version": 1,
            "prefix": "or",
            "prefixes": {
                "wikidata": "https://www.wikidata.org/entity/",
                "iso-14224_x": "http://example.org/iso/",
                "Upper": "https://example.org/u/",
                "9lead": "https://example.org/n/",
                "ftp": "ftp://example.org/",
                "gap": "https://example.org/a b/",
                "angle": "https://example.org/<x>/",
                "bare": "https://",
                "rdf": "https://example.org/not-rdf/",
                "local": "https://example.org/local/",
                "number": 3
            }
        });
        let got = declared_prefixes(&declaration);
        let want = BTreeMap::from([
            ("iso-14224_x".to_string(), "http://example.org/iso/".to_string()),
            ("wikidata".to_string(), "https://www.wikidata.org/entity/".to_string()),
        ]);
        assert_eq!(got, want);
        assert!(declared_prefixes(&json!({"version": 1})).is_empty());
        assert!(declared_prefixes(&json!({"prefixes": ["x"]})).is_empty());
    }

    #[test]
    fn a_same_as_entry_becomes_an_iri() {
        let p = wiki();
        assert_eq!(same_as_target("wikidata:Q49617", &p).as_deref(), Some("https://www.wikidata.org/entity/Q49617"));
        assert_eq!(same_as_target("https://example.org/pump", &p).as_deref(), Some("https://example.org/pump"));
        assert_eq!(same_as_target("http://example.org/pump", &p).as_deref(), Some("http://example.org/pump"));
        assert_eq!(same_as_target("urn:isbn:0451450523", &p).as_deref(), Some("urn:isbn:0451450523"));
        // A scheme that is not declared is kept, under a urn of its own, so the Turtle still reads.
        assert_eq!(same_as_target("iso14224:PU-CE", &p).as_deref(), Some("urn:onto-alias:iso14224:PU-CE"));
        assert_eq!(same_as_target("ko:원심펌프", &p).as_deref(), Some("urn:onto-alias:ko:원심펌프"));
        // Characters an IRI cannot hold are percent-encoded; nothing breaks the line.
        assert_eq!(same_as_target("wikidata:a b>", &p).as_deref(), Some("https://www.wikidata.org/entity/a%20b%3E"));
        assert_eq!(same_as_target("no scheme", &p).as_deref(), Some("urn:onto-alias:no%20scheme"));
        assert_eq!(same_as_target("", &p), None);
    }

    const DECLARATION: &str = r#"{"version": 1, "prefix": "t",
        "records": [{"kind": "card", "files": "cards/*.json", "id": "file"}],
        "lists": [{"name": "families", "file": "lists/families.json", "ids": "[].id"},
                  {"name": "parts", "file": "lists/parts.json", "ids": "[].types[].id"},
                  {"name": "cards", "records": "card"}],
        "uses": [{"files": "cards/*.json", "field": "family", "list": "families"},
                 {"files": "cards/*.json", "field": "parts[]", "list": "parts"},
                 {"files": "cards/*.json", "field": "follows[]", "list": "cards"}]}"#;

    /// Two cards, a list of families, and a list of parts whose items sit under a group.
    fn shop(name: &str) -> PathBuf {
        scratch(
            name,
            &[
                ("ontology.json", DECLARATION),
                ("lists/families.json", r#"[{"id": "lp", "title": "Linear \"programs\""}, {"id": "그래프"}]"#),
                (
                    "lists/parts.json",
                    r#"[{"id": "pump", "types": [{"id": "centrifugal-pump", "title": "Centrifugal pump",
                         "same_as": ["wikidata:Q49617", "iso14224:PU-CE", "https://example.org/pump", "ko:원심펌프"]}]},
                        {"types": [{"id": "valve"}]}]"#,
                ),
                (
                    "cards/01.json",
                    r#"{"number": 1, "ratio": 0.25, "done": true, "note": "line one\nline\t\"two\" \\ 끝",
                        "family": "lp", "parts": ["centrifugal-pump", "gear"], "follows": [], "skip": null,
                        "checks": [{"id": "c1", "passed": false}]}"#,
                ),
                ("cards/02.json", r#"{"number": -2, "family": "그래프", "parts": [], "follows": ["01"]}"#),
            ],
        )
    }

    fn turtle_of(root: &Path, base_iri: &str, prefixes: &BTreeMap<String, String>) -> String {
        let decl = declaration::read(root).expect("the declaration reads");
        let books = books::read(root, decl);
        assert!(!books.unread, "{:?}", books.problems);
        write(&books, base_iri, prefixes)
    }

    #[test]
    fn the_books_as_turtle() {
        let root = shop("whole");
        let got = turtle_of(&root, "urn:onto:t:", &wiki());
        let want = r#"# Derived by onto export from the books; the JSON files stay the source.
@prefix local: <urn:onto:t:> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix skos: <http://www.w3.org/2004/02/skos/core#> .
@prefix wikidata: <https://www.wikidata.org/entity/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

# lists

<urn:onto:t:list/families> a skos:ConceptScheme ;
    rdfs:label "families" .

<urn:onto:t:list/parts> a skos:ConceptScheme ;
    rdfs:label "parts" .

<urn:onto:t:list/cards> a skos:ConceptScheme ;
    rdfs:label "cards" .

# items

<urn:onto:t:item/families/lp> a skos:Concept ;
    skos:inScheme <urn:onto:t:list/families> ;
    skos:notation "lp" ;
    rdfs:label "Linear \"programs\"" .

<urn:onto:t:item/families/%EA%B7%B8%EB%9E%98%ED%94%84> a skos:Concept ;
    skos:inScheme <urn:onto:t:list/families> ;
    skos:notation "그래프" .

<urn:onto:t:item/parts/centrifugal-pump> a skos:Concept ;
    skos:inScheme <urn:onto:t:list/parts> ;
    skos:notation "centrifugal-pump" ;
    rdfs:label "Centrifugal pump" ;
    skos:broader <urn:onto:t:item/parts/pump> ;
    owl:sameAs <https://www.wikidata.org/entity/Q49617> ;
    owl:sameAs <urn:onto-alias:iso14224:PU-CE> ;
    owl:sameAs <https://example.org/pump> ;
    owl:sameAs <urn:onto-alias:ko:원심펌프> .

<urn:onto:t:item/parts/valve> a skos:Concept ;
    skos:inScheme <urn:onto:t:list/parts> ;
    skos:notation "valve" .

<urn:onto:t:item/parts/pump> a skos:Concept ;
    skos:notation "pump" .

<urn:onto:t:item/cards/01> a skos:Concept ;
    skos:inScheme <urn:onto:t:list/cards> ;
    skos:notation "01" .

<urn:onto:t:item/cards/02> a skos:Concept ;
    skos:inScheme <urn:onto:t:list/cards> ;
    skos:notation "02" .

# records

<urn:onto:t:kind/card> a rdfs:Class ;
    rdfs:label "card" .

<urn:onto:t:record/cards/01.json> a <urn:onto:t:kind/card> ;
    rdfs:label "01" ;
    <urn:onto:t:field/number> 1 ;
    <urn:onto:t:field/ratio> 0.25 ;
    <urn:onto:t:field/done> true ;
    <urn:onto:t:field/note> "line one\nline\t\"two\" \\ 끝" ;
    <urn:onto:t:field/parts> "gear" ;
    <urn:onto:t:field/checks> [ <urn:onto:t:field/id> "c1" ; <urn:onto:t:field/passed> false ] .

<urn:onto:t:record/cards/02.json> a <urn:onto:t:kind/card> ;
    rdfs:label "02" ;
    <urn:onto:t:field/number> -2 .

# links

<urn:onto:t:use/cards%2F%2A.json%20family> a rdf:Property ;
    rdfs:label "cards/*.json family" .

<urn:onto:t:use/cards%2F%2A.json%20parts%5B%5D> a rdf:Property ;
    rdfs:label "cards/*.json parts[]" .

<urn:onto:t:use/cards%2F%2A.json%20follows%5B%5D> a rdf:Property ;
    rdfs:label "cards/*.json follows[]" .

<urn:onto:t:record/cards/01.json> <urn:onto:t:use/cards%2F%2A.json%20family> <urn:onto:t:item/families/lp> .
<urn:onto:t:record/cards/02.json> <urn:onto:t:use/cards%2F%2A.json%20family> <urn:onto:t:item/families/%EA%B7%B8%EB%9E%98%ED%94%84> .
<urn:onto:t:record/cards/01.json> <urn:onto:t:use/cards%2F%2A.json%20parts%5B%5D> <urn:onto:t:item/parts/centrifugal-pump> .
<urn:onto:t:record/cards/02.json> <urn:onto:t:use/cards%2F%2A.json%20follows%5B%5D> <urn:onto:t:item/cards/01> .
"#;
        assert_eq!(got, want, "\n--- got ---\n{got}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_link_on_its_list_is_an_iri_and_a_value_off_it_stays_a_literal() {
        let root = shop("links");
        let got = turtle_of(&root, "urn:onto:t:", &BTreeMap::new());
        assert!(got.contains("<urn:onto:t:use/cards%2F%2A.json%20parts%5B%5D> <urn:onto:t:item/parts/centrifugal-pump> .\n"), "{got}");
        assert!(got.contains("    <urn:onto:t:field/parts> \"gear\" ;\n"), "{got}");
        assert!(!got.contains("item/parts/gear"), "{got}");
        assert!(!got.contains("<urn:onto:t:field/family>"), "{got}");
        // Without the prefix declared, the entry keeps its scheme under a urn.
        assert!(got.contains("owl:sameAs <urn:onto-alias:wikidata:Q49617> ;"), "{got}");
        assert!(!got.contains("@prefix wikidata:"), "{got}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_same_books_give_the_same_text() {
        let root = shop("repeat");
        let first = turtle_of(&root, "https://example.org/shop/", &wiki());
        for _ in 0..3 {
            assert_eq!(turtle_of(&root, "https://example.org/shop/", &wiki()), first);
        }
        assert!(first.starts_with("# Derived by onto export"));
        assert!(first.contains("@prefix local: <https://example.org/shop/> .\n"));
        assert!(first.contains("<https://example.org/shop/item/parts/centrifugal-pump> a skos:Concept ;"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
