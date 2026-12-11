//! The declared counts, computed from the books.
//!
//! A count reads the files its pattern names that read as JSON and pass `when`. A file counts
//! once, or, with `of`, each value `of` reaches counts once. With `split`, the count is made per
//! value of the split path, under the name with `{}` replaced by it.

use std::collections::{BTreeMap, HashSet};

use frame::problem::{Problem, sort_dedup};
use serde_json::{Map, Value};

use crate::books::{Books, holds};
use crate::declaration::{self, CountDecl};
use crate::files;

/// What the declared counts come to.
#[derive(Debug)]
pub struct Counts {
    /// Name as made, to number.
    pub values: BTreeMap<String, u64>,
    /// In the declaration's order; within one count, in the order of the split values' names.
    pub rows: Vec<CountRow>,
    /// Sorted, without repeats.
    pub problems: Vec<Problem>,
}

/// One number of one declared count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountRow {
    /// The count's name as declared.
    pub declared: String,
    /// The split value; empty without `split`.
    pub split: String,
    pub n: u64,
}

/// A printed field of an item, then a name read inside it: `checks[c1]` and `step` make `checks[c1].step`.
/// `fault` says the name is a fault's: there `file` is the marker for the top of the value, which
/// is the item itself. A name that was found is always a real field, even one called `file`.
fn inside(item: &str, field: &str, fault: bool) -> String {
    if item.is_empty() {
        field.to_string()
    } else if fault && field == "file" {
        item.to_string()
    } else {
        format!("{item}.{field}")
    }
}

/// Counts one declared count: its split values and their numbers, by split value.
fn one(books: &Books, decl: &CountDecl, problems: &mut Vec<Problem>) -> BTreeMap<String, u64> {
    let mut by_split: BTreeMap<String, u64> = BTreeMap::new();
    // `books.json` holds every JSON file that read and that a pattern of the declaration reached.
    for (path, top) in books.json.iter().filter(|(path, _)| files::fits_path(&decl.files, path)) {
        if decl.when.as_ref().is_some_and(|w| !holds(books, path, w)) {
            continue;
        }
        // The things counted: (printed field, value), the file itself or each value `of` reaches.
        let items: Vec<(String, &Value)> = match &decl.of {
            None => vec![(String::new(), top)],
            Some(of) => {
                let reach = of.reach(top);
                for fault in &reach.faults {
                    problems.push(Problem::new(path, &fault.field, fault.what));
                }
                reach.found.into_iter().map(|at| (at.field, at.value)).collect()
            }
        };
        for (field, value) in items {
            let Some(split) = &decl.split else {
                *by_split.entry(String::new()).or_insert(0) += 1;
                continue;
            };
            let reach = split.reach(value);
            for fault in &reach.faults {
                problems.push(Problem::new(path, inside(&field, &fault.field, true), fault.what));
            }
            for at in reach.found {
                match at.value {
                    Value::String(s) => *by_split.entry(s.clone()).or_insert(0) += 1,
                    _ => problems.push(Problem::new(path, inside(&field, &at.field, false), "not a string")),
                }
            }
        }
    }
    if decl.split.is_none() {
        // A count without `split` always has a value, 0 when nothing is counted.
        by_split.entry(String::new()).or_insert(0);
    }
    if let Some(list) = decl.zeros.as_ref().and_then(|name| books.lists.iter().find(|l| &l.name == name)).filter(|l| l.usable) {
        for item in &list.items {
            by_split.entry(item.id.clone()).or_insert(0);
        }
    }
    by_split
}

/// Computes every declared count.
pub fn count(books: &Books) -> Counts {
    let mut values: BTreeMap<String, u64> = BTreeMap::new();
    let mut rows = Vec::new();
    let mut problems = Vec::new();
    let mut made_by: BTreeMap<String, usize> = BTreeMap::new();
    let mut said: HashSet<String> = HashSet::new();
    for (i, decl) in books.decl.counts.iter().enumerate() {
        let by_split = one(books, decl, &mut problems);
        for (split, n) in by_split {
            let name = if decl.split.is_some() { decl.name.replacen("{}", &split, 1) } else { decl.name.clone() };
            rows.push(CountRow { declared: decl.name.clone(), split, n });
            match made_by.get(&name) {
                Some(&first) if first != i => {
                    if said.insert(name.clone()) {
                        problems.push(Problem::new(declaration::FILE, "counts", format!("{name:?} is made by more than one count")));
                    }
                }
                _ => {
                    made_by.insert(name.clone(), i);
                    values.insert(name, n);
                }
            }
        }
    }
    sort_dedup(&mut problems);
    Counts { values, rows, problems }
}

impl Counts {
    /// One line `NAME N` per value, in name order.
    pub fn text(&self) -> String {
        self.values.iter().map(|(name, n)| format!("{name} {n}\n")).collect()
    }

    /// One object from name to number, in name order, with a final newline.
    pub fn json(&self) -> String {
        let map: Map<String, Value> = self.values.iter().map(|(name, n)| (name.clone(), Value::from(*n))).collect();
        serde_json::to_string_pretty(&Value::Object(map)).expect("numbers and strings serialize") + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn a_found_field_named_file_is_a_field() {
        assert_eq!(inside("checks[0]", "file", false), "checks[0].file");
        assert_eq!(inside("checks[0]", "file", true), "checks[0]");
        assert_eq!(inside("checks[0]", "step", true), "checks[0].step");
        assert_eq!(inside("", "file", false), "file");
    }
}
