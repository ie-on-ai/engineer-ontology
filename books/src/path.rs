//! Field paths: how a declaration names a value inside a JSON book.
//!
//! A path is steps. The first is a name, `*`, `[]` or `[id]`; each later one is `.name`, `.*`, `[]`
//! or `[id]`. A name is one or more characters other than `.`, `[`, `]` and `*`.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
enum Step {
    Name(String),
    Star,
    Each,
    ById,
}

/// A parsed field path. It keeps the text it was parsed from.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldPath {
    text: String,
    steps: Vec<Step>,
}

/// One value a path reached.
#[derive(Debug, Clone)]
pub struct Reached<'v> {
    /// The place as the tools print it: `checks[c1].step`.
    pub field: String,
    /// The place as an RFC 6901 pointer: `/checks/0/step`.
    pub pointer: String,
    pub value: &'v Value,
}

/// A value of the wrong kind for the step that met it.
#[derive(Debug, Clone, PartialEq)]
pub struct Fault {
    /// The printed path up to the value that faulted, or `file` when that is the top.
    pub field: String,
    /// `not an array` or `not an object`.
    pub what: &'static str,
}

/// What a path found in one value: the values it reached and the faults it met on the way.
#[derive(Debug, Default)]
pub struct Reach<'v> {
    pub found: Vec<Reached<'v>>,
    pub faults: Vec<Fault>,
}

/// Parses a field path, or `None` when the text is not one.
pub fn parse(text: &str) -> Option<FieldPath> {
    let mut steps = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let first = steps.is_empty();
        if let Some(r) = rest.strip_prefix("[]") {
            steps.push(Step::Each);
            rest = r;
        } else if let Some(r) = rest.strip_prefix("[id]") {
            steps.push(Step::ById);
            rest = r;
        } else {
            let body = if first { rest } else { rest.strip_prefix('.')? };
            if let Some(r) = body.strip_prefix('*') {
                steps.push(Step::Star);
                rest = r;
            } else {
                let end = body.find(['.', '[', ']', '*']).unwrap_or(body.len());
                if end == 0 {
                    return None;
                }
                steps.push(Step::Name(body[..end].to_string()));
                rest = &body[end..];
            }
        }
    }
    if steps.is_empty() { None } else { Some(FieldPath { text: text.to_string(), steps }) }
}

fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

fn join(printed: &str, name: &str) -> String {
    if printed.is_empty() { name.to_string() } else { format!("{printed}.{name}") }
}

impl FieldPath {
    /// The text this path was parsed from.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// True when the path is names only: no `[]`, `[id]` or `*`, so it reaches at most one value.
    pub fn is_single(&self) -> bool {
        self.steps.iter().all(|s| matches!(s, Step::Name(_)))
    }

    /// Walks the path through `value`, breadth by breadth. An absent name reaches nothing and is no
    /// fault; a value of the wrong kind is a fault and reaches nothing.
    pub fn reach<'v>(&self, value: &'v Value) -> Reach<'v> {
        let mut out = Reach::default();
        let mut level: Vec<(&'v Value, String, String)> = vec![(value, String::new(), String::new())];
        for step in &self.steps {
            let mut next = Vec::new();
            for (v, printed, pointer) in level {
                let fault_field = if printed.is_empty() { "file".to_string() } else { printed.clone() };
                match step {
                    Step::Name(name) => match v {
                        Value::Object(map) => {
                            if let Some(inner) = map.get(name) {
                                next.push((inner, join(&printed, name), format!("{pointer}/{}", escape(name))));
                            }
                        }
                        _ => out.faults.push(Fault { field: fault_field, what: "not an object" }),
                    },
                    Step::Star => match v {
                        Value::Object(map) => {
                            for (key, inner) in map {
                                next.push((inner, join(&printed, key), format!("{pointer}/{}", escape(key))));
                            }
                        }
                        _ => out.faults.push(Fault { field: fault_field, what: "not an object" }),
                    },
                    Step::Each | Step::ById => match v {
                        Value::Array(items) => {
                            for (i, inner) in items.iter().enumerate() {
                                let label = match (step, inner.get("id")) {
                                    (Step::ById, Some(Value::String(id))) => id.clone(),
                                    _ => i.to_string(),
                                };
                                next.push((inner, format!("{printed}[{label}]"), format!("{pointer}/{i}")));
                            }
                        }
                        _ => out.faults.push(Fault { field: fault_field, what: "not an array" }),
                    },
                }
            }
            level = next;
        }
        out.found = level.into_iter().map(|(value, field, pointer)| Reached { field, pointer, value }).collect();
        out
    }
}

/// Every string leaf of `value`, as (field printed by position, pointer, text), in document order.
pub fn leaves(value: &Value) -> Vec<(String, String, &str)> {
    fn walk<'v>(v: &'v Value, printed: &str, pointer: &str, out: &mut Vec<(String, String, &'v str)>) {
        match v {
            Value::String(s) => out.push((printed.to_string(), pointer.to_string(), s)),
            Value::Array(items) => {
                for (i, inner) in items.iter().enumerate() {
                    walk(inner, &format!("{printed}[{i}]"), &format!("{pointer}/{i}"), out);
                }
            }
            Value::Object(map) => {
                for (key, inner) in map {
                    walk(inner, &join(printed, key), &format!("{pointer}/{}", escape(key)), out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(value, "", "", &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn card() -> Value {
        json!({"number": 1, "title": "Mix under capacity", "status": "released", "family": "lp", "tools": ["solver-a", "solver-b"],
               "checks": [{"id": "c1", "step": "solve", "passed": true}, {"id": "c2", "step": "check", "passed": true}]})
    }

    fn fields(r: &Reach) -> Vec<String> {
        r.found.iter().map(|x| x.field.clone()).collect()
    }

    #[test]
    fn parse_reads_the_grammar() {
        for ok in ["family", "tools[]", "checks[id].step", "[].steps[].id", "[].needs[][]", "hypotheses.*", "*"] {
            assert!(parse(ok).is_some(), "{ok}");
            assert_eq!(parse(ok).unwrap().text(), ok);
        }
        for bad in ["", ".a", "a.", "a..b", "a[", "a[x]", "a]", "a*", "a.[]"] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn is_single_is_names_only() {
        assert!(parse("a.b").unwrap().is_single());
        assert!(!parse("a[]").unwrap().is_single());
        assert!(!parse("a[id]").unwrap().is_single());
        assert!(!parse("a.*").unwrap().is_single());
    }

    #[test]
    fn reach_prints_as_the_tools_do() {
        let v = card();
        let r = parse("checks[id].step").unwrap().reach(&v);
        assert_eq!(fields(&r), ["checks[c1].step", "checks[c2].step"]);
        assert_eq!(r.found.iter().map(|x| x.value.as_str().unwrap()).collect::<Vec<_>>(), ["solve", "check"]);
        assert_eq!(r.found.iter().map(|x| x.pointer.as_str()).collect::<Vec<_>>(), ["/checks/0/step", "/checks/1/step"]);
        assert!(r.faults.is_empty());
        assert_eq!(fields(&parse("tools[]").unwrap().reach(&v)), ["tools[0]", "tools[1]"]);
    }

    #[test]
    fn id_falls_back_to_position() {
        let v = json!([{"x": 1}, {"id": 7, "x": 2}, {"id": "k", "x": 3}]);
        assert_eq!(fields(&parse("[id].x").unwrap().reach(&v)), ["[0].x", "[1].x", "[k].x"]);
    }

    #[test]
    fn star_takes_values_in_order() {
        let v = json!({"h": {"b": 1, "a": 2}});
        assert_eq!(fields(&parse("h.*").unwrap().reach(&v)), ["h.b", "h.a"]);
        let x = json!({"x": 1});
        assert_eq!(fields(&parse("*").unwrap().reach(&x)), ["x"]);
    }

    #[test]
    fn absent_is_nothing_and_wrong_kinds_are_faults() {
        let v = json!({});
        let r = parse("a.b").unwrap().reach(&v);
        assert!(r.found.is_empty() && r.faults.is_empty());
        let v = json!({"tools": "solver-a"});
        let r = parse("tools[]").unwrap().reach(&v);
        assert!(r.found.is_empty());
        assert_eq!((r.faults[0].field.as_str(), r.faults[0].what), ("tools", "not an array"));
        let v = json!({"a": null});
        let r = parse("a.b").unwrap().reach(&v);
        assert_eq!((r.faults[0].field.as_str(), r.faults[0].what), ("a", "not an object"));
        let v = json!([1]);
        let r = parse("family").unwrap().reach(&v);
        assert_eq!((r.faults[0].field.as_str(), r.faults[0].what), ("file", "not an object"));
    }

    #[test]
    fn pointers_escape() {
        let v = json!({"a": {"x/y": 1, "m~n": 2}});
        let r = parse("a.*").unwrap().reach(&v);
        assert_eq!(r.found.iter().map(|x| x.pointer.as_str()).collect::<Vec<_>>(), ["/a/x~1y", "/a/m~0n"]);
    }

    #[test]
    fn leaves_are_strings_by_position() {
        let v = json!({"t": "x", "n": 1, "c": [{"id": "c1", "ok": true}], "e": {"k": "v"}});
        let got = leaves(&v);
        let want = [("t", "/t", "x"), ("c[0].id", "/c/0/id", "c1"), ("e.k", "/e/k", "v")];
        assert_eq!(got.len(), 3);
        for (g, w) in got.iter().zip(want) {
            assert_eq!((g.0.as_str(), g.1.as_str(), g.2), w);
        }
    }
}
