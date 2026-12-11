//! The little of Markdown the tools need: fenced code, ATX headings and GitHub-style anchors.
//! Lines are taken as already split, with or without their line ends; nothing here reads a file.

/// For each line, whether it lies inside fenced code. The two fence lines count as inside.
///
/// A fence opens on a line that begins with three or more backticks, or three or more tildes.
/// What follows on that line names a language; after backticks it holds no backtick, or the line
/// is inline code and opens nothing. The fence closes on the next line that holds its own
/// character and nothing else, at least as many times as it opened with. So a longer fence can
/// show a shorter one, and a fence line that goes on is part of what is quoted.
pub fn in_fences<S: AsRef<str>>(lines: &[S]) -> Vec<bool> {
    let mut open: Option<(char, usize)> = None;
    lines
        .iter()
        .map(|line| {
            let start = line.as_ref().trim_start();
            match open {
                Some((mark, length)) => {
                    if closes(start, mark, length) {
                        open = None;
                    }
                    true
                }
                None => {
                    open = opens(start);
                    open.is_some()
                }
            }
        })
        .collect()
}

/// The fence that a line opens: its character, and how many of it.
fn opens(start: &str) -> Option<(char, usize)> {
    let mark = start.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let length = run(start, mark);
    let named = &start[length..];
    (length >= 3 && !(mark == '`' && named.contains('`'))).then_some((mark, length))
}

/// Whether a line closes a fence that opened with `length` times `mark`.
fn closes(start: &str, mark: char, length: usize) -> bool {
    let closing = run(start, mark);
    closing >= length && start[closing..].trim().is_empty()
}

/// How many times `mark` stands at the start. Both marks are one byte long, so the count is also
/// where the rest of the line begins.
fn run(start: &str, mark: char) -> usize {
    start.chars().take_while(|c| *c == mark).count()
}

/// The text of every ATX heading outside fences: 1 to 6 `#` followed by a space or the end of the line, then the
/// text with an optional closing run of `#` (preceded by a space) removed, trimmed.
pub fn headings<S: AsRef<str>>(lines: &[S]) -> Vec<String> {
    let mask = in_fences(lines);
    let mut out = Vec::new();
    for (l, in_code) in lines.iter().zip(mask) {
        if in_code {
            continue;
        }
        let t = l.as_ref().trim_start();
        let hashes = t.chars().take_while(|&c| c == '#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let rest = &t[hashes..];
        if !rest.is_empty() && !rest.starts_with(' ') {
            continue;
        }
        let rest = rest.trim();
        let body = rest.trim_end_matches('#');
        let text = if body.len() == rest.len() {
            rest
        } else if body.is_empty() {
            ""
        } else if body.ends_with(' ') {
            body.trim_end()
        } else {
            rest
        };
        out.push(text.to_string());
    }
    out
}

/// GitHub's anchor for a heading: lower case, keep alphanumerics, `-`, `_` and spaces, drop the rest,
/// then each space becomes `-` (no collapsing; the heading is trimmed first).
pub fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|&c| c.is_alphanumeric() || c == '-' || c == '_' || c == ' ')
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// `sec6`, `sec6.1`, `sec6.1.2`: the section number, or None when the anchor has another form.
fn sec_number(anchor: &str) -> Option<&str> {
    let n = anchor.strip_prefix("sec")?;
    let ok = !n.is_empty() && n.split('.').all(|g| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit()));
    ok.then_some(n)
}

/// True if the anchor is `secN[.N...]` and some heading starts with that number (after an optional leading `§` or
/// `Section`), or if the anchor equals a heading's GitHub slug (a repeated slug gets `-1`, `-2`, ... in order).
pub fn anchor_resolves(headings: &[String], anchor: &str) -> bool {
    if anchor.is_empty() {
        return false;
    }
    if let Some(num) = sec_number(anchor) {
        for h in headings {
            let h = h.trim_start();
            let h = if let Some(r) = h.strip_prefix('§') {
                r
            } else if h.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("section")) {
                &h[7..]
            } else {
                h
            };
            if let Some(r) = h.trim_start().strip_prefix(num) {
                if r.chars().next().is_none_or(|c| !c.is_ascii_digit()) {
                    return true;
                }
            }
        }
    }
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for h in headings {
        let base = slug(h);
        let n = seen.entry(base.clone()).or_insert(0);
        let full = if *n == 0 { base } else { format!("{base}-{n}") };
        *n += 1;
        if full == anchor {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(text: &str) -> Vec<bool> {
        in_fences(&text.lines().collect::<Vec<_>>())
    }

    #[test]
    fn lines_with_their_line_ends_give_the_same_answer() {
        let lines: Vec<&str> = "a\n```\nb\n```\nc".split_inclusive('\n').collect();
        assert_eq!(in_fences(&lines), [false, true, true, true, false]);
    }

    #[test]
    fn lines_between_two_fences_are_inside() {
        assert_eq!(flags("a\n```\nb\n```\nc"), [false, true, true, true, false]);
    }

    #[test]
    fn a_fence_closes_only_on_its_own_kind() {
        assert_eq!(flags("~~~markdown\n```\nb\n```\n~~~\nc"), [true, true, true, true, true, false]);
    }

    #[test]
    fn a_fence_may_be_indented_and_may_name_a_language() {
        assert_eq!(flags("- item\n  ```json\n  {}\n  ```\nafter"), [false, true, true, true, false]);
    }

    #[test]
    fn a_longer_fence_holds_a_shorter_one() {
        assert_eq!(flags("````markdown\n```\nb\n```\n````\nc"), [true, true, true, true, true, false]);
    }

    #[test]
    fn a_fence_line_that_goes_on_does_not_close() {
        assert_eq!(flags("```\n```rust\nb\n```\nc"), [true, true, true, true, false]);
    }

    #[test]
    fn a_closing_fence_may_be_longer_than_its_opening() {
        assert_eq!(flags("```\na\n`````\nb"), [true, true, true, false]);
    }

    #[test]
    fn inline_code_at_the_start_of_a_line_opens_nothing() {
        assert_eq!(flags("```a``` and more\nb"), [false, false]);
    }

    #[test]
    fn a_fence_that_never_closes_runs_to_the_end() {
        assert_eq!(flags("a\n```\nb\nc"), [false, true, true, true]);
    }

    #[test]
    fn slug_cases() {
        assert_eq!(slug("The Rule (A): 한글, x_y-z!"), "the-rule-a-한글-x_y-z");
        assert_eq!(slug("  6. Something  "), "6-something");
        assert_eq!(slug("a  b"), "a--b");
    }

    #[test]
    fn headings_and_anchors() {
        let l = ["# One", "#Not", "  ## Two ##", "###", "####### seven", "```", "# in fence", "```", "###### Six #", "# C#"];
        assert_eq!(headings(&l), vec!["One", "Two", "", "Six", "C#"]);
        let h: Vec<String> = vec!["6. A".into(), "Same".into(), "Same".into()];
        assert!(anchor_resolves(&h, "sec6") && anchor_resolves(&h, "same-1") && anchor_resolves(&h, "6-a"));
        assert!(!anchor_resolves(&h, "sec") && !anchor_resolves(&h, "sec6.") && !anchor_resolves(&h, "sec7"));
        assert!(!anchor_resolves(&["".to_string(), "🙂".to_string()], ""));
    }
}
