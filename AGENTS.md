# Agent Harness Instructions (`AGENTS.md`)

This repository is designed for AI coding harnesses (**Claude Code**, **Codex**, **Antigravity**) working on equipment-data analysis with a file-first ontology.

## Core Principle

**The work starts from the machine, not from the data file.**
Before writing any analysis code, map the request to one of the five shop-floor questions in `workbench/docs/five-questions.md` and read `skills/equipment-analysis/SKILL.md`.

## Mandatory Pre-Flight Loop (Before Writing Analysis Code)

1. **Filter valid algorithms by data shape:**
   ```sh
   cargo run --quiet --bin ea -- methods --root workbench --for <dataset-id>
   ```
   Choose only from methods whose prerequisites match the dataset's recorded `shape`.
2. **Inspect nearest closed cases & uncovered traits:**
   ```sh
   cargo run --quiet --bin ea -- like --root workbench --record <dataset-id>
   ```
   Explicitly note any data trait not covered by closed cases.
3. **Read cross-machine review pitfalls & rules:**
   ```sh
   cargo run --quiet --bin ea -- lessons --root workbench --method <method-id>
   ```
   Fix hold-out splits, hypothesis kinds (`workbench/lists/hypothesis-kinds.json`), and decision rules before inspecting held-out test data.

## Mandatory Post-Flight Gate (Before Closing Any Case)

4. **Verify deterministic file consistency:**
   ```sh
   cargo run --quiet --bin ea -- check --root workbench
   cargo run --quiet --bin onto -- check --root workbench
   ```
   Both commands must exit `0` (`ea check` prints `books ok`). Never commit `.onto/index.sqlite`.
