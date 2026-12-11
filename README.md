# engineer-ontology: Equipment-First File Ontology for AI Coding Harnesses

A server-free, zero-LLM **file ontology, Data Catalog, and typed Knowledge Graph** written in Rust (`ea`, `onto`), bundled with an **equipment-analysis skill (5 shop-floor questions + algorithm & hypothesis guides)** and a **casebook of 20 closed equipment-analysis cases** (5 full cards, and 15 carried as experience without their data).

Built to plug straight into terminal AI coding harnesses — **Claude Code**, **Codex**, and **Antigravity** — in under 5 minutes.

## Why This Exists

Since the 19th-century Industrial Revolution, **equipment** has been the physical engine of manufacturing productivity. Enterprise ontology platforms (Palantir, Snowflake, Databricks) solve company-wide governance and ERP write-back, but a plant engineer or small team does not need a year-long rollout or a graph database server to stop AI agents from picking wrong models or repeating past analytical mistakes.

- **Plain files stay the canonical source of truth** (version-controlled JSON & Markdown, zero vendor lock-in).
- **Deterministic checks fail loudly** whenever prose numbers, tags, datasets, or rules drift by even one byte.
- **Scales cleanly as volume grows:** start with plain files + ephemeral `.onto/index.sqlite` today → promote to persistent SQLite/FTS5 for hundreds–thousands of cases → layer a Vector DB strictly as a rebuildable derived index for unstructured repair logs and PDF manuals.

## Repository Layout

| Path | Role |
|---|---|
| `ea/`, `onto/`, `books/`, `frame/` | Zero-LLM Rust CLI tools (`ea`, `onto`) and shared libraries |
| `workbench/ontology.json` | Declarative Data Catalog & Knowledge Graph manifest (`lists` + `uses` edge rules) |
| `workbench/lists/` | 10 controlled vocabulary JSON files (12 typed lists: domains, equipment, machine parts, signals, data shapes, 39 methods, hypothesis kinds, hold-back rules, failure/pitfall tags) |
| `workbench/datasets/` | 20 public dataset manifests (`shape` ticks, signal context, `publish.decision: "yes"`) |
| `workbench/cases/` | 20 closed cases: 5 full cards with `case.json`, `tags.json`, `card.json`, scripts, and reports, and 15 carried as experience only (`case.json`, `tags.json`, verdicts; no data). How to read them: [`workbench/docs/casebook.md`](workbench/docs/casebook.md) |
| `workbench/rules/` | 44 analytical rules in 3 files, distilled from the 20 cases |
| `workbench/docs/five-questions.md` | The 5 shop-floor equipment questions |
| `skills/equipment-analysis/SKILL.md` | Agent skill wiring the 5 questions to algorithm selection and hypothesis verification |
| `AGENTS.md`, `CLAUDE.md` | Drop-in harness instructions for Claude Code, Codex, and Antigravity |

## Included 5 Public Equipment Cards

| Case folder | OT Domain | IT / DT Data Traits & Methods |
|---|---|---|
| `2026-11-23-heavy-clay-line` | Heavy-clay serial line | Stoppage & OEE logs; bottleneck time balance |
| `2026-11-23-kamp-pvd-coating` | Stainless-steel strip PVD coating line | Ion-source supply log with a coated-length counter; runs split by the counter; like-for-like comparison at one set value |
| `2026-11-23-metropt3-compressor` | Metro train air compressor | 1 Hz multivariate sensors; 4-step workflow; 4 dead sensors |
| `2026-11-30-secom-yield` | Semiconductor yield (590 sensors) | `pass-fail` row-per-run; PCA, Hotelling T², AUC |
| `2026-12-01-metropt-learned-detectors` | Metro train air compressor | Isolation Forest & Autoencoder vs. rule baselines |

*(Note: To keep this starter repository lightweight, raw data downloaders and shared R helpers are not duplicated here; for full R/Python data-download and case-script reruns, see [`ie-on-ai/equipment-cards`](https://github.com/ie-on-ai/equipment-cards).)*

*(The PVD card's data come from KAMP, the Korea AI Manufacturing Platform, and are not included or redistributed here. Download them from KAMP's page for the dataset, and cite them in KAMP's format, given in the card's `README.md`.)*

## The Casebook: 15 More Cases, Without Their Data

Fifteen more closed cases are carried as experience only: wind turbines (11), batteries (3) and a hydraulic rig. Each holds what was asked, the hypotheses with the rules fixed before each test, the verdicts and findings, and what an independent review caught. Their data, scripts and figures are not included; each dataset's record says where to get the data and on what terms.

`ea methods`, `ea like` and `ea lessons` read them, so an engineer who describes their own data in one record is pointed to the cases and rules that bear on it. The data stay on their machine. How to read the cases: [`workbench/docs/casebook.md`](workbench/docs/casebook.md).

## Use It on Your Own Equipment

The casebook answers the questions an engineer asks before an analysis. Your data stay on your machine: the tools read only the casebook and, when you give one, a short description of your data. In the commands below, `ea` stands for `cargo run --quiet --bin ea --`.

| Your question | Ask | What you get |
|---|---|---|
| My pump leaks. Has anyone studied a leak? | `ea like --root workbench --machine centrifugal-pump --fails leak` | The closed cases on the same machine kind, then in its group, then with the same failure on any machine (here 3), each with its data, methods and verdicts |
| My data are one machine read every second, with a normal period and the fault times. Which methods fit? | Copy any record in `workbench/datasets/` to `my-machine.json` and set its `shape` to `["one-unit", "seconds", "normal-period", "fault-times"]`. Then `ea methods --root workbench --for my-machine` | The methods, of the 39, that such data allow (here 5), each with when to use it and the cases that used it |
| Which closed cases had data like mine? | `ea like --root workbench --record my-machine` | The cases ranked by the ticks they share with your data, and the ticks no closed case has |
| I plan to forecast a degradation path. What went wrong for others? | `ea lessons --root workbench --method path-forecast` | What the reviews caught with that method on any machine, and the rules that came of it (here 38 lessons in 4 cases) |
| Can a battery's end of life be warned of early? | `ea hypotheses --root workbench --machine battery-cell` | Each hypothesis tested on battery cells, with its verdict (here 19) |
| What has been covered, and where are the gaps? | `ea coverage --root workbench` | Cases by machine group and question, methods by use, verdicts by kind, and data shapes by record |

The ticks a record can take are in `workbench/lists/data-shape.json`, and the machine kinds and failures are in `workbench/lists/equipment.json` and `workbench/lists/goes-wrong.json`. An AI agent can take the same steps with the skill in [`skills/equipment-analysis/`](skills/equipment-analysis/SKILL.md).

## 5-Minute Quick Start

Requires Rust (`cargo`).

```sh
# 1. Build and verify all unit & integration tests
cargo test

# 2. Verify every book, dataset manifest, tag, card, and rule in workbench/
cargo run --quiet --bin ea -- check --root workbench
cargo run --quiet --bin onto -- check --root workbench

# 3. Ask which of the 39 methods fit a dataset's shape (Algorithm Selection Guide)
cargo run --quiet --bin ea -- methods --root workbench --for uci-secom

# 4. Find nearest closed cases & cross-machine pitfalls (Hypothesis & Verification Guide)
cargo run --quiet --bin ea -- like --root workbench --record metropt-3
cargo run --quiet --bin ea -- lessons --root workbench

# 5. Build the ephemeral SQLite Knowledge Graph index and run read-only SQL
cargo run --quiet --bin onto -- index --root workbench
cargo run --quiet --bin onto -- sql --root workbench "SELECT list, COUNT(*) AS items FROM item GROUP BY list ORDER BY list"
```

## Wiring Into Claude Code, Codex, or Antigravity

Copy the pre-flight and post-flight loop from [`AGENTS.md`](AGENTS.md) into your project's `AGENTS.md` / `CLAUDE.md`. No server, vector DB, or MCP auth is required to get started.

## Licenses

- **Code:** MIT License ([`LICENSE`](LICENSE))
- **Text, docs, vocabularies, skills:** CC BY 4.0 ([`CONTENT-LICENSE.md`](CONTENT-LICENSE.md))
- **Datasets:** Public third-party datasets keep their original terms recorded in `workbench/datasets/*.json`; raw data files are not bundled.
