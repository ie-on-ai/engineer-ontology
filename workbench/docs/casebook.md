# Reading the casebook

Four cases in `cases/` are full cases, with their scripts and results. The others are carried as experience only. Each holds what was asked and what was found:
- `case.json`: the context, the hypotheses with their predictions and decision rules, the tests and the findings;
- `tags.json`: the case's place on the lists;
- `reads.json`, when the case read more than one dataset;
- `out/verdict-H*.csv`: one row per hypothesis.

Their data, scripts, figures and other result files are not included. When their text names a file under `out/`, `scripts/`, `py/`, `R/`, `fetch/` or `figures/`, a `docs/*-manifest.csv` or a `checkpoint.md`, that file belongs to the full case and is not here. Each dataset's record in `datasets/` says where to get the data and on what terms.

`ea like`, `ea lessons`, `ea methods` and `ea show` read these files. They need only a description of your own data (a record) to point you to the cases and rules that bear on it. Your data stay on your machine.

## Words the cases use

- **Known part, held back.** Before any value is read, part of the data is set aside: by time, by run, by unit, or as a set the source provides. The case reads only the known part until its rules are fixed. Of the held-back part it reads only the shape (rows, dates, columns), never the outcomes.
- **Rehearsal.** The quantities a rule will judge, computed inside the known part with the same functions the test uses, so that the line is set knowing how much the number moves.
- **Decision rule, checkpoint.** For each hypothesis, what counts as supported, rejected or cannot tell, fixed before its test. The checkpoint is where the hypotheses, rules and rehearsal are written down and committed before any test runs.
- **Verdict.** `supported`, `rejected` or `cannot_tell`, as the rule reads the held-back part. The **deciding number** is the number the rule reads. The **deciding text** gives it with its counts.
- **Described after the tests.** Anything looked at after a verdict. It never changes a rule or a verdict.
- **Found in review.** Each case had one independent review, which reran it and recomputed key numbers another way. What it caught is listed under `review` in `tags.json`, and marked "found in review" in the text.
- **Questions 1 to 5.** The five questions in `five-questions.md`.
- **Tags.** `machine`, `goes_wrong`, `faults_from`, `hold_back` and `methods` take their ids from `lists/`. `hypotheses` gives each hypothesis's kind (`lists/hypothesis-kinds.json`). `rules_added` and `rules_extended` name rules in `rules/`.
- **Records.** `datasets/<name>.json`: where the data are, their size and checksum, terms, citation and licence, and the record's `shape` ticks (`lists/data-shape.json`).
- **Last used.** In `rules/`, the case that last applied the rule, and what it found.
