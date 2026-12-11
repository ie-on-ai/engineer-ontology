# Checkpoint: a metro train's compressor, learned anomaly detectors against a rule (2026-12-01)

## What has and has not been opened

- **Known, 2020 (MetroPT-3):** every row, already read in the case of 2026-11-23, with its four reported air leaks.
- **Held back, 2022:** both files whole. Read from them:
  - their header lines and time stamps, for shape (`out/hold-back.csv`, `out/hold-back-columns.csv`);
  - one quiet day's values from each, 2022-05-10, 20 days from the nearest reported failure, to settle whether the two files are one unit's record (`out/hold-back-overlap.csv`).

  Nothing else of 2022 has been read; the reader refuses it until the test.
- **Seen in the documentation before the rules:** the 2022 failure lists. The data paper's Table 2 lists three failures for the January-to-June file, and the Zenodo record lists two for the April-to-July file (`out/census-events.csv`). The detectors are fitted on 2020 only, and nothing is tuned on 2022.
- **Order of work:** the 2020 census and rehearsal ran before the hold-back was committed, while the 2022 files were still downloading. The hold-back is by whole files, so it does not depend on what was read.

## What the files turned out to be

- **2020:** 4,416 hours from 2020-02-01 to 2020-09-01, 4,215 of them usable (`out/census-2020-hours.csv`).
  - Fit hours: 2,992. Left out: 1,064 near a reported failure, and 159 on high days (40% or more under load) (`out/census-2020-fit-hours.csv`).
  - High days: 14 in 2020, of which 9 are in no reported window (`out/census-2020-high-days.csv`).
- **2022, January to June** (`out/hold-back.csv`):
  - 10,773,588 rows at 1 Hz, from 2022-01-01T06:00:00Z to 2022-06-02T15:49:53Z.
  - The file ends a few hours after its oil leak ends, on 2022-06-02 at 06:18 (`out/census-events.csv`).
- **2022, April to July:** 7,116,940 rows at 1 Hz, from 2022-04-28T12:33:29Z to 2022-07-28T12:24:34Z (`out/hold-back.csv`).
- **Signals:** both 2022 files hold the 15 signals of 2020, plus a flowmeter and GPS. Those are not used, and the two files order their GPS columns differently (`out/hold-back-columns.csv`).
- **The two 2022 files are two units' records, not one.** Where they overlap, on the quiet day:
  - at the same seconds, the tank pressure is identical in 0.001 of seconds;
  - over shifts of up to 3 hours either way, its best correlation is 0.142;
  - the load state agrees in 0.793 of seconds, against 0.782 by chance (`out/hold-back-overlap.csv`).

  So each 2022 file is judged on its own reported failures, and the counts are pooled. The data paper's unit, logged since 2020, is the January-to-June file. Which train the April-to-July file is, the Zenodo record does not say.

## Proposed unit: a usable hour, read in its context

![The unit](figures/a-unit.png)

An hour, judged as the 2020 case's hourly watch was:
- **sustained alert:** two usable hours in a row both alerting;
- **detected:** a sustained alert touches the reported window;
- **warned:** a sustained alert begins in the 24 hours before the start; **warned 2 h ahead** when it ends at least 2 hours before the start, the operator's stated need;
- **false alerts:** quiet days on which a sustained alert begins.

**Inputs with the state, phase by phase** (the four steps of reading a signal in its context):
- **Activation:** the state from the motor current, and load starts.
- **Ramp-up:** the first reading under load, set apart, giving the current and tank pressure at the start of load.
- **Steady under load:** the tank pressure's rise rate (0.01695 bar/s at the median), and the steady means of each analogue signal.
- **Ramp-down:** the run-on without load after a load (411 s, interquartile range 9.5 s), and the tank pressure at the end of load (10.11 bar).
- **Steady at rest:** the rate at which the tank pressure falls while off (−0.001472 bar/s): the train's air use, and any leak.
- Each switch's share of time on.

These come from `out/census-inputs.csv`.

**Inputs without the state:** each signal's mean and spread over the hour.

**The detectors:**
- an isolation forest (`isotree`);
- an autoencoder (PyTorch, CPU, pinned in the case).

Each is fitted on normal 2020 hours only. Its line is the 99th percentile of its scores on the last fifth of its fit hours.

**Plain rival:** the 2020 case's hourly watch on the share of time under load.

## What the 2020 rehearsal shows (not a test)

Forward in time, with the test's functions:
- **Split A:** fitted on 2020-02-01 to 2020-04-10; four leaks judged.
- **Split B:** fitted up to 2020-05-21; three leaks judged.

| At the 99th-percentile line | Split A: detected, false alerts | Split B: detected, false alerts |
|---|---|---|
| Isolation forest, with the state | 4 of 4, 0.039 | 3 of 3, 0.018 |
| Autoencoder, with the state | 4 of 4, 0.026 | 2 of 3, 0.109 |
| Isolation forest, without the state | 3 of 4, 0.039 | 3 of 3, 0.018 |
| Autoencoder, without the state | 4 of 4, 0.039 | 2 of 3, 0.036 |
| Rule: the hourly watch | 4 of 4, 0.233 | 3 of 3, 0.167 |

These come from `out/rehearsal-summary.csv` and `out/rehearsal-rules.csv`.

**Warned 2 h ahead:**
- split A: 1 failure, by the autoencoder without the state;
- split B: none;
- the rule: one failure in each split (`out/rehearsal-summary.csv`).

![Rehearsal](figures/b-rehearsal.png)

## What the rehearsal changed, and my mistakes

- **Unreported high days were in the fit.** Two unreported high days, 2020-03-12 and 2020-03-29 (`out/census-2020-high-days.csv`), taught the detectors that full-load hours are normal, and in my first run the detectors with the state caught fewer leaks than the rule. Every fit now leaves out high days, reported or not; the judging keeps them as quiet days, as the 2020 case did.
- **My first inputs with the state averaged whole load and rest periods,** with the ramps mixed in. When a state was absent from an hour, the missing inputs were filled with normal values, which hid a leak's hours spent fully under load. After your prompt they are read phase by phase (above). That steadied the autoencoder: its false alerts in split B went from 22 of 55 quiet days to 6 of 55 (`out/rehearsal-summary.csv`, the first version kept as `state_means`).
- **A cap I tried and reverted.** I capped the scaled inputs at ±10, because one switch input with almost no spread in the fit, the oil-level switch, took values far outside its fit range in August 2020 and alone drove the autoencoder's score. The cap helped nothing and changed the isolation forest, so it is not used.
- **The autoencoder reacts to any single input that shifts;** the isolation forest takes such a shift in its stride. This is a property of the two methods, reported here, not tuned away.

## Proposed hypotheses and rules

**Judged on 2022:**
- all five reported failures: three air leaks and two oil leaks, each file on its own list;
- quiet days, more than 7 days from any reported failure in the same file.

Everything is fitted on 2020, with the line at the 99th percentile. The rule is run on each 2022 file.

| # | Statement | Deciding number | Supported | Rejected | Rehearsal A / B |
|---|---|---|---|---|---|
| H1 | The isolation forest with the state detects the 2022 failures with few false alerts | detected, of 5; false-alert share | ≥ 4, and ≤ 0.10 | ≤ 2, or > 0.25 | 4 of 4, 0.039 / 3 of 3, 0.018 |
| H2 | The autoencoder with the state does the same | as H1 | as H1 | as H1 | 4 of 4, 0.026 / 2 of 3, 0.109 |
| H3 | The isolation forest with the state beats the rule: as many detected, at most half the false alerts | false-alert share ÷ the rule's; detected against the rule's | ≤ 0.5, and as many or more | ≥ 1, or 2 or more fewer | 0.167 / 0.108, equal detections |
| H4 | The autoencoder with the state beats the rule | as H3 | as H3 | as H3 | 0.112 / 0.653, one fewer in B |
| H5 | A learned detector warns at least 2 h ahead (any of the four) | most failures warned 2 h ahead, of 5 | ≥ 2 | 0 | 1 / 0 |
| H6 | With the state, each detector is better than without | per detector: at least as many detected and no more false-alert days, one strictly | both better | both worse | both better / one equal, one worse |
| H7 | The detectors with the state detect both oil leaks, a failure 2020 never showed | oil leaks detected, of 4 (2 detectors × 2 leaks) | 4 | 0 | none in 2020 |

Between the lines: cannot tell. If the rule has no false alerts, H3 and H4 are rejected when the detector has any, and cannot tell otherwise. Every choice is in `case.json` and at the top of `scripts/30-test.R`.

Also reported, not judged:
- the detectors without the state, against the rule;
- the warnings within 24 hours;
- each failure's detail.

**Could they fail?**
- **H1 and H2:** fail if two years of change make ordinary 2022 hours unusual to a 2020 fit (E3). That is the main risk, and the rehearsal, inside one year, cannot show it.
- **H3 and H4:** fail if the detectors alert as often as the rule, whose baseline moves with the last week.
- **H5:** I expect it rejected, as in 2020.
- **H6:** cannot tell is likely, given the rehearsal.
- **H7:** has no rehearsal at all. An oil leak may show in the oil temperature, or only once the compressor is damaged.

**What they cannot show:**
- **Why a detector alerts.** The anomaly scores are not explanations.
- **Other trains, or other years than these.**
- **A verdict on each failure kind separately.** Five failures are a thin test, so the verdicts are counts, worded as such.

## Found in review (after the test; scripts/33-review.R)

What the review found about the rules (the verdicts stand as the rules give them):
- **The rules pooled two units' files into one false-alert share.** All of the detectors' false alerts came from one file, so the pooled share hid that the detectors with the state alerted on 0 and 2 of 58 quiet days in the other, against the rule's 22 of 55 (`out/after-review-by-file.csv`). Per-unit lines would have said so.
- **I did not compare every input against 2020 before the rules** (rule compare-the-measures-before-judging-elsewhere). Four channels read flat or zero in the January-to-June file (`out/after-review-channels.csv`). Inputs are not outcomes, and that check was allowed before the rules.
- **H5 counted a detector that alerts in every hour as warning.** A rule for warning needs a false-alert line beside it, as H1 has.
- **H5's tie between the four detectors was not stated;** the first listed was named.

## Agreed

The author agreed H1 to H7 as written on 2026-12-01 ("go on with approval"). The hold-back and the checkpoint were committed together before the test opened 2022.

## Recommendation

Agree H1 to H7 as written. Then I'll commit the hold-back and the checkpoint together, and run the test. I expect:
- **supported:** H1 and H3, unless two years of change undo them;
- **cannot tell:** H2, H4 and H6;
- **rejected:** H5;
- **H7:** open.
