//! Chance and the decision rule of the look-up's rehearsal. A look-up is compared with a blind
//! pick of the same size; each case is marked better, worse or even; the marks are judged by an
//! exact one-sided 5% sign test. Every decision is made in integers; decimals are only printed.

/// How one case did against a blind pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Better,
    Worse,
    Even,
}

impl Mark {
    /// The word printed for the mark.
    pub fn word(self) -> &'static str {
        match self {
            Mark::Better => "better",
            Mark::Worse => "worse",
            Mark::Even => "even",
        }
    }
}

/// Marks `found` of `picked` shown, against `having` of `total` that a blind pick would meet:
/// `found / picked` against `having / total`, cross-multiplied, so that no division decides.
pub fn mark(found: u64, picked: u64, having: u64, total: u64) -> Mark {
    let (left, right) = (found * total, having * picked);
    match left.cmp(&right) {
        std::cmp::Ordering::Greater => Mark::Better,
        std::cmp::Ordering::Less => Mark::Worse,
        std::cmp::Ordering::Equal => Mark::Even,
    }
}

/// What a blind pick of `picked` out of `total` would find when `having` of the `total` have it,
/// `having * picked / total`, with two decimals. A `total` of 0 gives `0.00`.
pub fn by_chance(having: u64, picked: u64, total: u64) -> String {
    if total == 0 {
        return "0.00".to_string();
    }
    let hundredths = (having as u128 * picked as u128 * 100 + total as u128 / 2) / total as u128;
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

/// The most cases decided that [`cutoff`] works out: past it the sums would leave `u128`.
pub const MOST_DECIDED: u32 = 120;

/// The least number of better cases, out of `decided` better or worse, that an exact one-sided
/// 5% sign test accepts: the least `b` with `20 * (the cases with b or more better) <= 2^decided`.
/// `None` when no `b` up to `decided` does, and when `decided` is over [`MOST_DECIDED`].
pub fn cutoff(decided: u32) -> Option<u32> {
    if decided > MOST_DECIDED {
        return None;
    }
    // binomials[x] = C(decided, x), by the row of Pascal's triangle.
    let mut binomials = vec![0u128; decided as usize + 1];
    binomials[0] = 1;
    for row in 1..=decided as usize {
        for x in (1..=row).rev() {
            binomials[x] += binomials[x - 1];
        }
    }
    let whole = 1u128 << decided;
    let mut tail = 0u128;
    let mut least = None;
    for b in (0..=decided).rev() {
        tail += binomials[b as usize];
        if tail * 20 <= whole {
            least = Some(b);
        } else {
            break;
        }
    }
    least
}

/// What the marks of one count come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Helps,
    DoesNotHelp,
    CannotTell,
}

impl Outcome {
    /// The words printed for the outcome.
    pub fn words(self) -> &'static str {
        match self {
            Outcome::Helps => "helps",
            Outcome::DoesNotHelp => "does not help",
            Outcome::CannotTell => "cannot tell",
        }
    }
}

/// The rule fixed in advance: helps when the better cases reach the cutoff of the decided ones;
/// does not help when at least 10 are decided and better is no more than worse; else cannot tell.
pub fn outcome(better: u32, worse: u32) -> Outcome {
    let decided = better + worse;
    if cutoff(decided).is_some_and(|c| better >= c) {
        Outcome::Helps
    } else if decided >= 10 && better <= worse {
        Outcome::DoesNotHelp
    } else {
        Outcome::CannotTell
    }
}

/// The tallies of one count: better, worse, even.
#[derive(Default)]
pub struct Tally {
    pub better: u32,
    pub worse: u32,
    pub even: u32,
}

impl Tally {
    pub fn add(&mut self, mark: Mark) {
        match mark {
            Mark::Better => self.better += 1,
            Mark::Worse => self.worse += 1,
            Mark::Even => self.even += 1,
        }
    }

    /// The summary line, with the units not scored in the count.
    pub fn summary(&self, not_scored: usize) -> String {
        summary(self.better, self.worse, self.even, not_scored as u32)
    }
}

/// The last line of a count: the four tallies, the outcome, and the cutoff it was judged by.
pub fn summary(better: u32, worse: u32, even: u32, not_scored: u32) -> String {
    let decided = better + worse;
    let basis = match cutoff(decided) {
        Some(c) => format!("needs {c} of {decided}"),
        None if decided > MOST_DECIDED => format!("more than {MOST_DECIDED} decided: not worked out"),
        None => "too few decided to show it".to_string(),
    };
    format!("better {better}, worse {worse}, even {even}, not scored {not_scored}: {} ({basis})", outcome(better, worse).words())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cutoffs() {
        for (t, c) in [
            (0, None),
            (3, None),
            (4, None),
            (5, Some(5)),
            (6, Some(6)),
            (10, Some(9)),
            (20, Some(15)),
            (23, Some(16)),
            (25, Some(18)),
            (30, Some(20)),
            (121, None),
        ] {
            assert_eq!(cutoff(t), c, "t = {t}");
        }
    }
    #[test]
    fn marks() {
        assert_eq!(mark(2, 3, 2, 5), Mark::Better);
        assert_eq!(mark(0, 3, 1, 5), Mark::Worse);
        assert_eq!(mark(2, 5, 2, 5), Mark::Even);
        assert_eq!(mark(0, 4, 0, 5), Mark::Even);
        assert_eq!(mark(2, 4, 3, 5), Mark::Worse);
    }
    #[test]
    fn outcomes() {
        assert_eq!(outcome(20, 10), Outcome::Helps);
        assert_eq!(outcome(19, 11), Outcome::CannotTell);
        assert_eq!(outcome(5, 5), Outcome::DoesNotHelp);
        assert_eq!(outcome(4, 6), Outcome::DoesNotHelp);
        assert_eq!(outcome(4, 5), Outcome::CannotTell);
        assert_eq!(outcome(2, 2), Outcome::CannotTell);
        assert_eq!(outcome(6, 0), Outcome::Helps);
        assert_eq!(outcome(0, 0), Outcome::CannotTell);
    }
    #[test]
    fn summaries_and_decimals() {
        assert_eq!(summary(5, 1, 0, 1), "better 5, worse 1, even 0, not scored 1: cannot tell (needs 6 of 6)");
        assert_eq!(summary(2, 1, 3, 1), "better 2, worse 1, even 3, not scored 1: cannot tell (too few decided to show it)");
        assert_eq!(summary(6, 0, 0, 1), "better 6, worse 0, even 0, not scored 1: helps (needs 6 of 6)");
        assert_eq!(
            summary(100, 21, 0, 0),
            "better 100, worse 21, even 0, not scored 0: cannot tell (more than 120 decided: not worked out)"
        );
        assert_eq!(by_chance(2, 3, 5), "1.20");
        assert_eq!(by_chance(1, 2, 5), "0.40");
        assert_eq!(by_chance(1, 2, 0), "0.00");
    }
}
