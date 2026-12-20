//! Marked blocks and pins in a document. A block lies between the lines `<!-- P:begin NAME -->` and
//! `<!-- P:end NAME -->`, and a number in prose is pinned by `<!-- P:expect name=number ... -->`, where `P` is the
//! prefix a tool chooses. A marker begins its line (an indented one is ignored, as are all inside fenced code), and
//! trailing space is ignored. Lines here are 0-based; a tool prints them 1-based.

use crate::markdown::in_fences;

/// A block: the lines of its two markers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    pub begin: usize,
    pub end: usize,
}

/// An expect line: its line, the block it stands in (if any), and its items, each a `PinItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub line: usize,
    pub within: Option<String>,
    pub items: Vec<PinItem>,
}

/// One whitespace-separated item of an `expect` line, parsed when the document is scanned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinItem {
    /// A `name=number` pin with a non-empty name and a whole number.
    Count { name: String, written: u64 },
    /// No `=`, or nothing before `=`.
    NotNameNumber { item: String },
    /// Written as `name=number`, but `number` is not a whole number.
    NotWholeNumber { name: String, number: String },
}

impl PinItem {
    pub fn parse(token: &str) -> PinItem {
        let Some((name, number)) = token.split_once('=').filter(|(name, _)| !name.is_empty()) else {
            return PinItem::NotNameNumber { item: token.to_string() };
        };
        match number.parse::<u64>() {
            Ok(written) => PinItem::Count { name: name.to_string(), written },
            Err(_) => PinItem::NotWholeNumber { name: name.to_string(), number: number.to_string() },
        }
    }
}

/// A fault in the markers of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkError {
    /// A comment that begins with the prefix and is none of the three markers.
    NotAMarker { line: usize },
    /// A begin never closed, at the begin's line.
    NoEnd { line: usize, name: String },
    /// An end with nothing open.
    NoBegin { line: usize, name: String },
    /// A begin while block `open` is open.
    Nested { line: usize, name: String, open: String },
    /// An end that is not the open block's.
    Mismatch { line: usize, name: String, open: String },
    /// A begin whose name an earlier begin had.
    Duplicate { line: usize, name: String },
}

impl MarkError {
    /// The line the error is about: the begin's for `NoEnd`, the marker's for the rest.
    pub fn line(&self) -> usize {
        match self {
            MarkError::NotAMarker { line }
            | MarkError::NoEnd { line, .. }
            | MarkError::NoBegin { line, .. }
            | MarkError::Nested { line, .. }
            | MarkError::Mismatch { line, .. }
            | MarkError::Duplicate { line, .. } => *line,
        }
    }

    /// The error in words, for the prefix `prefix`.
    pub fn text(&self, prefix: &str) -> String {
        let p = prefix;
        match self {
            MarkError::NotAMarker { .. } => {
                format!(
                    "a comment that begins {p}: must read <!-- {p}:begin NAME -->, <!-- {p}:end NAME --> or <!-- {p}:expect name=number -->"
                )
            }
            MarkError::NoEnd { name, .. } => format!("{p}:begin {name} is never closed"),
            MarkError::NoBegin { name, .. } => format!("{p}:end {name} has no open {p}:begin"),
            MarkError::Nested { name, open, .. } => format!("{p}:begin {name} is nested inside the open block {open}"),
            MarkError::Mismatch { name, open, .. } => format!("{p}:end {name} does not close the open block {open}"),
            MarkError::Duplicate { name, .. } => format!("block {name} is used twice"),
        }
    }
}

/// What a document's markers hold. `errors` are sorted by line; those on one line keep the order found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    pub blocks: Vec<Block>,
    pub pins: Vec<Pin>,
    pub errors: Vec<MarkError>,
    /// The prefix the document was scanned with, so an error can be put into words.
    pub prefix: String,
}

impl Scan {
    /// The error in words, for this scan's prefix.
    pub fn error_text(&self, error: &MarkError) -> String {
        error.text(&self.prefix)
    }
}

/// The lines of a document, each with its line end.
pub fn lines_of(doc: &str) -> Vec<&str> {
    doc.split_inclusive('\n').collect()
}

enum Mark<'a> {
    Begin(&'a str),
    End(&'a str),
    Expect(&'a str),
    Other,
}

fn mark<'a>(prefix: &str, line: &'a str) -> Option<Mark<'a>> {
    let inner = line.trim_end().strip_prefix("<!--")?;
    let lead = format!("{prefix}:");
    if !inner.trim_start().starts_with(&lead) {
        return None;
    }
    let Some(said) = inner.strip_prefix(' ').and_then(|rest| rest.strip_suffix(" -->")) else { return Some(Mark::Other) };
    let is_a_name = |name: &str| !name.is_empty() && !name.contains(char::is_whitespace);
    Some(match said.split_once(' ') {
        Some((word, name)) if word.strip_prefix(&lead) == Some("begin") && is_a_name(name) => Mark::Begin(name),
        Some((word, name)) if word.strip_prefix(&lead) == Some("end") && is_a_name(name) => Mark::End(name),
        Some((word, items)) if word.strip_prefix(&lead) == Some("expect") && !items.trim().is_empty() => Mark::Expect(items),
        _ => Mark::Other,
    })
}

/// The blocks, pins and marker errors of a document, outside fenced code.
pub fn scan(prefix: &str, doc: &str) -> Scan {
    let lines = lines_of(doc);
    let fenced = in_fences(&lines);
    let mut blocks = Vec::new();
    let mut pins = Vec::new();
    let mut errors = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut open: Option<(usize, &str)> = None;
    for (i, line) in lines.iter().enumerate() {
        if fenced[i] {
            continue;
        }
        match mark(prefix, line) {
            None => {}
            Some(Mark::Begin(name)) => {
                let earlier = open.replace((i, name));
                if let Some((_, open)) = earlier {
                    errors.push(MarkError::Nested { line: i, name: name.to_string(), open: open.to_string() });
                } else if seen.contains(&name) {
                    errors.push(MarkError::Duplicate { line: i, name: name.to_string() });
                }
                seen.push(name);
            }
            Some(Mark::End(name)) => match open {
                Some((begin, opened)) if opened == name => {
                    open = None;
                    blocks.push(Block { name: name.to_string(), begin, end: i });
                }
                Some((_, opened)) => errors.push(MarkError::Mismatch { line: i, name: name.to_string(), open: opened.to_string() }),
                None => errors.push(MarkError::NoBegin { line: i, name: name.to_string() }),
            },
            Some(Mark::Expect(items)) => pins.push(Pin {
                line: i,
                within: open.map(|(_, name)| name.to_string()),
                items: items.split_whitespace().map(PinItem::parse).collect(),
            }),
            Some(Mark::Other) => errors.push(MarkError::NotAMarker { line: i }),
        }
    }
    if let Some((begin, name)) = open {
        errors.push(MarkError::NoEnd { line: begin, name: name.to_string() });
    }
    errors.sort_by_key(MarkError::line);
    Scan { blocks, pins, errors, prefix: prefix.to_string() }
}

/// A pin item that does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinFault {
    NotNameNumber { item: String },
    NotWholeNumber { name: String, number: String },
    NoSuchCount { name: String, written: u64 },
    Moved { name: String, written: u64, now: u64 },
}

/// The faults of a pin against the counts, in item order. None for a pin that holds.
pub fn check_pin(pin: &Pin, count: &dyn Fn(&str) -> Option<u64>) -> Vec<PinFault> {
    let mut faults = Vec::new();
    for item in &pin.items {
        match item {
            PinItem::NotNameNumber { item } => faults.push(PinFault::NotNameNumber { item: item.clone() }),
            PinItem::NotWholeNumber { name, number } => {
                faults.push(PinFault::NotWholeNumber { name: name.clone(), number: number.clone() })
            }
            PinItem::Count { name, written } => match count(name) {
                None => faults.push(PinFault::NoSuchCount { name: name.clone(), written: *written }),
                Some(now) if now != *written => faults.push(PinFault::Moved { name: name.clone(), written: *written, now }),
                Some(_) => {}
            },
        }
    }
    faults
}

/// The text between a block's markers, as it stands.
pub fn block_text(lines: &[&str], block: &Block) -> String {
    lines[block.begin + 1..block.end].concat()
}

/// The document with each block's lines replaced by `body(name)`. None leaves the block as it stands. A non-empty body
/// without a final newline gets one. Lines outside blocks are kept byte for byte. `blocks` are in document order.
pub fn replace_blocks(doc: &str, blocks: &[Block], body: &dyn Fn(&str) -> Option<String>) -> String {
    let lines = lines_of(doc);
    let mut new = String::with_capacity(doc.len());
    let mut next = 0;
    for block in blocks {
        let Some(mut text) = body(&block.name) else { continue };
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        new.extend(lines[next..=block.begin].iter().copied());
        new.push_str(&text);
        next = block.end;
    }
    new.extend(lines[next..].iter().copied());
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(name: &str, begin: usize, end: usize) -> Block {
        Block { name: name.into(), begin, end }
    }

    #[test]
    fn a_block_and_a_pin_with_two_pairs() {
        let s = scan("x", "intro\n<!-- x:begin a -->\nold\n<!-- x:end a -->\n<!-- x:expect n=1 m=2 -->\n");
        assert_eq!(s.blocks, [block("a", 1, 3)]);
        assert_eq!(
            s.pins,
            [Pin {
                line: 4,
                within: None,
                items: vec![PinItem::Count { name: "n".into(), written: 1 }, PinItem::Count { name: "m".into(), written: 2 }]
            }]
        );
        assert!(s.errors.is_empty());
    }

    #[test]
    fn a_pin_inside_a_block_names_it() {
        let s = scan("x", "<!-- x:begin a -->\n<!-- x:expect n=1 -->\n<!-- x:end a -->\n");
        assert_eq!(s.pins[0].within.as_deref(), Some("a"));
        assert_eq!(s.pins[0].line, 1);
    }

    #[test]
    fn crlf_and_trailing_space_are_fine_and_names_are_any_non_space_run() {
        let s = scan("x", "<!-- x:begin Bad_Name -->  \r\n<!-- x:end Bad_Name -->\r\n");
        assert_eq!(s.blocks, [block("Bad_Name", 0, 1)]);
        assert!(s.errors.is_empty());
    }

    #[test]
    fn indented_and_upper_case_markers_are_ignored() {
        let s = scan("x", "  <!-- x:begin a -->\n<!-- X:begin a -->\n    <!-- x:oops -->\nprose <!-- x:begin a -->\n");
        assert_eq!(s, Scan { blocks: vec![], pins: vec![], errors: vec![], prefix: "x".into() });
    }

    #[test]
    fn near_misses_are_reported_even_without_the_closing_arrow() {
        let doc = "<!-- x:oops -->\n<!--x:begin a -->\n<!-- x:begin a\n<!-- x:begin -->\n<!-- x:begin a b -->\n<!-- x:expect -->\n<!--   x:end a-->\n";
        let s = scan("x", doc);
        let lines: Vec<usize> = s.errors.iter().map(MarkError::line).collect();
        assert_eq!(lines, [0, 1, 2, 3, 4, 5, 6]);
        assert!(s.errors.iter().all(|e| matches!(e, MarkError::NotAMarker { .. })));
    }

    #[test]
    fn nested_mismatched_unclosed_and_duplicate() {
        let s = scan("x", "<!-- x:begin a -->\n<!-- x:begin b -->\n<!-- x:end c -->\n<!-- x:end b -->\n<!-- x:end b -->\n");
        assert_eq!(
            s.errors,
            [
                MarkError::Nested { line: 1, name: "b".into(), open: "a".into() },
                MarkError::Mismatch { line: 2, name: "c".into(), open: "b".into() },
                MarkError::NoBegin { line: 4, name: "b".into() },
            ]
        );
        assert_eq!(s.blocks, [block("b", 1, 3)]);

        let s = scan("x", "text\n<!-- x:begin a -->\nbody\n");
        assert_eq!(s.errors, [MarkError::NoEnd { line: 1, name: "a".into() }]);

        let s = scan("x", "<!-- x:begin a -->\n<!-- x:end a -->\n<!-- x:begin a -->\n<!-- x:end a -->\n");
        assert_eq!(s.errors, [MarkError::Duplicate { line: 2, name: "a".into() }]);
    }

    #[test]
    fn errors_are_sorted_by_line_and_the_unclosed_one_stands_at_its_begin() {
        let s = scan("x", "<!-- x:begin a -->\n<!-- x:oops -->\n<!-- x:end b -->\n");
        let lines: Vec<usize> = s.errors.iter().map(MarkError::line).collect();
        assert_eq!(lines, [0, 1, 2]);
        assert!(matches!(s.errors[0], MarkError::NoEnd { .. }));
    }

    #[test]
    fn markers_and_pins_in_fenced_code_are_ignored() {
        let s = scan("x", "```\n<!-- x:begin a -->\n<!-- x:expect n=1 -->\n<!-- x:oops -->\n```\n");
        assert_eq!(s, Scan { blocks: vec![], pins: vec![], errors: vec![], prefix: "x".into() });
    }

    #[test]
    fn texts_of_each_kind() {
        let at = |e: MarkError| e.text("x");
        assert_eq!(
            at(MarkError::NotAMarker { line: 0 }),
            "a comment that begins x: must read <!-- x:begin NAME -->, <!-- x:end NAME --> or <!-- x:expect name=number -->"
        );
        assert_eq!(at(MarkError::NoEnd { line: 0, name: "a".into() }), "x:begin a is never closed");
        assert_eq!(at(MarkError::NoBegin { line: 0, name: "a".into() }), "x:end a has no open x:begin");
        assert_eq!(at(MarkError::Nested { line: 0, name: "b".into(), open: "a".into() }), "x:begin b is nested inside the open block a");
        assert_eq!(at(MarkError::Mismatch { line: 0, name: "b".into(), open: "a".into() }), "x:end b does not close the open block a");
        assert_eq!(at(MarkError::Duplicate { line: 0, name: "a".into() }), "block a is used twice");
    }

    #[test]
    fn a_scan_holds_its_prefix_and_writes_its_errors_with_it() {
        let s = scan("or", "<!-- or:end a -->\n");
        assert_eq!(s.prefix, "or");
        assert_eq!(s.errors, [MarkError::NoBegin { line: 0, name: "a".into() }]);
        assert_eq!(s.error_text(&s.errors[0]), "or:end a has no open or:begin");
    }

    #[test]
    fn pin_items_parse_each_shape() {
        assert_eq!(PinItem::parse("n=5"), PinItem::Count { name: "n".into(), written: 5 });
        assert_eq!(PinItem::parse("n=005"), PinItem::Count { name: "n".into(), written: 5 });
        assert_eq!(PinItem::parse("n"), PinItem::NotNameNumber { item: "n".into() });
        assert_eq!(PinItem::parse("=5"), PinItem::NotNameNumber { item: "=5".into() });
        assert_eq!(PinItem::parse("n=1x"), PinItem::NotWholeNumber { name: "n".into(), number: "1x".into() });
        assert_eq!(PinItem::parse("n=-1"), PinItem::NotWholeNumber { name: "n".into(), number: "-1".into() });
    }

    #[test]
    fn check_pin_names_each_fault_in_item_order_and_none_when_it_holds() {
        let count = |name: &str| match name {
            "n" => Some(5),
            _ => None,
        };
        let pin = |items: &[&str]| Pin { line: 0, within: None, items: items.iter().map(|s| PinItem::parse(s)).collect() };
        assert!(check_pin(&pin(&["n=5", "n=005"]), &count).is_empty());
        assert_eq!(
            check_pin(&pin(&["n", "=5", "n=1x", "q=3", "n=4", "n=-1"]), &count),
            [
                PinFault::NotNameNumber { item: "n".into() },
                PinFault::NotNameNumber { item: "=5".into() },
                PinFault::NotWholeNumber { name: "n".into(), number: "1x".into() },
                PinFault::NoSuchCount { name: "q".into(), written: 3 },
                PinFault::Moved { name: "n".into(), written: 4, now: 5 },
                PinFault::NotWholeNumber { name: "n".into(), number: "-1".into() },
            ]
        );
    }

    #[test]
    fn block_text_is_what_lies_between_the_markers() {
        let doc = "a\n<!-- x:begin k -->\nl1\nl2\n<!-- x:end k -->\n";
        let lines = lines_of(doc);
        assert_eq!(block_text(&lines, &block("k", 1, 4)), "l1\nl2\n");
    }

    #[test]
    fn replace_keeps_crlf_outside_adds_a_final_newline_empties_and_leaves() {
        let doc = "top\r\n<!-- x:begin a -->\r\nold\r\n<!-- x:end a -->\r\nmid\r\n<!-- x:begin b -->\nkeep\n<!-- x:end b -->\nend\r\n";
        let blocks = scan("x", doc).blocks;
        let out = replace_blocks(doc, &blocks, &|name| (name == "a").then(|| "new".to_string()));
        assert_eq!(out, "top\r\n<!-- x:begin a -->\r\nnew\n<!-- x:end a -->\r\nmid\r\n<!-- x:begin b -->\nkeep\n<!-- x:end b -->\nend\r\n");
        let out = replace_blocks(doc, &blocks, &|_| Some(String::new()));
        assert_eq!(out, "top\r\n<!-- x:begin a -->\r\n<!-- x:end a -->\r\nmid\r\n<!-- x:begin b -->\n<!-- x:end b -->\nend\r\n");
        assert_eq!(replace_blocks(doc, &blocks, &|_| None), doc);
        assert_eq!(replace_blocks(doc, &[], &|_| Some("z".into())), doc);
    }
}
