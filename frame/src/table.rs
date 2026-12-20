//! Markdown table rows, in the two styles the tools have kept.

/// How a row is written where the two tools differ.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Write a backslash in a cell as two, before the bars are escaped.
    pub escape_backslash: bool,
    /// An empty cell is one space between its bars (`| |`) and not two (`|  |`).
    pub empty_is_one_space: bool,
}

/// Backslashes kept as written, an empty cell one space wide.
pub const PLAIN: Style = Style { escape_backslash: false, empty_is_one_space: true };

/// Backslashes doubled, an empty cell two spaces wide: the style of the generated tables that
/// `books` writes.
pub const ESCAPED: Style = Style { escape_backslash: true, empty_is_one_space: false };

/// Text as a table cell holds it: on one line (each run of white space one space, none at the
/// ends), a `\` doubled first when the style asks, and a `|` written `\|`.
pub fn cell(text: &str, style: Style) -> String {
    let one_line = text.split_whitespace().collect::<Vec<&str>>().join(" ");
    let text = if style.escape_backslash { one_line.replace('\\', "\\\\") } else { one_line };
    text.replace('|', "\\|")
}

/// One table row, ending in a line feed: `| a | b |`.
pub fn row<S: AsRef<str>>(cells: &[S], style: Style) -> String {
    let cells: Vec<String> = cells
        .iter()
        .map(|text| {
            let text = cell(text.as_ref(), style);
            match (text.is_empty(), style.empty_is_one_space) {
                (true, true) => " ".to_string(),
                (true, false) => "  ".to_string(),
                (false, _) => format!(" {text} "),
            }
        })
        .collect();
    format!("|{}|\n", cells.join("|"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_kept_on_one_line_and_its_bars_are_escaped() {
        assert_eq!(cell("  2 years | 3 shifts,\n  day and night ", PLAIN), "2 years \\| 3 shifts, day and night");
    }

    #[test]
    fn an_empty_cell_is_one_space_wide() {
        assert_eq!(row(&["a".to_string(), String::new(), " ".to_string(), "b".to_string()], PLAIN), "| a | | | b |\n");
    }

    #[test]
    fn escaped_style_escapes_backslashes_before_bars() {
        assert_eq!(row(&["a \\| b", "lone \\ slash"], ESCAPED), "| a \\\\\\| b | lone \\\\ slash |\n");
    }

    #[test]
    fn escaped_style_empty_cell_is_two_spaces_wide() {
        assert_eq!(row(&["a", "", "b"], ESCAPED), "| a |  | b |\n");
    }

    #[test]
    fn escaped_style_keeps_a_cell_on_one_line_and_escapes_a_bar() {
        assert_eq!(row(&["a\nb", "c|d"], ESCAPED), "| a b | c\\|d |\n");
    }

    #[test]
    fn plain_style_keeps_backslashes() {
        assert_eq!(row(&["a\\b"], PLAIN), "| a\\b |\n");
    }
}
