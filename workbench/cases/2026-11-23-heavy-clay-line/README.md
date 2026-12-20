# A brick production line (heavy clay OEE and stops)

A heavy clay brick line's own OEE figure per shift date and its stop list, before and after a Lean Six Sigma programme. The case asks:
- where OEE is lost;
- whether the plant's OEE figure agrees with its stop list;
- whether the programme changed either.

The period after the programme was held back before the first look.

## Files

| File | What it is |
|---|---|
| `case.org` | The write-up: context, census, hypotheses and verdicts, findings, advice, open items. |
| `checkpoint.md` | The unit (a shift date), the split and the hypotheses with their rules, as agreed before the tests. |
| `case.json` | The same case as structured data. Its verdicts are written by the scripts. |
| `run.R` | Rebuilds the case: runs `scripts/*.R` in name order. |
| `scripts/` | `00-load.R` to `04-judge.R`: load, helpers, census of the period before, checkpoint figures, the judged quantities. `10-rehearsal.R`: the rehearsal inside the period before. `20-tests.R`: H1 to H4. `30-descriptions.R`: described after the tests. `90-assemble.R`: verdicts into `case.json`. |
| `out/` | Every number in the write-up, as CSV. `census-*` comes from the census, `rehearsal-*` from the rehearsal, `h1-` to `h4-` and `test-*` from the tests, `after-*` was described after the tests, and `verdict-H*.csv` holds the verdicts. |
| `figures/` | The figures in the write-up. |
| `tests/test-helpers.R` | A check of the helper functions on made-up numbers. |

## Verdicts

| # | Statement | Verdict |
|---|---|---|
| H1 | The plant's OEE figure agrees with its own stop list. | cannot tell (38 of 43 shift dates agree) |
| H2 | OEE is lost in availability, not in speed or quality. | supported (43 of 43 dates) |
| H3 | What stopped the line before the programme still stops it after. | cannot tell (48.8% of unplanned minutes) |
| H4 | OEE is higher after the programme. | cannot tell (median 0.664 before, 0.666 after) |

## Where the numbers on the cards and in the post come from

- **After the programme, 43 shift dates:** median availability 0.711, performance 0.949 and quality 0.981, and the median OEE of 0.666, are in `out/after-oee-parts.csv`.
- **Before the programme:** the medians are on the rows marked `before` in the same file.

## Data

Heavy clay OEE and downtime datasets: records `datasets/heavy-clay-oee.json`, `heavy-clay-oee-after.json`, `heavy-clay-stops.json` and `heavy-clay-stops-after.json`, all four files of one Zenodo record. Download with `Rscript bin/download-data.R` from the repository folder.

Ntoas, P. (2025). Overall Equipment Effectiveness and Downtime datasets in Heavy Clay production line (1.0). Zenodo. https://doi.org/10.5281/zenodo.17855209. Licence: Creative Commons Attribution 4.0 International (CC BY 4.0), as stated on the Zenodo page and in its README.md.
