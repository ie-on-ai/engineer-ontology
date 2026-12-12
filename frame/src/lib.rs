//! What the tools share, in seven modules:
//! `problem` (problems, notes and the report), `root` (finding the root), `markdown` (fences and headings),
//! `table` (table rows in two styles), `marks` (markers and pins, and block replacement),
//! `files` (writing through a temporary file, and whether a file differs) and
//! `text` (wrapped lines, labelled lines, counted nouns, and words to look for).

pub mod files;
pub mod markdown;
pub mod marks;
pub mod problem;
pub mod root;
pub mod table;
pub mod text;
