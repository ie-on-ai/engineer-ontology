# How to Work With Equipment Analytics, Cards, and Ontology

Start here if you are asking: **"What do I actually need to analyze my own equipment? Do I clone `equipment-cards`? Do I need R installed?"**

---

## 1. What You DO Need vs. What You Do NOT Need

| Item | Needed for your own equipment? | Notes |
|---|---|---|
| **`engineer-ontology` release archive** (`ea`, `onto`, `workbench/`, `skills/`, `docs/workflow.md`, `AGENTS.md`) | **Yes** | Standalone prebuilt binary + 20-case lookup workbench + MCP server. Zero DB, zero Rust, zero C compiler needed. |
| **One short JSON shape descriptor** (`my-machine.json`) | **Yes** (if checking method fit / similar cases) | ~7 lines naming your machine kind and data-shape ticks. Your raw plant CSV/Parquet files stay strictly on your machine. |
| **Your own analysis tool** (Python, R, MATLAB, Julia, or SQL) | **Yes** | `ea` and `onto` advise methods/rules and check your ontology books; **you** crunch your own sensor/log data in whatever stack your team runs. |
| **AI coding harness** (Claude Code, Codex, Gemini CLI, or Antigravity) | **Optional** (recommended) | `ea mcp --root workbench --print-config` wires the 9 lookup tools and bundled guides straight into the agent so you can ask in plain words. Every CLI command also runs manually. |
| **Clone `ie-on-ai/equipment-cards`** | **No** | Only needed if you want to download raw benchmark files and re-run the 5 full public reference cards. |
| **R (`Rscript`) installation** | **No** (for your own Python/SQL/MATLAB analysis) | Only needed if you want to re-run the R scripts in `equipment-cards` or automate `ea run` / `ea reproduce` on `cases/<case>/run.R`. |

### Q1. Should I clone `ie-on-ai/equipment-cards`?

| Your goal | Setup to pick | Clone `equipment-cards`? | Install R? |
|---|---|---|---|
| **Analyze your own equipment** (most engineers) | Unpack `engineer-ontology` release -> describe your data shape -> run your own Python / MATLAB / SQL / R scripts | **No** | **No** (unless you choose R) |
| **Build a growing team / plant casebook** | Create a clean private `my-workbench/` (starter command in Section 3 below) | **No** | **No** |
| **Audit or re-run the 5 public reference cards** (KAMP PVD, MetroPT-3, SECOM, Heavy Clay) | Clone **`ie-on-ai/equipment-cards`** + pin `ea` / `onto` | **Yes** | **Yes** (`Rscript` + listed packages) |

---

## 2. Four-Step Workflow With Your Own Equipment

```mermaid
flowchart LR
    S1["1. Unpack engineer-ontology<br/>(+ optional ea mcp --print-config)"] --> S2
    S2["2. Describe Data Shape (no raw CSV uploaded)<br/>7-line JSON -> ea methods, ea like, ea lessons"] --> S3
    S3["3. Checkpoint & Run Your Analysis<br/>Fix decision rules -> run Python / MATLAB / SQL / R"] --> S4
    S4["4. Carry Forward (optional private workbench)<br/>Save verdicts & approved rules -> ea write & check"]
    S4 -. "Next equipment problem starts here" .-> S2
```

### Step 1 — Unpack and connect your harness (under 5 minutes)

Download the archive for your OS from [Releases](https://github.com/ie-on-ai/engineer-ontology/releases) (`ea`, `onto`, `AGENTS.md`, `skills/equipment-analysis/SKILL.md`, `docs/workflow.md`, and `workbench/` are bundled together). Pass `--root workbench` when printing the MCP config so the absolute workbench path is baked in and works even when you open your agent inside your own private equipment-data folder:

```sh
./ea mcp --root workbench --print-config        # Claude Code, Codex, and Antigravity
./ea mcp --root workbench --print-config json   # Gemini CLI (~/.gemini/settings.json or .gemini/settings.json)
./ea --upgrade --apply                          # later: verify SHA256SUMS and replace binaries without touching workbench/
```

*(For Codex you can also run `codex mcp add ea -- <path-to-ea> mcp --root <path-to-workbench>`. For Antigravity, paste the `mcpServers` JSON into `~/.gemini/config/mcp_config.json`.)*

### Step 2 — Ask in plain words (or query by CLI) using your own data shape

Once `ea mcp` is connected, you do not need to memorize flags or hand-write JSON. Just tell Claude Code, Codex, Gemini CLI, or Antigravity in normal English or Korean:

- *"My centrifugal pump leaks — has anyone studied a leak?"* (`ea_like`)
- *"I have 1 Hz sensor data from one machine with a normal period and fault times. Draft `workbench/datasets/my-machine.json` from `lists/data-shape.json`, then check which methods fit and what went wrong in similar cases."* (`ea_methods`, `ea_like`, `ea_lessons`)
- *"Run the equipment preflight before we touch the data."* (`equipment-preflight` prompt + bundled guides)

As started here, all `ea mcp` tools are read-only (`readOnlyHint: true`). Started with `--decide`, the server also writes your answers on a case's desk to that case's `decisions.json`, and nothing else. The tools read only the ontology workbench and guides — your raw CSV/Parquet files stay local on your machine.

If you prefer to write the descriptor and run the CLI directly, drop a short shape file into `workbench/datasets/my-machine.json` (see [`workbench/lists/data-shape.json`](../workbench/lists/data-shape.json) for valid ticks):

```json
{
  "name": "my-machine",
  "access": "by-hand",
  "publish": { "decision": "no" },
  "shape": ["one-unit", "seconds", "normal-period", "fault-times"],
  "listing_holds_outcome": false
}
```

Then ask the ontology before writing a single line of analysis code:

```sh
./ea methods --root workbench --for my-machine          # which of the 40 methods your ticks allow
./ea like --root workbench --record my-machine          # nearest closed cases + traits no closed case had
./ea lessons --root workbench --machine air-compressor  # review catches and rules from similar equipment
```

### Step 3 — Checkpoint hypotheses, then crunch your data in your own stack

Set hypotheses, hold-back boundaries, and pass/fail decision rules on the known part first (`workbench/rules/working.md`). Then execute your feature extraction, signal checks, and statistical/ML tests on your local files in **Python (`pandas`/`scipy`/`scikit-learn`), SQL, MATLAB, Julia, or R**.

### Step 4 — Start your own private workbench cleanly (optional)

When you want to record closed cases and promote your team's approved rules for future problems, initialize a clean private workbench in 4 lines (copy `ontology.json` + `lists/` + `five-questions.md`, then run `ea write` to create `cases/index.json`):

```sh
mkdir -p my-workbench/cases my-workbench/datasets my-workbench/rules my-workbench/docs
cp workbench/ontology.json my-workbench/ && cp -R workbench/lists my-workbench/
cp workbench/docs/five-questions.md my-workbench/docs/
./ea write --root my-workbench && ./ea check --root my-workbench && ./onto check --root my-workbench
```

*(Or start from the 1-case minimal example in [`ea/demo/workbench/`](../ea/demo/workbench/). If you adapt rules from `workbench/rules/*.md` into your own `my-workbench/rules/`, reset each rule's `Last used` line to `not yet used` because `ea check` verifies that every `Last used` case id exists inside your workbench's `cases/`.)*

---

## 3. External Standards (`same_as`), Cross-Repo SQL, and RDF Turtle Export

Two optional features connect plain file books to external taxonomies and Semantic Web tooling without giving up plain JSON/Markdown as the source of truth.

### Link local items to ISO / SEMI / Wikidata (`same_as` + `prefixes`)

Any item object in `lists/*.json` can declare an optional `"same_as"` array of URIs or `scheme:value` IDs, and `ontology.json` can declare optional `"prefixes"` for expansion:

```json
// my-workbench/ontology.json (optional top-level prefixes)
{
  "version": 1,
  "prefix": "plant",
  "prefixes": {
    "iso14224": "https://example.org/standards/iso14224/",
    "wikidata": "https://www.wikidata.org/entity/"
  }
}
```

```json
// my-workbench/lists/equipment.json item
{
  "id": "centrifugal-pump",
  "title": "centrifugal pump",
  "same_as": ["iso14224:PU-CE", "wikidata:Q49617"]
}
```

`onto index` populates a normalized `same_as(list, id, target)` table so you can join equipment taxonomies across separate repositories or plant sites:

```sh
./onto sql --root plant-a --with b=plant-b \
  "SELECT a.id, b.id, a.target FROM same_as a JOIN b.same_as b ON a.list = b.list AND a.target = b.target"
```

### Export a derived RDF Turtle 1.1 graph (`onto export --format turtle`)

When integrating with `rdflib`, Protégé, or graph stores, emit a deterministic one-way Turtle view:

```sh
./onto export --format turtle --root workbench --out workbench.ttl
```

- Controlled lists become `skos:ConceptScheme` / `skos:Concept` (`owl:sameAs` from `same_as`, `skos:broader` from nested `under`).
- Records carry typed literals for scalar fields and object links for validated `uses`.
- Keep generated `.ttl` files private when exported from a private workbench.

### Semantic Web to File-First Quick Map

| Semantic Web concept | File-first equivalent in `ea` / `onto` |
|---|---|
| OWL / RDFS schema | `ontology.json` + `lists/*.json` |
| `URIRef` vs. `Literal` | Validated `uses` links vs. record scalar fields |
| Triplestore + SPARQL | `onto index` (`.onto/index.sqlite`) + `onto sql` / `ea mcp` |
| `SPARQL CONSTRUCT` | `ea export` (`cases`, `records`, `methods`, `hypotheses`, `lists`, `rules`) |
| `owl:sameAs` | Optional `"same_as"` entries on list items + `"prefixes"` in `ontology.json` |
| Turtle `.ttl` dump | `onto export --format turtle` |
