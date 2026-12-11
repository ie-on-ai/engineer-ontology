# Checkpoint: PVD06 coating case

For the author, 2026-11-23. Nothing has been tested yet. Two things need your answer: the run definition (section 3) and the hypotheses (section 4). Numbers are from `out/`; detail is in `case.org`.

## 1. What the data is, and what it misses

- A coil coating line (PVD06): rolled stainless steel, 1,200 mm wide, 0.13 Pa chamber. It is not a batch tool.
- **Only the ion source is readable.** Power A, power B, bias and the work orders are masked in every row.
- **The file is five tables stacked one after another.** Only the first 424,900 of 927,223 rows are a time series of the machine. The other 502,323 rows repeat one frozen ion-source value.
- **It covers 2023-09-12 to 2024-02-06**, not the one month the guidebook states.
- No quality result, no product identity, no maintenance record, no limits. Arc count is zero everywhere. Time is written to the minute.

## 2. What the guidebook did not explain, and what I inferred

| Item | Inferred meaning | Basis |
|---|---|---|
| Status codes | 19 = output on, 2 = off, 3 = switching | share of rows with power above zero: 1.000, 0.008, 0.666 |
| `item_length` | a coated-length counter advancing in steps of 6 or 7, with 277 resets; unit unknown | sawtooth in the picture below |
| `setup_volt` | the set value the output voltage follows (the guidebook calls it set power) | voltage sits on it through a run |
| Temperature, humidity | tenths of °C and %; they vary only from 2023-12 | 2 or 3 distinct values a month before; the fifth block starts 2023-12-11 |

## 3. Proposed run definition

> A run is the stretch between two resets of the coated-length counter, if the counter reached at least 1,000. Its advancing span goes from the counter's first advance to its last.

![Run 80, the run with the median span](figures/b2-run-080.png)

- **87 runs** out of 278 stretches, holding 95.4% of the ion-source rows.
- The threshold is not delicate: 191 stretches stop at 540 or below and 87 reach 1,318 or more, with nothing between.
- Medians: advancing span 612 clock minutes, counter to 4,973. One run start a day on 85 of 86 days; advancing takes 26.6% of the whole span.
- **Every run has holes.** All 87 have at least one stretch over 10 minutes with no rows while the counter advances (200 gaps, median 42.5 minutes). So the rate is 8.6 counter units per clock minute (median), but 10.8 per minute that holds a row. I cannot tell from the file whether a gap is a line pause or lost collection.
- **Check of which stretches are runs** (set-value levels and powered minutes, which the rule did not use): 85 of 87 runs and 176 of 191 other stretches agree. Only the set-level part can fail for a run. It disagrees on three stretches of 2023-12-11 and 12-12, with 143, 322 and 560 powered minute stamps while the counter stayed below 50:

![Powered for 560 minutes, counter at 37](figures/c-powered-but-no-length.png)

- **Check of where runs end** (is the output off within 3 rows of the reset?): yes at 50 of the 86 run-ending resets, no at 36. In those 36 the counter reset with the output on, so the boundary rests on the counter alone.

**Questions for you:** is one tooth of the counter one coil on a line like this? Do those three stretches look like coils the counter missed? And would the line normally pause mid-coil for 40 minutes?

The whole period and the other example runs: `figures/a-whole-period-length-counter.png`, `figures/b1-run-047.png` (shortest), `figures/b3-run-064.png` (longest).

## 4. Proposed hypotheses

![All 87 runs against coated length](figures/d-all-runs-against-length.png)

| # | Statement | If true we will see | If false |
|---|---|---|---|
| H1 | Along one coil, at an unchanged set value, current drifts down | in ≥80% of such runs, current at counter 3,900–4,100 is below that at 900–1,100 | about half, or the fall vanishes once set-value changes are removed |
| H2 | Every run starts with the set value raised in steps to a plateau | ≥80% of runs step only upward and reach the plateau before counter 1,000 | many start at the plateau, step down, or keep stepping |
| H3 | The plateau changes in jumps on particular dates | a few levels, each held for a week or more of runs | run-to-run variation with no date pattern |
| H4 | At the same set value and coil position, current falls run after run, then jumps back: a consumable wearing and being replaced | a falling trend in run order broken by a few upward jumps | no trend, or level follows only the plateau |
| H5 | Within the minutes that hold rows, line speed is nearly constant, and the counter does not advance across gaps | counter units per minute with a row within 3% inside a run; counter change across a gap of 10+ minutes near zero | the counter advances across gaps at the usual rate (then gaps are lost collection, not pauses) |
| H6 | The three still-counter stretches were real coils | their set-value steps and current fall inside the range of the 87 runs | a different profile |
| H7 | The temperature reading follows the process, not the weather | higher in powered than idle minutes of the same day, rising through a run | no difference |

A first look, not yet a test: current was lower at counter 4,000 than at 1,000 in 75 of the 80 runs that have both positions (`out/checkpoint-per-month.csv`), without holding the set value fixed. H1's 80% line was written after this look, so the real test is the version with the set value held fixed. H4 is the one that reaches toward question 5 (keeping it running as usual).

**Question for you:** which of these are worth testing, what is missing, and what would you expect from knowing sputtering?

## 5. Questions only you can answer

| Question | Why the data cannot answer it |
|---|---|
| What unit is the length counter in? | no unit in the guidebook; no coil identity in the file |
| Is 01:00–10:59 a night shift, or is the clock 9 hours behind? 89% of minutes fall there | both look the same in the file; if H7 holds, the temperature reading follows the process and cannot serve as a daylight clock |
| Why raise the set value in steps at the start of a coil? | the reason is an operating practice; the file shows only that it happens |
| What on an ion source would make current fall along a coil at fixed voltage? | gas flow and pressure are not in the file |

## 6. What looked wrong in the data

- Two impossible temperature rows (1,000 or more, where the winter medians are near 200).
- Arc count never moves from 0, so arcs are either not counted or not exported.
- The guidebook's sample rows show the same values as the file's first rows, with millisecond times and other dates. The public timestamps may have been rewritten.

## 7. The author's answers (2026-11-23)

The author agreed to Claude's recommendations on every question:

- **Run definition:** accepted as the working definition. One climb of the counter is taken as one coil, and stays named a "run" until someone at a coil line confirms it.
- **The three odd stretches:** kept out of the 87 runs; H6 decides.
- **Gaps:** not decided; a new hypothesis H8 asks whether they sit at the start of the run.
- **Hypotheses:** test H1 to H8. Order: H5, H6, H8 (can the runs and rates be trusted), then H2, H3, then H1, H4, then H7.
- **Unit of the counter:** metres, as an inference.
- **Clock:** times kept as written; left open.
- **Stepped set value:** labelled a conditioning ramp, inferred.
- **Expectations written before testing (Claude's, from general knowledge of ion sources):** H1 holds; H4 ends as "cannot tell", because the set value was lowered in the same months that current fell and the file has no product identity; H7 holds.
