//! `onto`: the checks, the generated text and the index for any repository with an `ontology.json`.
//! The declaration's reader lives in the `books` member and is re-exported here.

pub use ::books::{books, counts, declaration, documents, files, generate, path};

pub mod index;

pub mod sql;

pub mod turtle;
