# Metro train compressor (MetroPT-3)

The air production unit of an operating metro train, recorded from February to September 2020 (a row every 10 s: the file holds every tenth reading of a once-a-second log), with the operator's reports of four air leaks. The case asks:
- what normal operation looks like;
- whether the reported leaks show in the record while they happen;
- whether they show beforehand.

## Files

| File | What it is |
|---|---|
| `case.org` | The write-up: context, census, hypotheses and verdicts, findings, advice, open items. Section 7 reads one parameter, the tank pressure, in its context. |
| `checkpoint.md` | The unit of analysis, the hypotheses and their rules as agreed before the tests. |
| `case.json` | The same case as structured data. Its verdicts are written by the scripts. |
| `events.csv` | The four reported air leaks, as the data's documentation gives them. |
| `desk.json` | One question the data cannot answer and one decision of the agent's, with their choices, in English and Korean. `ea desk` and `ea_desk` open them. |
| `run.R` | Rebuilds the case: runs `scripts/*.R` in name order. |
| `scripts/` | `00-load.R` to `04-helpers.R`: load, census, load cycles, checkpoint figures, helpers. `10-tests.R`: H1 to H3. `85-hourly.R`: H4. `39-` to `42-`: the four steps (described after the tests). `80-finding-figures.R`: figures. `86-desk.R`: the chart of the desk, from `out/days.csv` and `events.csv`. `90-assemble.R`: verdicts into `case.json`. |
| `out/` | Every number in the write-up, as CSV. `census-*` comes from the census, `h1-` to `h4-` from the tests, `four-steps-*` was described after the tests, `desk-days.csv` is the chart of `desk.json`, and `verdict-H*.csv` holds the verdicts. |
| `figures/` | The figures in the write-up. |
| `tests/test-watch.R` | A check of the watch's helper functions on made-up numbers. |

## Verdicts

| # | Statement | Verdict |
|---|---|---|
| H1 | During each reported air leak the compressor works more: the share of recorded time under load is higher than in the two weeks before. | supported (3 of 4 leaks) |
| H2 | During each reported air leak the rest between loads is shorter. | supported (3 of 4) |
| H3 | A simple daily watch on the under-load share would have warned before the reported start, without many false alerts. | rejected (0 of 4 warned; fires on 16.5% of quiet days) |
| H4 | An hourly watch on the under-load share would have warned in the 24 hours before the reported start, without many false alerts. | rejected (1 of 4; sustained alerts begin on 26.5% of quiet days) |

## Where the numbers on the cards and in the post come from

- **State by motor current** (off under 1 A, running without load 1 to 5 A, under load 5 A or more) and the share of readings in each, 54.65%, 30.15% and 15.20%: `out/census-state.csv`.
- **Median time under load (129 s) and median rest before the next load (1,050 s):** `out/cycles-summary.csv`.
- **12,500 load cycles:** `out/cycles-count.csv`.

## Data

MetroPT-3, record [`datasets/metropt-3.json`](../../datasets/metropt-3.json). Download with `Rscript bin/download-data.R` from the repository folder.

Davari, N., Veloso, B., Ribeiro, R., & Gama, J. (2023). MetroPT-3 Dataset. UCI Machine Learning Repository. https://doi.org/10.24432/C5VW3R. Licence: Creative Commons Attribution 4.0 International (CC BY 4.0), as stated on the UCI page.
