//! File patterns and selections: the files a declaration's paths name.

use std::fs;
use std::path::Path;

/// Whether `text` is a path from the root: not empty, no leading `/`, no `\`,
/// no empty part, no part `.` or `..`.
pub fn is_path(text: &str) -> bool {
    !text.is_empty() && !text.contains('\\') && text.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Whether `name` fits `part`, where `*` stands for any run of characters.
/// A part that begins with `*` never fits a name that begins with `.`.
fn fits(part: &str, name: &str) -> bool {
    if !part.contains('*') {
        return part == name;
    }
    if part.starts_with('*') && name.starts_with('.') {
        return false;
    }
    let pieces: Vec<&str> = part.split('*').collect();
    let (first, rest) = pieces.split_first().unwrap();
    let Some(mut tail) = name.strip_prefix(first) else {
        return false;
    };
    let (last, middle) = rest.split_last().unwrap();
    for piece in middle {
        match tail.find(piece) {
            Some(at) => tail = &tail[at + piece.len()..],
            None => return false,
        }
    }
    tail.ends_with(last)
}

fn is_plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

fn is_plain_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

fn walk_parts(dir: &Path, shown: &str, parts: &[&str], out: &mut Vec<String>) {
    let Some((part, rest)) = parts.split_first() else {
        return;
    };
    let mut names = Vec::new();
    if part.contains('*') {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str()
                && fits(part, name)
            {
                names.push(name.to_string());
            }
        }
    } else {
        names.push(part.to_string());
    }
    for name in names {
        let path = dir.join(&name);
        let here = if shown.is_empty() { name.clone() } else { format!("{shown}/{name}") };
        if rest.is_empty() {
            if is_plain_file(&path) {
                out.push(here);
            }
        } else if is_plain_dir(&path) {
            walk_parts(&path, &here, rest, out);
        }
    }
}

/// Whether the path `path` fits `pattern`, part by part, by the rules `matching` uses on the disk.
/// It looks at no file: whether the path is a plain file is for the caller.
pub fn fits_path(pattern: &str, path: &str) -> bool {
    if !is_path(pattern) {
        return false;
    }
    let (pattern_parts, path_parts): (Vec<&str>, Vec<&str>) = (pattern.split('/').collect(), path.split('/').collect());
    pattern_parts.len() == path_parts.len() && pattern_parts.iter().zip(&path_parts).all(|(part, name)| fits(part, name))
}

/// The plain files a pattern names, sorted.
pub fn matching(root: &Path, pattern: &str) -> Vec<String> {
    if !is_path(pattern) {
        return Vec::new();
    }
    let parts: Vec<&str> = pattern.split('/').collect();
    let mut out = Vec::new();
    walk_parts(root, "", &parts, &mut out);
    out.sort();
    out.dedup();
    out
}

fn walk_markdown(dir: &Path, shown: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let path = dir.join(&name);
        let here = format!("{shown}/{name}");
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            walk_markdown(&path, &here, out);
        } else if meta.is_file() && name.ends_with(".md") {
            out.push(here);
        }
    }
}

fn expand(root: &Path, entries: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for entry in entries {
        if let Some(folder) = entry.strip_suffix('/') {
            if !is_path(folder) {
                continue;
            }
            let mut dir = root.to_path_buf();
            let mut plain = true;
            for part in folder.split('/') {
                dir.push(part);
                if !is_plain_dir(&dir) {
                    plain = false;
                    break;
                }
            }
            if plain {
                walk_markdown(&dir, folder, &mut out);
            }
        } else {
            out.extend(matching(root, entry));
        }
    }
    out
}

/// The files `include` names, less what `exclude` names, sorted, without repeats.
/// An entry ending in `/` is every `.md` file under that folder; any other is a pattern.
pub fn select(root: &Path, include: &[String], exclude: &[String]) -> Vec<String> {
    let skipped: Vec<String> = exclude.iter().filter(|e| e.ends_with('/')).cloned().collect();
    let mut out: Vec<String> = expand(root, include);
    let patterns: Vec<String> = exclude.iter().filter(|e| !e.ends_with('/')).cloned().collect();
    let dropped = expand(root, &patterns);
    out.retain(|path| !skipped.iter().any(|folder| path.starts_with(folder.as_str())) && !dropped.contains(path));
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn a_path_fits_a_pattern_part_by_part() {
        assert!(fits_path("cards/*.json", "cards/01.json"));
        assert!(!fits_path("cards/*.json", "cards/a/01.json"));
        assert!(!fits_path("cards/*.json", "lists/01.json"));
        assert!(!fits_path("cards/*.json", "cards/.x.json"));
        assert!(fits_path("runs/*/model.json", "runs/a/model.json"));
        assert!(!fits_path("/cards", "cards"));
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("onto-files-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(root: &Path, rel: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x\n").unwrap();
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn is_path_is_from_the_root() {
        for good in ["cards/*.json", "a.md"] {
            assert!(is_path(good), "{good}");
        }
        for bad in ["", "/a", "a//b", "./a", "a/../b", "a\\b"] {
            assert!(!is_path(bad), "{bad}");
        }
    }

    #[test]
    fn star_matches_within_one_part() {
        let root = scratch("star");
        for f in ["cards/01.json", "cards/02.json", "cards/x/03.json", "cards/readme.md"] {
            touch(&root, f);
        }
        assert_eq!(matching(&root, "cards/*.json"), strings(&["cards/01.json", "cards/02.json"]));
        assert_eq!(matching(&root, "cards/*/*.json"), strings(&["cards/x/03.json"]));
        assert_eq!(matching(&root, "cards/0*.json"), strings(&["cards/01.json", "cards/02.json"]));
        assert_eq!(matching(&root, "cards/01.json"), strings(&["cards/01.json"]));
    }

    #[test]
    fn dot_names_and_links_are_never_reached() {
        let root = scratch("dots");
        for f in [".onto/index.md", "notes/.hidden.md", "notes/a.md", ".git/x.json"] {
            touch(&root, f);
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("notes/a.md"), root.join("notes/b.md")).unwrap();
        assert_eq!(select(&root, &strings(&["notes/"]), &[]), strings(&["notes/a.md"]));
        assert!(matching(&root, "*/*.json").is_empty());
        touch(&root, "cards/01.json");
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("cards/01.json"), root.join("cards/09.json")).unwrap();
        assert_eq!(matching(&root, "cards/*.json"), strings(&["cards/01.json"]));
        assert_eq!(matching(&root, ".git/x.json"), strings(&[".git/x.json"]));
    }

    #[test]
    fn select_includes_folders_and_patterns_and_excludes() {
        let root = scratch("select");
        for f in ["notes/a.md", "notes/drafts/b.md", "notes/c.txt", "top.md"] {
            touch(&root, f);
        }
        assert_eq!(select(&root, &strings(&["notes/", "top.md"]), &strings(&["notes/drafts/"])), strings(&["notes/a.md", "top.md"]));
        assert_eq!(select(&root, &strings(&["notes/", "top.md"]), &strings(&["notes/a.md"])), strings(&["notes/drafts/b.md", "top.md"]));
        assert_eq!(select(&root, &strings(&["notes/", "notes/a.md"]), &strings(&["notes/drafts/"])), strings(&["notes/a.md"]));
    }

    #[test]
    fn nothing_there_is_nothing() {
        let root = scratch("nothing");
        assert!(matching(&root, "missing/*.json").is_empty());
        assert!(select(&root, &strings(&["missing/"]), &[]).is_empty());
    }
}
