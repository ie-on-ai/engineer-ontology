//! Where a repository's root is.

use std::path::{Path, PathBuf};

/// The nearest folder, `start` included, for which `is_root` holds, walking up. The path is not
/// canonicalised: what comes back is a part of what went in.
pub fn find_up(start: &Path, is_root: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    start.ancestors().find(|dir| is_root(dir)).map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn has_both(dir: &Path) -> bool {
        dir.join("cases").is_dir() && dir.join("datasets").is_dir()
    }

    /// A fresh, empty folder under the system's temporary folder.
    fn fresh(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("frame-root-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn finds_the_root_from_a_nested_folder() {
        let t = fresh("nested");
        fs::create_dir_all(t.join("cases")).unwrap();
        fs::create_dir_all(t.join("datasets")).unwrap();
        fs::create_dir_all(t.join("a/b")).unwrap();
        assert_eq!(find_up(&t.join("a/b"), has_both), Some(t.clone()));
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn a_folder_with_only_cases_is_not_a_root() {
        let t = fresh("only-cases");
        fs::create_dir_all(t.join("cases")).unwrap();
        assert_eq!(find_up(&t, has_both), None);
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn cases_must_be_a_folder() {
        let t = fresh("cases-is-a-file");
        fs::write(t.join("cases"), "").unwrap();
        fs::create_dir_all(t.join("datasets")).unwrap();
        assert_eq!(find_up(&t, has_both), None);
        fs::remove_dir_all(&t).unwrap();
    }
}
