# Checkpoint: metro train compressor (MetroPT-3)

For the author, 2026-11-23. Nothing has been tested. Two things need your answer: the unit (section 3) and the hypotheses (section 4). Numbers are from `out/`; detail is in `case.org`.

## 1. What the data is, and what it misses

- **The compressor of a metro train in service**, seven months of 2020, 15 named signals with units and meanings. Terms: CC BY 4.0.
- **This case can start from the machine.** The description says what each signal is and how the unit works: it goes under load when pressure falls to about 8.2 bar, pumps to about 10 bar, then rests.
- **The operator's own failure reports:** four air leaks, each with a window, three with a maintenance date.
- **What is missing:** whether the train was in service on a given day, and any other maintenance. The record has 160 gaps of more than an hour, the longest 48 hours; 191 of 212 days have at least 12 hours of record.

## 2. What was not documented, and what I inferred

| Item | Meaning | Basis |
|---|---|---|
| The file is every tenth reading | rows are 10 s apart, not 1 s as documented | index steps by 10; row count is a tenth of the documented one |
| Under load | motor current of 5 A or more | the description's bands; the outlet-valve signal agrees in 98.1% of those rows |
| Second failure's maintenance date | 30 May, not "30Apr" as written | a maintenance a month before the failure cannot belong to it |

## 3. Proposed unit: the load cycle

> One stretch under load and the rest that follows, until the next load starts.

![45 minutes on 2020-02-10](figures/a-load-cycle.png)

- 12,500 cycles. A typical one: 129 s under load, then 1,050 s of rest before the next (medians).
- Loads start at a median panel pressure of 8.10 bar and reach 10.11 bar, which matches the description.
- **Why this unit suits the question.** In the picture, pressure falls slowly during the rest. An air leak should make it fall faster, so the rest gets shorter and the compressor spends more of its time under load. Both can be measured per day.

**Question for you:** is the load cycle the right unit, and does that reasoning match how you would expect a leak to show?

## 4. Proposed hypotheses, written before looking at the failure windows

What I have seen: the overall census, the cycle table above, one 45-minute window in February, and the under-load share per month (which is highest in June, the month of the longest reported failure). I have **not** looked at any failure window or the days around them. No figure or table in the case shows them.

Definitions for all three:
- **Usable day:** at least 12 hours of record.
- **Window days:** the usable days that overlap a failure's reported window.
- **Baseline days:** the usable days from 16 to 3 days before the window's first day, leaving out days inside an earlier failure's window or within 2 days after its maintenance.
- **Quiet days:** usable days more than 7 days from any failure window or maintenance date.

| # | Statement | If true we will see | If false |
|---|---|---|---|
| H1 | During a reported leak the compressor works more | in at least 3 of 4 failures, the under-load share on the window days is at least 1.5 times the baseline median | in at most 1 of 4 |
| H2 | During a reported leak the rest between loads is shorter | in at least 3 of 4, the median rest time on the window days is at most two thirds of the baseline median | in at most 1 of 4 |
| H3 | A simple daily watch would have warned beforehand, without many false alerts | the alert (a day's under-load share above the median plus 3 MAD of the previous 14 usable days) fires on at least one of the 3 days before the window's first day in at least 3 of 4 failures, **and** on at most 5% of quiet days | it warns for at most 1 of 4, or fires on more than 20% of quiet days |

Anything between is "cannot tell". A failure with no usable window day or fewer than 5 baseline days is not judged, and with fewer than 3 judged failures the verdict is "cannot tell".

**Could these fail?** Yes. The leak might be too small to move a daily share; the watch might fire on ordinary busy days. Four failures is also very few: 3 of 4 is a low bar by count, which is why H3 carries the false-alert part.

**My recommendations:**
- Agree the three as written and test them. They are blind, which only the SCANIA usage test has been so far.
- Report "warned n days ahead" per failure as a description next to H3, since with four failures no lead-time claim can be made.

## 5. Questions only you can answer

| Question | Why the data cannot answer it |
|---|---|
| Is a daily watch the right grain for an operator, or would they act within the shift? | it is a question of practice; the data supports either |
| Is 3 of 4 an acceptable bar with only four reported failures? | a judgement on how much four events can carry |

## 6. What looked odd in the data

- The documented sampling rate and row count are ten times what the file holds.
- In the source's failure table, the second row is numbered #1 again and its maintenance is dated "30Apr".
- The under-load share by month ranges from 5.9% in February to 27.0% in June (`out/census-months.csv`).

## 7. The author's answers (2026-11-23)

The author agreed: the load cycle as the unit, and the three hypotheses with their rules as written in section 4. No failure window had been looked at when the rules were fixed.

## 8. A finer grain: the hourly watch (rule fixed 2026-11-23, before any hourly value was computed)

The author said to go on with the recommendation after the daily tests: test a finer grain, with the rule fixed before looking. This section is that rule. It was written before any hourly table or figure existed.

**What has been seen that bears on it:** the daily values around each failure (the three days before are ordinary), the under-load share inside each reported window (0.97 to 0.99), and the eight high days with no report. No hourly value has been computed.

**Hypothesis H4.** An hourly watch on the under-load share would have warned in the 24 hours before the reported start, without many false alerts.

**Definitions**
- **Hour:** a clock hour. **Usable hour:** at least 30 minutes of record.
- **Hourly under-load share:** the share of the hour's recorded time with motor current of 5 A or more.
- **Baseline of an hour:** the usable hours in the 168 hours before it, leaving out hours that were part of a sustained alert. It needs at least 72 such hours; otherwise the hour is not judged.
- **Alerting hour:** share above the baseline's median plus 3 times the MAD, with the MAD taken as at least 0.01.
- **Sustained alert:** two usable hours in a row both alerting. It is dated at its first hour.
- **Warned:** a sustained alert begins in the 24 hours before the reported window's start, with both of its hours ending before the start.
- **Quiet day:** as before, a usable day more than 7 days from any reported window or maintenance date. The eight high days with no report stay in as quiet days: taking them out would be choosing the data after seeing it.
- **False-alert share:** quiet days on which at least one sustained alert begins, over quiet days with at least 12 judged hours.

**Rule.** Supported if warned for at least 3 of the 4 failures and the false-alert share is at most 5%. Rejected if warned for at most 1 of 4, or the false-alert share is above 20%. Otherwise cannot tell.

**Could it fail?** Yes, both ways: nothing may move before the start, and an hourly share is lumpy (a two-minute load every twenty minutes), so the watch may fire often.

**Also reported, as descriptions:** for each failure, how many hours before the start the earliest sustained alert in the 24 hours begins; how long after the start the first sustained alert inside the window begins; and the false-alert share with the eight unreported high days left out.

**Amended the same day, still before any hourly value was computed.** As first written, the baseline left out every hour that alerted, and the threshold used the plain MAD. A unit test on made-up numbers showed that this collapses: each ordinary hour that alerts is removed, the spread shrinks, and soon half the ordinary hours alert. So the baseline now leaves out only hours inside a sustained alert, and the MAD has a floor of 0.01. The change came from the test of the tool, not from the compressor's data.

**A note on proof of order (added after review).** The git history does not show that this section was written before the hourly test ran: it was not committed first. The order is as recorded here, and the amendment's content (a floor on the spread, a narrower exclusion) is covered by the made-up-number tests in `tests/test-watch.R`. From now on a rule is committed before its test is run, so the history shows it.
