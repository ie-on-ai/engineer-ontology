//! Where the repository's root is.

use std::path::{Path, PathBuf};

/// True when `dir` holds both `cases/` and `datasets/` as folders.
pub fn is_root(dir: &Path) -> bool {
    dir.join("cases").is_dir() && dir.join("datasets").is_dir()
}

/// The nearest folder, `start` included, that is a root.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    frame::root::find_up(start, is_root)
}
