//! Reads every file `ea` knows of, as it stands. A file that does not read gives its problems
//! and is left out of the Repo; the rest is still read.

pub mod cards;
pub mod cases;
pub mod desk;
pub mod handoff;
pub mod lists;
pub mod records;
pub mod rules;
pub mod signals;
pub mod tags;
pub mod trial;

use crate::model::Repo;
use crate::problem::Problem;
use std::path::Path;

pub fn load(root: &Path) -> (Repo, Vec<Problem>) {
    let mut problems = Vec::new();
    let mut repo = Repo { root: root.to_path_buf(), ..Repo::default() };
    cases::load(root, &mut repo, &mut problems);
    records::load(root, &mut repo, &mut problems);
    rules::load(root, &mut repo, &mut problems);
    lists::load(root, &mut repo, &mut problems);
    tags::load(root, &mut repo, &mut problems);
    cards::load(root, &mut repo, &mut problems);
    desk::load(root, &mut repo, &mut problems);
    signals::load(root, &mut repo, &mut problems);
    repo.shared_tests = file_names(&root.join("tests"))
        .iter()
        .filter(|name| name.starts_with("test-") && (name.ends_with(".R") || name.ends_with(".sh")))
        .count();
    (repo, problems)
}

/// The names of the plain files in a folder, in name order. A folder that is not there has none.
pub fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names
}
