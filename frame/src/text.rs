//! Plain text for a terminal: wrapped lines, labelled lines, counted nouns, and words to look for.
//! Width is counted in characters, no word is split, and no line ends in a space.
//! Words that belong together, as a number and its noun do, are held with `whole`: a line breaks
//! before them or after them, and not between them.

/// The most characters on a line.
pub const WIDTH: usize = 100;

/// `text` in lines of at most `WIDTH` characters: `first` before the first line and `rest`
/// before the others, a line feed after each. A word longer than a line shares it with no other,
/// and so do words held together that are longer than a line.
pub fn wrap(text: &str, first: &str, rest: &str) -> String {
    let mut out = String::new();
    let mut line = first.to_string();
    let mut width = first.chars().count();
    let mut words = 0;
    // A line may break at any white space but the one that holds words together.
    for word in text.split(|c: char| c.is_whitespace() && c != HELD) {
        // Words that are held go as one word, a plain space between them and none around them.
        let word = word.split(HELD).filter(|part| !part.is_empty()).collect::<Vec<&str>>().join(" ");
        if word.is_empty() {
            continue;
        }
        let length = word.chars().count();
        if words > 0 && width + 1 + length > WIDTH {
            end(&mut out, &line);
            line = rest.to_string();
            width = rest.chars().count();
            words = 0;
        }
        if words > 0 {
            line.push(' ');
            width += 1;
        }
        line.push_str(&word);
        width += length;
        words += 1;
    }
    end(&mut out, &line);
    out
}

/// Ends a line: nothing is left at its end but the line feed, and what held words together is
/// written as the plain space it stands for. It is public so that `ea`'s columns can end their
/// lines the same way.
pub fn end(out: &mut String, line: &str) {
    out.extend(line.trim_end().chars().map(|c| if c == HELD { ' ' } else { c }));
    out.push('\n');
}

/// One labelled line: two spaces, the label in 13 columns, a space, the value. A value that
/// passes the width goes on under itself.
pub fn labelled(label: &str, value: &str) -> String {
    let first = format!("  {label:<13} ");
    wrap(value, &first, &" ".repeat(first.chars().count()))
}

/// What stands for the space between words that are held together: a no-break space. It is
/// never written: `wrap` and the columns put a plain space in its place.
pub const HELD: char = '\u{a0}';

/// `text` on one line, as words that stay together when `wrap` breaks a line. It is for text
/// that goes through this module's layouts, which write it with plain spaces.
pub fn whole(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(&HELD.to_string())
}

/// Text on one line: every run of white space is one space, and there is none at either end.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// The words of a text: it is split at every character that is not a letter or a digit, and
/// lowercased.
fn words_of(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

/// Whether every word of `words` fits a word of `text` that begins with it: in any order,
/// whatever the case of the letters. Both are split as `words_of` does, so `press-` is the word
/// `press`, and `(kHz)` in a text is the word `khz`. A typed word is not found inside a longer
/// word. No typed words are found in any text.
pub fn has_words(text: &str, words: &str) -> bool {
    let text = words_of(text);
    words_of(words).iter().all(|word| text.iter().any(|found| found.starts_with(word.as_str())))
}

/// A number with its noun: `no closed case`, `1 closed case`, `3 closed cases`.
pub fn counted(n: usize, one: &str, many: &str) -> String {
    match n {
        0 => format!("no {one}"),
        1 => format!("1 {one}"),
        _ => format!("{n} {many}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// About `n` characters of four-letter words.
    fn words(n: usize) -> String {
        "word ".repeat(n / 5).trim_end().to_string()
    }

    #[test]
    fn words_that_are_held_go_to_the_next_line_together() {
        // After 92 characters "cannot" still fits the line, and "tell" does not.
        let start = "x".repeat(92);
        assert_eq!(wrap(&format!("{start} cannot tell"), "", "  "), format!("{start} cannot\n  tell\n"));
        assert_eq!(wrap(&format!("{start} {}", whole("cannot tell")), "", "  "), format!("{start}\n  cannot tell\n"));
    }

    #[test]
    fn a_whole_text_is_put_on_one_line_first() {
        assert_eq!(wrap(&whole(" a  b\nc "), "- ", ""), "- a b c\n");
    }

    #[test]
    fn no_break_spaces_at_odd_places_leave_single_spaces() {
        // Before a word, in a run, alone between two spaces, and after the last word.
        assert_eq!(wrap("a \u{a0}b\u{a0}\u{a0}c \u{a0} d\u{a0}", "", ""), "a b c d\n");
    }

    #[test]
    fn a_no_break_space_is_written_as_a_plain_space() {
        assert_eq!(wrap("40\u{a0}°C in the oil", "", ""), "40 °C in the oil\n");
    }

    #[test]
    fn a_long_value_wraps_under_itself() {
        let text = labelled("review", &words(150));
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert_eq!(lines[0].chars().count(), 100, "{text}");
        assert!(lines[0].starts_with("  review        word word"), "{text}");
        assert!(lines[1].starts_with("                word word"), "{text}");
        assert!(text.ends_with("word\n"), "{text}");
    }

    #[test]
    fn a_word_longer_than_the_line_stands_alone() {
        let long = "x".repeat(120);
        assert_eq!(wrap(&format!("start {long} end"), "- ", "  "), format!("- start\n  {long}\n  end\n"));
        assert_eq!(wrap(&long, "- ", "  "), format!("- {long}\n"));
    }

    #[test]
    fn width_is_counted_in_characters() {
        // 84 characters in 152 bytes: with the 16 columns before them they fill the line.
        let value = "éééé ".repeat(17).trim_end().to_string();
        assert_eq!(labelled("data", &value), format!("  data          {value}\n"));
        assert_eq!(labelled("data", &format!("{value} é")), format!("  data          {value}\n                é\n"));
    }

    #[test]
    fn a_label_longer_than_its_column() {
        assert_eq!(labelled("questions 3, 5", "x"), "  questions 3, 5 x\n");
        let text = labelled("questions 3, 5", &words(150));
        assert!(text.lines().nth(1).unwrap().starts_with("                 word"), "{text}");
        assert!(text.lines().all(|line| line.chars().count() <= WIDTH), "{text}");
    }

    #[test]
    fn white_space_in_a_value_is_one_space() {
        assert_eq!(labelled("data", "one\n  two\tthree  "), "  data          one two three\n");
    }

    #[test]
    fn an_empty_value_leaves_no_space_behind() {
        assert_eq!(labelled("data", ""), "  data\n");
        assert_eq!(wrap("", "", ""), "\n");
    }

    #[test]
    fn every_word_must_be_found() {
        assert!(has_words("The Air Production Unit", "unit air"));
        assert!(!has_words("The Air Production Unit", "unit oil"));
        assert!(!has_words("two compressors", "PRESS"));
        assert!(has_words("two compressors", "COMPRESS"));
        assert!(!has_words("The Air Production Unit", "ion"));
        assert!(has_words("press-a", "press-"));
        assert!(has_words("fast (kHz)", "khz"));
        assert!(has_words("oven-a", "a"));
        assert!(has_words("anything", ""));
        assert!(has_words("", "  "));
        assert!(!has_words("", "air"));
    }

    #[test]
    fn nouns_are_counted() {
        assert_eq!(counted(0, "closed case", "closed cases"), "no closed case");
        assert_eq!(counted(1, "closed case", "closed cases"), "1 closed case");
        assert_eq!(counted(3, "closed case", "closed cases"), "3 closed cases");
    }
}
