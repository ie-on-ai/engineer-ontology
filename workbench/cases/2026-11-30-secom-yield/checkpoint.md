# Checkpoint: a semiconductor line (SECOM), do its process signals tell the entities that fail line test from those that pass, later in production? (2026-11-30)

## What has and has not been opened

- **Read before the split:** the UCI page (CC BY 4.0) and the description file. It gives 104 fails in all and the published baselines: about 34% balanced error with random ten-fold cross-validation.
- **The split, by time** (committed 81bd8b1):
  - the first 1,044 entities by test time are known (19 July to 23 September 2008); the last 523 are held back (23 September to 17 October);
  - the time stamps were cut from the labels file without the label field; the md5 of `out/hold-back.csv` is `ff07051b8449c997935eaa683953a182`.
- **Known from counts:** 77 fails among the known (`out/census-fails.csv`) and 104 in all, so the held third holds 27. That is a count, not which entities fail.
- **Read of the held entities since:** nothing; the reader refuses their features and labels until the test.

## What the files turned out to be

- **The signals** (`out/census-signals-summary.csv`, `out/census-entities.csv`):
  - 590 signals, not the 591 the description gives;
  - 122 never vary among the known entities, and 24 are missing in more than half of them;
  - every entity misses at least 4 signals, typically 28.
- **The fails trend down over time.** 4% to 23% of entities a week in July and August, 1.5% to 4% in September (`out/census-fails-by-week.csv`, figure a, `figures/a-fails-by-week.png`). The fail share among the 20 entities before a fail is 0.111, against 0.070 before a pass (`out/census-fails.csv`); that mixes the trend with any clustering.
- **The rows are in time order;** 65 share a time stamp with another (`out/hold-back-checks.csv`).

## Proposed unit and scores

The unit is one production entity. Signals are kept if they vary among the fit window's passing entities and are missing in at most half of its entities (444 to 448 kept); a missing value is filled with the passing entities' median. Four scores, each fitted on a window of earlier entities and judged on later ones:

- **The PCA monitor** (the metal etch case's method, now in `R/pca.R`):
  - a principal component model of the passing entities, components to 70% of the variance;
  - T² with an F limit and Q with a limit fitted to ten folds, each at 1%;
  - an entity's score is how far it sits beyond the nearer limit; flagged beyond 1.
- **The supervised score** (the published kind): the 40 signals with the largest Welch t between fails and passes in the fit window, each entity scored by the sum of t times its standardised value.
- **The per-signal limit:** the largest standardised distance over its limit, calibrated from ten folds as the etch case's review asked.
- **Knowing the period:** the fail share among the 50 entities tested just before.

Each score is judged by the area under the curve (AUC): the chance a fail scores above a pass, 0.5 being no better than chance.

## What the known entities show (rehearsal, not a test)

**Stand-ins in time order:** A fits on entities 1 to 348 and judges 349 to 696; B fits on 1 to 696 and judges 697 to 1,044, the test's proportions (`out/rehearsal-summary.csv`, figure b, `figures/b-rehearsal.png`).

| Score | Stand-in A (16 fails) | Stand-in B (11 fails) |
|---|---|---|
| PCA monitor | 0.520 (redraws 0.361 to 0.678) | 0.488 (0.307 to 0.665) |
| Supervised score | 0.431 (0.296 to 0.574) | 0.441 (0.268 to 0.626) |
| Per-signal limit | 0.542 | 0.421 |
| Knowing the period | 0.479 | 0.496 |
| Passes flagged by the PCA monitor | 26 of 332 | 192 of 337 |

**The supervised score validated three ways** over the known entities (`out/rehearsal-validation.csv`, `out/rehearsal-random-cv-seeds.csv`):

| Validation | AUC |
|---|---|
| Random ten-fold, times mixed (as published) | 0.642 (20 seeds: 0.603 to 0.655) |
| Forward: ten blocks, each fitted on the blocks before | 0.574 |
| Stand-ins A and B | 0.431, 0.441 |

- **Centring each window on its own median** (the etch case's lesson) did not rescue the PCA monitor: 0.579 and 0.472, with 173 of 337 passes still flagged in B (`out/rehearsal-pca-centred.csv`).
- **The share of variance kept** (50% to 90%) moved the PCA monitor's AUC between 0.488 and 0.564 (`out/rehearsal-components.csv`).

## What the rehearsal changed in my thinking

- **On the known part, nothing tells a later fail from a pass.** Every score sits near 0.5 when judged on later entities, with redraws wide enough to hide a weak signal either way.
- **The published kind of number comes from mixing times.** The same supervised score gives 0.642 under random cross-validation and 0.43 to 0.57 forward in time. Fails trend down and the signals drift, so a random split lets each fold learn its own period. That is a question this case can test.
- **The line drifts.** A model of the earlier passing entities flags more than half of the later ones in stand-in B, as the etch experiments did, and centring does not undo it.

## Proposed hypotheses and rules

**Test:**
- every score is fitted on all 1,044 known entities and judges the 523 held ones;
- the signals and the fill are taken from the known;
- knowing the period uses the 50 entities tested just before each held one;
- about 27 fails are expected among the held.

- **H1 (E1). The PCA monitor tells later fails from passes.**
  - Number: its AUC on the held entities.
  - Supported at 0.62 or more; rejected at 0.55 or less.
- **H2 (E2). The supervised score of the published kind carries to later production.**
  - Number: its AUC on the held entities.
  - Supported at 0.62 or more; rejected at 0.55 or less.
- **H3 (E3). Random cross-validation overstates the supervised score.**
  - Number: 0.642, its random ten-fold AUC over the known (seed 20261130, fixed now), minus H2's AUC.
  - Supported at 0.07 or more; rejected at 0 or less.
- **H4 (E4). The line drifts: a model of the known passing entities flags many later passes.**
  - Number: the share of held passing entities the PCA monitor flags.
  - Supported at 0.20 or more; rejected at 0.05 or less.

**Also reported, not deciding:**
- the per-signal limit's and knowing the period's AUCs;
- each score's AUC redrawn (2,000 times);
- the share of fails flagged.

**Compared between known and held before fixing the rules:** the time stamps only, which say the held entities follow the known. Their signals were not compared, since their spread would preview H4.

**Could they fail?**
- **H1 and H2:** the rehearsal sits near 0.5, so they are expected to be rejected. With about 27 fails the AUC's spread is wide (redraws spanned 0.3 to 0.68 with 11 to 16 fails), so a signal of 0.62 or more would show if it were there.
- **H3:** it is tied to H2. If the supervised score carries to the held entities at 0.642 or better, H3 is rejected.
- **H4:** it depends on how far the line moved; the rehearsal gave 0.078 (A) and 0.570 (B).

**What they cannot show:**
- **Which process step a fail comes from.** The signals are anonymous.
- **Whether a model refitted as production goes on would do better.** The rules fit once, on the known.
- **Other lines.**

## My mistakes so far

- **A regular expression in a figure script had one backslash too many;** the run stopped and it was fixed.

## Recommendation

Agree to the unit, the scores, H1 to H4 and their rules. I would then commit the checkpoint and run the test on the 523 held entities.

## After the test (2026-11-30)

You agreed on 2026-11-30. The rules were committed before any held entity was read, in two commits: 45507f5, whose staging missed most files (a pathspec error), and c4d6257, which completed it; no test ran between them. The test first scored stand-in B again and matched the rehearsal (`out/test-matches-rehearsal.csv`).

| # | Deciding number | Rehearsal | Verdict |
|---|---|---|---|
| H1 | PCA monitor AUC 0.546 (redraws 0.437 to 0.656) | 0.520; 0.488 | rejected, by 0.004 |
| H2 | supervised score AUC 0.600 (0.480 to 0.711) | 0.431; 0.441 | cannot tell |
| H3 | 0.642 − 0.600 = 0.042 | 0.211; 0.201 | cannot tell |
| H4 | 57 of 496 held passes flagged, 0.115 | 0.078; 0.570 | cannot tell |

Knowing the period reached 0.621; the held fails clustered (15 of 27 in one week; described after the tests, `out/after-held-by-week.csv`).

**Changed after the run:** nothing.

## What review found (2026-11-30)

An independent reviewer rebuilt the hold-back, the preparation, all four scores and every AUC with its own code (SVD, `t.test`, Wilcoxon) and matched them; entity scores correlate 0.9998 or more with the case's. The order of work is sound: the time stamps carry no label, nothing held was read before the rules. Each point below was checked again here and filed (`scripts/32-review-descriptions.R`, `out/after-review-*`).

**About the findings:**
- **H4's lower line was out of reach.** With no drift (random folds of the known) the monitor flags 0.070 of passes, its own training passes 0.080; a line at 0.05 could not be met. "Many later passes" does not stand; 0.115 is a modest rise. The inference that the line drifted, resting on stand-in B, is reworded.
- **H1 is rejected by 0.004** and lies inside what no signal gives (0.391 to 0.612): below the line, not shown to be nothing.
- **Knowing the period took labels as they came,** the frozen scores did not; it ties with the supervised score (difference −0.175 to 0.141) and moves with its window (0.546 to 0.621).
- **Why random cross-validation looks better** was stated, not tested. On the known its score follows time (−0.677), time alone gives 0.694, and within weeks it gives 0.487. F2 now rests on that, labelled found in review.
- **Smaller points:** the weekly range was 4% to 23%, not 13%; "fails cluster a little" mixed the trend in; the held rows were loaded into a cache with the rest, not read; 45507f5's message claims files it does not hold.

**About the rules:**
- **A line on a share of alarms needs the share with no change beside it.** Rule false-alarms-per-machine is extended.
- **Units in time order are validated forward in time,** and a number is set beside time alone. A new rule, validate-forward-in-time.
- **A baseline that learns as it goes must be named as such.** Rule say-what-a-held-back-set-is is extended.
