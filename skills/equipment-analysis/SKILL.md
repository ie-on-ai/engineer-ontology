---
name: equipment-analysis
description: Equipment-first analysis workflow built around five shop-floor questions, ontology-checked algorithm selection (`ea methods`), and pre-registered hypothesis & review-lesson verification (`ea like`, `ea lessons`, `ea check`).
---

# Equipment-Analysis Skill (5 Questions + Algorithm & Hypothesis Guides)

## Principle

**The work starts from the machine, not from the data file.** Explain the machine's physical mechanism, how its data was collected, and what the collection misses before fitting any model.

## Step 1 — Classify the Shop-Floor Question (`workbench/docs/five-questions.md`)

1. **Is it running?** — States, stops, and utilization (SEMI E10).
2. **Is it running right?** — Signals against limits, drift, and alarms (FDC).
3. **Is it running the same as its peers?** — Chamber-to-chamber or tool-to-tool matching.
4. **Does it show in the product?** — Equipment signals linked to yield and product quality.
5. **How do we keep it running as usual?** — Wear, consumables, spare parts, and PM timing.

## Step 2 — Algorithm Selection Guide (`ea methods`)

Run `ea methods --root workbench --for <dataset-id>`.
- The Data Catalog (`workbench/datasets/<dataset-id>.json`) records each dataset's `shape` ticks (e.g., `one-unit`, `pass-fail`, `row-per-run`, `fault-times`, `state-in-signal`).
- `workbench/lists/methods.json` maps the analytical methods to their required data shapes and questions.
- Pick only from methods that fit the dataset's actual shape. Do not run mismatched models out of habit.

## Step 3 — Hypothesis & Verification Guide (`ea like` + `ea lessons`)

1. Run `ea like --root workbench --record <dataset-id>` to see verdicts from similar closed cases and flag uncovered data traits.
2. Run `ea lessons --root workbench --method <method-id>` to load rules caught by earlier independent reviews (`workbench/rules/measuring.md`, e.g., `validate-forward-in-time`, `detect-is-not-predict`, `a-normal-fit-ages`, `close-the-time-balance`, `compare-like-periods`, `reports-are-not-the-full-record`).
3. Choose a hold-out split (`workbench/lists/hold-back.json`) and hypothesis kind (`workbench/lists/hypothesis-kinds.json`) **before** scoring on the held-out period.
4. Keep exploratory post-hoc findings clearly labeled as exploratory, never mixed with pre-registered verdicts.

## Step 4 — Deterministic Close (`ea check` + `onto check`)

Run `ea check --root workbench` and `onto check --root workbench` after updating `case.json`, `tags.json`, `card.json`, or prose pins (`<!-- ea:expect ... -->`). Both must exit `0`.
