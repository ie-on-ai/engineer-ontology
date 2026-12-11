# A semiconductor line (SECOM)

1,567 production entities from a semiconductor line: 590 anonymous process signals each, and whether the entity later passed or failed line test. The case asks whether the signals tell the entities that fail from those that pass, later in production.

The last third of the entities, by test time, was held back before the first look.

## Files

| File | What it is |
|---|---|
| `case.org` | The write-up: context, census, hypotheses and verdicts, findings, advice, open items. |
| `checkpoint.md` | The split, the scores and the hypotheses with their rules, as agreed before the tests. |
| `case.json` | The same case as structured data. Its verdicts are written by the scripts. |
| `run.R` | Rebuilds the case: runs `scripts/*.R` in name order. |
| `scripts/` | `00-helpers.R` and `00-load.R`: the scores (a PCA monitor of passing entities, a supervised score, a per-signal limit) and loading. `01-hold-back.R`: the split, from time stamps only. `02-census.R`: census. `10-rehearsal.R` and `11-figures.R`: rehearsal on the known entities. `20-tests.R`: H1 to H4. `30-` and `32-`: described after the tests. `90-assemble.R`: verdicts into `case.json`. |
| `out/` | Every number in the write-up, as CSV. `census-*` comes from the census, `rehearsal-*` from the rehearsal, `test-*` from the tests, `after-*` was described after the tests, and `verdict-H*.csv` holds the verdicts. |
| `figures/` | The figures in the write-up. |

## Verdicts

| # | Statement | Verdict |
|---|---|---|
| H1 | The PCA monitor tells later fails from passes. | rejected (AUC 0.546) |
| H2 | The supervised score of the published kind carries to later production. | cannot tell (AUC 0.600) |
| H3 | Random cross-validation overstates the supervised score. | cannot tell (0.642 against 0.600) |
| H4 | The line drifts: a model of the known passing entities flags many later passes. | cannot tell (57 of 496) |

## Where the numbers on the cards and in the post come from

- **27 later fails against 496 passes, 523 held back:** `out/test-entities.csv` and `out/test-numbers.csv`.
- **The scores' AUCs, with the 2.5% to 97.5% range over redraws of the held entities:**
  - PCA monitor 0.546 (0.437 to 0.656) and supervised score 0.600 (0.480 to 0.711): `out/test-auc.csv`;
  - the range with no signal, 0.391 to 0.612: `out/after-review-h1.csv`.

## Data

SECOM, record [`datasets/uci-secom.json`](../../datasets/uci-secom.json). Download with `Rscript bin/download-data.R` from the repository folder.

McCann, M., & Johnston, A. (2008). SECOM [Dataset]. UCI Machine Learning Repository. https://doi.org/10.24432/C54305. Licence: Creative Commons Attribution 4.0 International (CC BY 4.0), as stated on the UCI page.
