# A PVD coating line (KAMP)

A coil coating line that coats rolled stainless-steel strip in a vacuum, recorded from 2023-09-12 to 2024-02-06. The ion source's set value, output voltage, current and power are in the file, with the coated-length counter and a temperature and humidity sensor; the two main power supplies (A and B) and the bias supply are masked in every row. The case asks what normal operation looks like, and what stands out from it.

The file holds no coil or work-order identity, so runs are reconstructed from the counter: a run is a stretch of rows between two drops of the counter that reached at least 1,000. 87 stretches do; the other 191 stop at 540 or below. The rule was agreed at the checkpoint before any test.

## Files

| File | What it is |
|---|---|
| `case.org` | The write-up: context, census, the run rule and its checks, hypotheses and verdicts, findings, advice, open items. |
| `checkpoint.md` | The census, the proposed run rule and the hypotheses with their rules, as agreed before the tests. |
| `case.json` | The same case as structured data. Its verdicts are written by the scripts. |
| `run.R` | Rebuilds the case: runs `scripts/*.R` in name order. |
| `scripts/` | `00-load.R`: loading. `01-census.R`: census. `02-runs.R`: the run rule. `03-checkpoint-figures.R`: the checkpoint's figures. `04-helpers.R`: shared steps. `10-` to `16-`: the tests, H1 to H8. `80-finding-figures.R`: the findings' figures. `90-assemble.R`: verdicts into `case.json`. |
| `tests/` | Tests of the run rule, the helpers and the assembly. |
| `out/` | Every number in the write-up, as CSV. No reading from the data file: only statistics, counts, changes, times and row numbers. `census-*` comes from the census, `runs-*` from the run rule and its checks, `h1-` to `h8-` from the tests, and `verdict-H*.csv` holds the verdicts. |
| `figures/` | The figures in the write-up. |

## Verdicts

| # | Statement | Verdict |
|---|---|---|
| H1 | Along one coil, at an unchanged set value, the ion-source current drifts down. | supported (64 of 68 eligible runs) |
| H2 | Every run starts with the set value raised in steps to a plateau. | cannot tell (67 of 87 runs fit; the rule was badly built) |
| H3 | The plateau set value changes in jumps on particular dates, not gradually. | cannot tell (46 of 87 runs in episodes of 7 days or more) |
| H4 | At the same set value and the same position along the coil, current falls from run to run and then jumps back up, as a consumable wears and is replaced. | cannot tell (the rule reads two ways, and they disagree) |
| H5 | Within the minutes that hold rows, line speed is nearly constant, and the counter does not advance across gaps in the rows. | supported (190 of 200 gaps) |
| H6 | The three powered stretches of 2023-12-11 and 12-12 with a still counter were real coils with the counter not counting. | cannot tell (2 of 3 run-like) |
| H7 | The temperature reading follows the process, not the weather. | cannot tell (higher when powered on 25 of 25 days; rises through a run in 19 of 30 runs) |
| H8 | The gaps in the rows while the counter is advancing sit near the start of the run, as a hold before steady coating. | rejected (87 of 200 gaps) |

## Where the numbers on the card and in the post come from

- **87 runs** (191 shorter stretches): `out/facts.csv`, `out/runs-length-distribution.csv`.
- **A median run reaches 4,973 on the counter and takes 612 minutes from the counter's first advance to its last:** `out/runs-summary.csv`.
- **64 of 68 eligible runs have lower current at counter 3,900 to 4,100 than at 1,000, median change −1.80 (−7.4 %):** `out/verdict-H1.csv`, run by run in `out/h1-per-run.csv`.
- **The figure's set value 140, and its current of 26.15 at counter 1,000 and 24.05 at 4,000:** the medians of those columns of `out/h1-per-run.csv` over the 68 eligible runs.

## Data

KAMP (Korea AI Manufacturing Platform), dataset #72, record [`datasets/kamp-pvd72.json`](../../datasets/kamp-pvd72.json). The data file is not included here and is not redistributed. KAMP names no licence; its page for the dataset gives the condition 콘텐츠 변경불가 (contents must not be changed). Download the file from [KAMP's page for the dataset](https://www.kamp-ai.kr/proveDataDetail?DATASET_SEQ=72). The numbers, tables and figures here are derived from it, and are published under KAMP's citation:

중소벤처기업부, Korea AI Manufacturing Platform(KAMP), PVD 코팅 공정 제조AI데이터셋, (주)디에스피-(주)엔스마트솔루션, 2025.03.27., https://kamp-ai.kr
