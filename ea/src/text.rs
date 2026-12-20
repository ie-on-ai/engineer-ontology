//! Plain text for a terminal: labelled parts and columns, on top of the wrapped lines of
//! `frame::text`, which are re-exported here.

use frame::text::end;
pub use frame::text::{WIDTH, counted, has_words, labelled, one_line, whole, wrap};

/// One line in the columns of the reproduce commands: `verify    fan-hum         1 file, ...`.
/// A line whose last column is empty ends with its second.
pub fn line(first: &str, second: &str, rest: &str) -> String {
    format!("{first:<9} {second:<15} {rest}").trim_end().to_string() + "\n"
}

/// Items in words: `a`, `a and b`, `a, b and c`.
pub fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A whole number with its thousands parted by commas: `1234567` is `1,234,567`.
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// One labelled line whose value is several parts, four spaces apart. A part that does not fit
/// the line goes to the next, under the value; no part is split unless it is longer than a line.
pub fn labelled_parts(label: &str, parts: &[String]) -> String {
    let first = format!("  {label:<13} ");
    let under = " ".repeat(first.chars().count());
    let mut out = String::new();
    let mut line = first;
    let mut width = under.len();
    let mut on_line = 0;
    for part in parts.iter().map(|part| part.trim()).filter(|part| !part.is_empty()) {
        let length = part.chars().count();
        if on_line > 0 && width + 4 + length > WIDTH {
            end(&mut out, &line);
            (line, width, on_line) = (under.clone(), under.len(), 0);
        }
        if on_line == 0 && width + length > WIDTH {
            // Longer than a line: wrapped on lines of its own.
            out.push_str(&wrap(part, &line, &under));
            line = under.clone();
            continue;
        }
        if on_line > 0 {
            line.push_str("    ");
            width += 4;
        }
        line.push_str(part);
        width += length;
        on_line += 1;
    }
    if on_line > 0 || out.is_empty() {
        end(&mut out, &line);
    }
    out
}

/// Rows in columns: each column as wide as its longest cell, two spaces apart. The last cell of
/// a row widens no column, so a short row may end in a remark of any length.
pub fn columns(rows: &[Vec<String>], indent: &str) -> String {
    let widths = widths(rows.iter().map(Vec::as_slice));
    rows.iter().map(|row| in_columns(row, &widths, indent)).collect()
}

/// The width of each column: its longest cell, the last cell of each row left out.
fn widths<'a>(rows: impl Iterator<Item = &'a [String]>) -> Vec<usize> {
    let mut widths: Vec<usize> = Vec::new();
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(row.len().saturating_sub(1)) {
            if widths.len() <= i {
                widths.resize(i + 1, 0);
            }
            widths[i] = widths[i].max(cell.chars().count());
        }
    }
    widths
}

/// One row: every cell but the last filled to its column's width, then two spaces.
fn in_columns(row: &[String], widths: &[usize], indent: &str) -> String {
    let mut line = indent.to_string();
    for (i, cell) in row.iter().enumerate() {
        line.push_str(cell);
        if i + 1 < row.len() {
            let fill = widths.get(i).copied().unwrap_or(0).saturating_sub(cell.chars().count());
            line.push_str(&" ".repeat(fill + 2));
        }
    }
    let mut out = String::new();
    end(&mut out, &line);
    out
}

/// Rows in columns, each with its text under it, four spaces further in and wrapped. A row
/// without text has none.
pub fn rows(rows: &[(Vec<String>, String)], indent: &str) -> String {
    let widths = widths(rows.iter().map(|(cells, _)| cells.as_slice()));
    let under = format!("{indent}    ");
    rows.iter()
        .map(|(cells, text)| {
            let row = in_columns(cells, &widths, indent);
            if text.trim().is_empty() { row } else { row + &wrap(text, &under, &under) }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_in_words() {
        let words = |items: &[&str]| and_list(&items.iter().map(|item| item.to_string()).collect::<Vec<_>>());
        assert_eq!(words(&["a"]), "a");
        assert_eq!(words(&["a", "b"]), "a and b");
        assert_eq!(words(&["a", "b", "c"]), "a, b and c");
    }

    /// About `n` characters of four-letter words.
    fn words(n: usize) -> String {
        "word ".repeat(n / 5).trim_end().to_string()
    }

    fn row(cells: &[&str]) -> Vec<String> {
        cells.iter().map(|cell| cell.to_string()).collect()
    }

    #[test]
    fn parts_stand_four_spaces_apart() {
        let parts = |parts: &[&str]| -> Vec<String> { parts.iter().map(|part| part.to_string()).collect() };
        assert_eq!(
            labelled_parts("question 2", &parts(&["faults in service", "held back by time"])),
            "  question 2    faults in service    held back by time\n"
        );
        assert_eq!(
            labelled_parts("questions 3, 5", &parts(&["faults none", "held back none"])),
            "  questions 3, 5 faults none    held back none\n"
        );
        assert_eq!(labelled_parts("question 2", &parts(&["held back by time"])), "  question 2    held back by time\n");
        assert_eq!(labelled_parts("question 2", &[]), "  question 2\n");
    }

    #[test]
    fn a_part_that_does_not_fit_goes_under_the_value() {
        let first = format!("faults {}", words(60));
        let second = format!("held back {}", words(40));
        assert_eq!(
            labelled_parts("question 2", &[first.clone(), second.clone()]),
            format!("  question 2    {first}\n                {second}\n")
        );
        // A part longer than a line is wrapped on lines of its own.
        let long = words(150);
        let text = labelled_parts("question 2", &["faults none".to_string(), long]);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "  question 2    faults none", "{text}");
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[1..].iter().all(|line| line.starts_with("                word") && line.chars().count() <= WIDTH), "{text}");
    }

    #[test]
    fn columns_are_as_wide_as_their_longest_cell() {
        let rows = [row(&["a", "bbb", "c"]), row(&["aaaa", "b", ""])];
        assert_eq!(columns(&rows, ""), "a     bbb  c\naaaa  b\n");
        assert_eq!(columns(&rows, "  "), "  a     bbb  c\n  aaaa  b\n");
        assert_eq!(columns(&[], "  "), "");
    }

    #[test]
    fn columns_are_counted_in_characters() {
        let rows = [row(&["°C", "x"]), row(&["abc", "y"])];
        assert_eq!(columns(&rows, ""), "°C   x\nabc  y\n");
        // A no-break space is written as a plain space.
        assert_eq!(columns(&[row(&["40\u{a0}°C", "oil"])], ""), "40 °C  oil\n");
    }

    #[test]
    fn the_last_cell_of_a_row_widens_no_column() {
        let rows = [row(&["oven-a", "not read by a closed case"]), row(&["press-a", "1 case", "open"])];
        assert_eq!(columns(&rows, ""), "oven-a   not read by a closed case\npress-a  1 case  open\n");
    }

    #[test]
    fn a_row_carries_its_text_under_it() {
        let rows = [(row(&["a", "b"]), "some text".to_string()), (row(&["aaa", "b"]), String::new())];
        assert_eq!(super::rows(&rows, "  "), "  a    b\n      some text\n  aaa  b\n");

        let long = [(row(&["a"]), words(150))];
        let text = super::rows(&long, "  ");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[1..].iter().all(|line| line.starts_with("      word") && line.chars().count() <= WIDTH), "{text}");
    }
}
