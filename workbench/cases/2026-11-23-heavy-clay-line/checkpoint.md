# Checkpoint: heavy clay line (2026-11-23; agreed by the author the same day)

## What has and has not been opened
- The data comes as two periods, before and after a Lean Six Sigma programme. Split **before the first look**: "before" is known, "after" is held back.
- Before (62 shift dates, 635 stops, 2025-09-22 to 2025-12-18): opened and explored.
- After (43 OEE rows, 540 stop rows, 2026-01-30 to 2026-04-03): only its shape has been read: rows, dates and the header line (`out/census-held-back-shape.csv`).
- What kind of held-back set this is: a later period of the same line, **after a programme meant to change it**. So a pattern that fails there may have been changed on purpose.

## Proposed unit
One shift date: the plant's OEE row for a date, beside that date's stops. Picture: `figures/a-what-a-shift-date-is.png`.

## What the before period shows (rehearsal, not a test)
Its 62 dates were cut in the middle; the first 31 played "earlier", the last 31 "later" (`scripts/10-rehearsal.R`).

| Question | Rehearsal result | File |
|---|---|---|
| Does the stop list agree with the OEE file on unplanned stop time, date by date? | on all 31 and all 31 dates | `out/rehearsal-h1.csv` |
| Is availability the biggest of the three OEE losses? | on 30 of 31 and 31 of 31 dates | `out/rehearsal-h2.csv` |
| Do the three leading stop reasons stay the leading ones? | they hold 76.3% of the later half's unplanned minutes | `out/rehearsal-h3.csv` |
| How much does OEE move with no programme at all? | between the two halves the median moves by -0.096 on single-shift dates, and by +0.157 on all dates | `out/rehearsal-h4-inside-before.csv` |

## Proposed hypotheses and rules
All four are judged on the after period.

**H1. The plant's OEE figure agrees with its own stop list.**
- Per shift date in both files: unplanned stop time summed from the stop list against the OEE file's, agreeing within 2% or one minute.
- Supported if they agree on at least 90% of dates and no date is in one file only; rejected if under 70%; otherwise cannot tell.

**H2. OEE is lost in availability, not in speed or quality.**
- Per shift date: which of the three losses (1 - availability, 1 - performance, 1 - quality) is the largest.
- Supported if availability is the largest on at least 90% of dates; rejected if under 70%; otherwise cannot tell.

**H3. What stopped the line before the programme still stops it after.**
- The three stop reasons with the most unplanned minutes before (mechanical failure, automation failure, manual brick handling), and their share of unplanned minutes after.
- Supported if at least 50%; rejected if under 30%; otherwise cannot tell.

**H4. OEE is higher after the programme.**
- Median OEE per shift date, after minus before, on dates with a planned time of 12 hours or less. The longer dates are left out because 7 to 8 of their hours are neither running nor a listed stop; the result on all dates is reported beside it.
- Supported if the difference is at least +0.10 and a rank-sum test gives p under 0.05; rejected if the difference is zero or negative; otherwise cannot tell.

**Could they fail?**
- H1 and H2 are expected to hold; a change in how the software is used could break H1.
- H3 can fail if the programme did its work on exactly those three reasons.
- H4 has no rehearsal and I have no expectation. The +0.10 line is the size of the movement seen inside the before period with no programme, so even "supported" would be weak evidence about the programme: there is no comparison line, the season differs, and the product mix is not controlled.

**What they cannot show.** That the programme caused any difference. Anything about stops under 3 minutes. Why the long dates carry unexplained hours.

## Question for you
Do you agree to the unit (one shift date), the split, and the four hypotheses and rules as written? If yes, I commit them and then open the after period.

**The author's answer (2026-11-23):** "agreed. commit". The unit, the split and the four rules stand as written above. The after period had been read only for its shape when this was committed.
