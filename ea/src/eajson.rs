//! The repository's `ea.json`: what the books cannot say. `tools` and `packages` are for
//! `ea steps`. `kept` lists the files a case keeps and its run never writes, such as the output
//! of the look-up saved before the case's context, for `ea compare`. `desk_from`, a day, asks a
//! desk of every case closed from then on, for `ea check`. Every field may be left out, and so may
//! the file.

use crate::problem::Problem;
use crate::reader::{self, Sink};
use std::path::Path;

/// The file, at the root.
const FILE: &str = "ea.json";

/// What `ea.json` says, each field empty when it is not there.
#[derive(Default)]
pub struct EaJson {
    /// Programs the cases call, other than R.
    pub tools: Vec<String>,
    /// Packages that are not on CRAN, each with where to get it.
    pub packages: Vec<(String, String)>,
    /// Paths from a case's folder, `*` standing for any run of characters within one part.
    pub kept: Vec<String>,
    /// The day from which every closed case has a desk, written `YYYY-MM-DD`.
    pub desk_from: Option<String>,
}

/// The repository's `ea.json`, its problems added to `problems`.
pub fn read(root: &Path, problems: &mut Vec<Problem>) -> EaJson {
    if !root.join(FILE).is_file() {
        return EaJson::default();
    }
    let Some(top) = reader::read_object(root, FILE, problems) else { return EaJson::default() };
    let mut sink = Sink::new(FILE, problems);
    let kept = top.get("kept").and_then(|v| reader::as_list_of_text(v, "kept", &mut sink)).unwrap_or_default();
    for path in &kept {
        if !inside_a_case(path) {
            sink.add("kept", format!("{path:?} is not a path inside a case's folder, such as out/lookup-*.txt"));
        }
    }
    EaJson {
        tools: top.get("tools").and_then(|v| reader::as_list_of_text(v, "tools", &mut sink)).unwrap_or_default(),
        packages: top.get("packages").and_then(|v| reader::as_object_of_text(v, "packages", &mut sink)).unwrap_or_default(),
        kept: kept.into_iter().filter(|path| inside_a_case(path)).collect(),
        desk_from: top.get("desk_from").and_then(|v| reader::as_date(v, "desk_from", &mut sink)),
    }
}

/// Whether a path is written from a case's folder and stays inside it.
fn inside_a_case(path: &str) -> bool {
    !path.starts_with('/') && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Whether `key`, a file's path from its case's folder, is one that `kept` lists.
pub fn is_kept(kept: &[String], key: &str) -> bool {
    kept.iter().any(|pattern| {
        let (patterns, parts): (Vec<&str>, Vec<&str>) = (pattern.split('/').collect(), key.split('/').collect());
        patterns.len() == parts.len() && patterns.iter().zip(&parts).all(|(pattern, part)| fits(pattern, part))
    })
}

/// Whether one part of a path fits one part of a pattern, where `*` stands for any run of
/// characters, none included.
fn fits(pattern: &str, part: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == part,
        Some((head, rest)) => {
            let Some(after) = part.strip_prefix(head) else { return false };
            (0..=after.len()).filter(|&i| after.is_char_boundary(i)).any(|i| fits(rest, &after[i..]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_stands_for_any_run_within_one_part() {
        let kept = ["out/lookup-*.txt".to_string()];
        assert!(is_kept(&kept, "out/lookup-like.txt"));
        assert!(is_kept(&kept, "out/lookup-.txt"));
        assert!(!is_kept(&kept, "out/lookup-like.csv"));
        assert!(!is_kept(&kept, "out/parts/lookup-like.txt"));
        assert!(!is_kept(&kept, "lookup-like.txt"));
        assert!(is_kept(&["out/*/*.csv".to_string()], "out/parts/a.csv"));
        assert!(is_kept(&["case.json".to_string()], "case.json"));
    }

    #[test]
    fn a_kept_path_stays_inside_a_case() {
        assert!(inside_a_case("out/lookup-*.txt"));
        for path in ["", "/out/x", "../x", "out/../x", "out//x", "./out/x", "out/"] {
            assert!(!inside_a_case(path), "{path}");
        }
    }
}
