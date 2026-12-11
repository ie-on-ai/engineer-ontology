//! Time as the run log writes it: UTC, to the second, as `2026-12-08T10:15:30Z`. Dates are
//! worked out with Howard Hinnant's `days_from_civil` and `civil_from_days`, so no date crate is
//! needed.

const DAY: u64 = 86_400;

/// Whole seconds since the epoch, now.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// `secs` after the epoch as UTC text: `2026-12-08T10:15:30Z`.
pub fn utc_text(secs: u64) -> String {
    let (year, month, day) = civil_from_days((secs / DAY) as i64);
    let rest = secs % DAY;
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// The seconds after the epoch that `utc_text` wrote, or None for text it does not write.
pub fn secs_of(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    let marks = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':'), (19, b'Z')];
    let shaped = bytes.len() == 20
        && bytes.iter().enumerate().all(|(i, c)| marks.iter().find(|(at, _)| *at == i).map_or(c.is_ascii_digit(), |(_, mark)| c == mark));
    if !shaped {
        return None;
    }
    let number = |from: usize, to: usize| text[from..to].parse::<u64>().ok();
    let (year, month, day) = (number(0, 4)? as i64, number(5, 7)? as u32, number(8, 10)? as u32);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1..=12).contains(&month) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    // A day the month does not have comes back as another date.
    if days < 0 || civil_from_days(days) != (year, month, day) {
        return None;
    }
    Some(days as u64 * DAY + hour * 3600 + minute * 60 + second)
}

/// The date `days` after 1970-01-01, in the proleptic Gregorian calendar (Hinnant).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The days from 1970-01-01 to a date, in the proleptic Gregorian calendar (Hinnant).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let month = i64::from(month);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN: [(u64, &str); 4] = [
        (0, "1970-01-01T00:00:00Z"),
        (951_868_799, "2000-02-29T23:59:59Z"),
        (1_796_724_930, "2026-12-08T10:15:30Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
    ];

    #[test]
    fn utc_text_of_known_times() {
        for (secs, text) in KNOWN {
            assert_eq!(utc_text(secs), text);
        }
    }

    #[test]
    fn secs_of_reverses_utc_text() {
        for (secs, text) in KNOWN {
            assert_eq!(secs_of(text), Some(secs), "{text}");
        }
    }

    #[test]
    fn secs_of_refuses_what_utc_text_does_not_write() {
        for text in ["2026-13-01T00:00:00Z", "2026-12-08 10:15:30", "2026-12-08T10:15:30", "", "2026-12-08T24:00:00Z"] {
            assert_eq!(secs_of(text), None, "{text}");
        }
    }
}
