# A metro train's compressor: learned anomaly detectors against a rule (MetroPT)

The air production unit of a Porto metro train. The case asks whether learned anomaly detectors, fitted on the 2020 record's normal hours, catch the failures reported in 2022 with fewer false alerts than a rule-based watch. The 2020 record is the one read in [`2026-11-23-metropt3-compressor`](../2026-11-23-metropt3-compressor).

The detectors:
- an isolation forest;
- an autoencoder.

Each is given the compressor's state, read phase by phase, or plain hour averages. The phases are activation, ramp-up, steady load, ramp-down and steady rest.

All of 2022 was held back before the first look: two files at 1 Hz, with five reported failures (three air leaks, two oil leaks).

## Files

| File | What it is |
|---|---|
| `case.org` | The write-up: context, census, hypotheses and verdicts, what was described after the tests, what the review found, findings, advice, open items. |
| `checkpoint.md` | The unit, the inputs, the rehearsal on 2020 and the hypotheses with their rules, as agreed before the test. |
| `case.json` | The same case as structured data. Its verdicts are written by the scripts. |
| `events-2020.csv`, `events-2022.csv` | The reported failures, as the data's documentation gives them. |
| `run.R` | Rebuilds the case: runs `scripts/*.R` in name order. |
| `scripts/` | Each script has its own job:<br>• `00-load.R`: the readers. They refuse 2022 before the test.<br>• `01-hold-back.R`: the hold-back, from time stamps and one quiet day.<br>• `02-features.R`: the hourly inputs, phase by phase.<br>• `03-detectors.R`: the detectors, the rule and the judging.<br>• `10-census.R` and `20-` to `22-`: census and rehearsal on 2020.<br>• `30-test.R`: H1 to H7.<br>• `31-` and `32-`: described after the tests.<br>• `33-review.R`: found in review.<br>• `90-assemble.R`: verdicts into `case.json`. |
| `py/` | The autoencoder (PyTorch, CPU), with its pinned environment (`pyproject.toml`, `uv.lock`). |
| `out/` | Every number in the write-up, as CSV:<br>• `hold-back-*`: the hold-back;<br>• `census-*`: the census;<br>• `rehearsal-*`: the rehearsal;<br>• `test-*`: the test;<br>• `after-*`: described after the tests;<br>• `after-review-*`: found in review;<br>• `verdict-H*.csv`: the verdicts. |
| `figures/` | The figures in the write-up. |

## Verdicts

| # | Statement | Verdict |
|---|---|---|
| H1 | The isolation forest with the state detects the 2022 failures with few false alerts | rejected: 5 of 5 detected, false alerts on 110 of 168 quiet days |
| H2 | The autoencoder with the state does the same | rejected: 5 of 5, 112 of 168 |
| H3 | The isolation forest with the state beats the rule | rejected: false-alert share 3.294 times the rule's |
| H4 | The autoencoder with the state beats the rule | rejected: 3.354 times |
| H5 | A learned detector warns at least 2 h ahead | supported, as the rule reads: 3 of 5. Empty in one file, unproven in the other |
| H6 | With the state, each detector is better than without | cannot tell |
| H7 | The detectors with the state detect both oil leaks | supported, as the rule reads: 4 of 4. The same caveat as H5 |

What the verdicts stand on, found in review:
- **By file** (`out/after-review-by-file.csv`): all of the detectors' false-alert days are in the January-to-June file, 110 of 110. There, four channels read flat or zero (`out/after-review-channels.csv`). In the April-to-July file, the detectors with the state caught both failures with false alerts on 0 and 2 of 58 quiet days, against the rule's 22 of 55.
- **Refitted on each file's own first weeks** (`out/after-refit-recent.csv`), no detector alerted on any of 102 quiet days. This was described after the tests, not tested.

## Data

Records: [`datasets/metropt-3.json`](../../datasets/metropt-3.json) (2020), [`datasets/metropt-2022-jan-jun.json`](../../datasets/metropt-2022-jan-jun.json) and [`datasets/metropt-2022-apr-jul.json`](../../datasets/metropt-2022-apr-jul.json) (2022, about 2.9 GB together). Download with `Rscript bin/download-data.R` from the repository folder.

- Davari, N., Veloso, B., Ribeiro, R., & Gama, J. (2023). MetroPT-3 Dataset. UCI Machine Learning Repository. https://doi.org/10.24432/C5VW3R. Licence: Creative Commons Attribution 4.0 International (CC BY 4.0), as stated on the UCI page.
- Veloso, B., Ribeiro, R. P., Gama, J., & Pereira, P. M. (2022). The MetroPT dataset for predictive maintenance. Scientific Data, 9, 764. https://doi.org/10.1038/s41597-022-01877-3. Data on Zenodo, two versions:
  - MetroPT: A Benchmark dataset for predictive maintenance, https://doi.org/10.5281/zenodo.6854240;
  - MetroPT2: A Benchmark dataset for predictive maintenance, V2, https://doi.org/10.5281/zenodo.7766691.

  Licence: Creative Commons Attribution 4.0 International (CC BY 4.0), as stated on the Zenodo record.
