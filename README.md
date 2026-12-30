# engineer-ontology: Equipment-First File Ontology for AI Coding Harnesses

A server-free, zero-LLM **file ontology, Data Catalog, and typed Knowledge Graph** written in Rust (`ea`, `onto`), bundled with an **equipment-analysis skill (5 shop-floor questions + algorithm & hypothesis guides)** and a **casebook of 20 closed equipment-analysis cases** (5 full cards, and 15 carried as experience without their data).

Built to plug straight into AI coding harnesses — **Claude Code**, **Codex**, **Gemini CLI**, and **Antigravity** — in under 5 minutes.

**Questions or requests?** Ask in [Discussions](https://github.com/ie-on-ai/engineer-ontology/discussions/categories/q-a), or open an [issue](https://github.com/ie-on-ai/engineer-ontology/issues) for a bug or a feature you need. Korean or English, both are fine (한국어로 쓰셔도 됩니다).

## Try It in One Minute (No Install)

### 1. First checks in your browser (첫 점검)

[**Open First checks (첫 점검) →**](https://ie-on-ai.github.io/engineer-ontology/try/)

Need no terminal, no GitHub account, and no install. Pick your machine, what goes wrong, and what your data has — in Korean or English. The page answers from the 20 closed cases in this repository: which methods your data allows, what to record to unlock more, the nearest closed cases, and mistakes to avoid first. One button copies a short brief to paste into whatever AI assistant your plant allows; nothing you pick or type leaves your browser.

### 2. One-click bundle for Claude Desktop (macOS & Windows)

Download `engineer-ontology-v<version>.mcpb` from the [Releases page](https://github.com/ie-on-ai/engineer-ontology/releases) and double-click it to install in Claude Desktop (macOS on Apple silicon and Windows x86_64). Then ask *"오늘 내가 할 일이 뭐지?"* or *"what should I check on a leaking compressor?"*.

The bundle packs `ea`, the 20-case public workbench, and the bundled guides, and runs read-only (`ea mcp --root workbench`, without `--decide`). For saving decisions on a case desk or running `ea` on your own casebook, see [Install](#install) and [Ask in Plain Words](#ask-in-plain-words-claude-code-codex-gemini-cli-antigravity).

## Start With One Question: What Do I Need to Do Today?

An analysis often ends with a question the data cannot answer: is a strange day a fault, or did nobody write it down? Such questions usually sit at the end of a long report. Here the day starts with them. Ask your assistant *"What do I need to do today?"* or *"오늘 내가 할 일이 뭐지?"*, and a short list comes up in the conversation: what only you can answer, and what the agent decided for you, which you may overrule. Each has a button to answer, keep or overrule:

<img src="docs/images/what-do-i-need-to-do-today.png" width="560" alt="A chat. The question: What do I need to do today? Below it a list. Only you can answer, 1: eight days look like the reported leaks, but nobody reported one, what happened on them, with a button Answer. Decided by the agent, 1: test this line on new data, line 40%, with the buttons Keep and Overrule. Decided by you, 0">

*T3 Code with Claude, on public data: the air compressor of a metro train, [MetroPT-3](https://doi.org/10.24432/C5VW3R) (INESC TEC / University of Porto, CC BY 4.0). The case comes with the download. If your assistant can also see your mail or calendar, it may put those in the same answer.*

*Answer* opens the case with its chart, its question and the choices. A choice shows on the chart what it would change:

<img src="docs/images/case-desk.png" width="560" alt="The case opened: a chart of seven months of days with 7 reported leak days and 8 similar days marked, the question what happened on those eight days, and three choices: they were leaks, something else loaded it, nobody can say. Below it the agent's own decision with a button Overrule">

We call this page a **case desk**. To try it in Claude Desktop, unpack the [download](#install), add this to `mcpServers` in the app's settings file (Settings, Developer, Edit Config), with the folder you unpacked in place of `/absolute/path/to`, and restart the app:

```json
{
  "mcpServers": {
    "ea": {
      "command": "/absolute/path/to/ea",
      "args": ["mcp", "--root", "/absolute/path/to/workbench", "--decide"]
    }
  }
}
```

`workbench/` is the casebook of 20 public cases, and one of them, [the train compressor](workbench/cases/2026-11-23-metropt3-compressor/), has one question only a person can answer, and one decision of the agent's. On your own books, use your own folder as the `--root`.

- **Only what needs you is asked.** A question is put to you only when the answer is something you know and the files do not: what happened on a day, or what a stop costs. Everything else the agent decides, and shows you with its reason. A decision of the agent's stands until you overrule it, and *Keep* settles it.
- **On the page** you look at any point of the chart, see what each choice would change, drag a line where a question has one, and save. A point can also carry a picture of the case, such as a map or a photograph. You can also just say your answer in the conversation.
- **What you save** goes to the case's own `decisions.json`, with the question as you saw it and the date. The file only grows: a changed mind is a new entry. Nothing else is written, and without `--decide` nothing at all.
- **In English and Korean.** The page follows the application's language and has a button for the other one. Both texts are written with the case, never translated on the spot.
- **On your own case**, an agent writes `cases/<id>/desk.json` when the case closes: one to three points, each with two to four choices, and for each either the agent's own pick or what only you can supply. `ea check` holds it against the case, the chart's file and the decisions. `ea desk` prints the same list in any terminal. One of the 20 public cases has a desk so far.
- **Where the page opens:** it is an MCP App. It was tried in Claude Desktop and in T3 Code with Claude, both on macOS. In a terminal (Claude Code, also inside a multiplexer such as Rex) there is no chart: the same question is answered in words, and you give your answer in words too. Use `--decide` only with a client that keeps the page's own tools from the agent, as these two do: elsewhere an agent could save an answer as if you had given it on the page.

## Ask in Plain Words (Claude Code, Codex, Gemini CLI, Antigravity)

You do not need to memorize `ea` flags or hand-write JSON to use the casebook. Connect the bundled MCP server (`ea mcp`) once, then ask your AI coding assistant in normal English or Korean — it calls the read-only look-up tools over the 20 closed cases and bundled guides and answers from what they return.

### 1. Connect once (3 lines)

Unpack the release archive for your OS (see [Install](#install)) and print the config with `--root workbench` baked in as an absolute path, so the agent finds the casebook even when you open it inside your own equipment-data folder:

```sh
cd engineer-ontology-v0.6.0-<your-os>
./ea mcp --root workbench --print-config        # Claude Code, Codex, and Antigravity
./ea mcp --root workbench --print-config json   # Gemini CLI (or any mcpServers JSON client)
```

- **Claude Code:** run the printed `claude mcp add ea -- ...` command, or drop the printed `.mcp.json` into your project.
- **Codex:** paste the printed `[mcp_servers.ea]` block into `~/.codex/config.toml` (or run `codex mcp add ea -- <path-to-ea> mcp --root <path-to-workbench>`).
- **Gemini CLI:** paste the `--print-config json` `mcpServers` block into `~/.gemini/settings.json` (global) or `.gemini/settings.json` (project), then verify with `/mcp list`.
- **Antigravity:** paste the printed `mcpServers` block into `~/.gemini/config/mcp_config.json`.

*(Running from a git clone instead of a release archive? Pass `--guides .` too so `ea_list_guides` also serves `skills/equipment-analysis/SKILL.md` and `docs/workflow.md`.)*

**Or run it with Docker**, with nothing to unpack. The image holds `ea`, the casebook and the guides, for x86_64 and arm64:

```sh
claude mcp add ea -- docker run -i --rm ghcr.io/ie-on-ai/engineer-ontology:0.6.0
```

For a client that takes `mcpServers` JSON:

```json
{
  "mcpServers": {
    "ea": {
      "command": "docker",
      "args": ["run", "-i", "--rm", "ghcr.io/ie-on-ai/engineer-ontology:0.6.0"]
    }
  }
}
```

To ask about your own casebook (a folder that holds `cases/` and `datasets/`), mount it read-only and start the server on it:

```sh
docker run -i --rm -v /absolute/path/to/casebook:/data:ro ghcr.io/ie-on-ai/engineer-ontology:0.6.0 --root /data
```

### 2. Ask in normal words

| You say to Claude / Codex / Gemini / Antigravity | MCP tool / prompt | What the server returns |
|---|---|---|
| *"What do I need to do today?"* / *"오늘 내가 할 일이 뭐지?"* | `ea_desk` | What only you can answer on the closed cases, what the agents decided there, and [the page to answer or overrule on](#start-with-one-question-what-do-i-need-to-do-today) (the train compressor among the 20 public cases has one of each) |
| *"My centrifugal pump leaks — has anyone studied a leak?"* / *"펌프 누설 사례 있어?"* | `ea_like` | Nearest closed cases by machine, group, or failure, with verdicts, review catches, and rules (`3` leak cases here) |
| *"I have 1 Hz data from one machine with a normal period and fault times. Draft `my-machine.json` and check which methods fit."* | `ea_methods` | Agent drafts the 7-line shape file from `workbench/lists/data-shape.json`, then lists fitting methods out of 40 (`5` for `metropt-3` ticks) |
| *"I plan to forecast a degradation path — what went wrong for others?"* / *"열화 경로 예측할 때 흔한 실수 알려줘"* | `ea_lessons` | Every review catch and rule added for that method across machines (`38` lessons in `4` cases for `path-forecast`) |
| *"What hypotheses were tested on battery cells and how did they turn out?"* | `ea_hypotheses` | Tested hypotheses with `supported`, `rejected`, or `cannot tell` verdicts (`19` on `battery-cell`) |
| *"Show me the MetroPT-3 compressor case in full."* | `ea_show` | Full case context, hypotheses, verdicts, findings, and review notes |
| *"What equipment groups and questions are covered, and where are the gaps?"* | `ea_coverage` | Four grids: cases by group × question, methods by use, hypotheses by verdict, data shapes by record |
| *"Check that our ontology books still agree."* | `ea_check` | Deterministic integrity check (`books ok (20 done, 0 in progress)` or one line per mismatch) |
| *"Run the equipment preflight before we touch the data."* / *"데이터 보기 전에 사전 점검부터 해줘"* | `equipment-preflight` prompt + `ea_list_guides` / `ea_read_guide` | Walks the 5 shop-floor questions, rules, `ea_check`, `ea_like`, `ea_methods`, `ea_lessons`, and `ea_hypotheses` before any analysis code runs |

### What an answer looks like

The question below was asked of the 20 public cases. The agent says first that the match is not close, then what the case found, with its numbers:

<img src="docs/images/ask-a-leaking-pump.png" width="640" alt="A chat. The question: My pump leaks. Find the closest closed case, read it in full, and tell me in a few sentences what it found. The answer names the UCI hydraulic rig case, says it is not a close match, and gives its finding: the leak shows in the steady part of a load step, 7.25 against 0.83 pooled standard deviations for the whole-cycle average">

*T3 Code with Claude Opus 5.5. Asking it to read the case in full is worth the words: the look-up gives only each verdict, and the case gives the numbers behind it.*

<details>
<summary>What the agent receives from the tool (verbatim)</summary>

For *"My centrifugal pump leaks — has anyone studied a leak?"*, the agent calls `ea_like` with `{"machine": "centrifugal-pump", "fails": "leak"}` and receives this output from `workbench/` (first of 3 matching leak cases shown; `2026-11-28-hydraulic-rig-condition` and `2026-12-01-metropt-learned-detectors` follow in the same response):

```text
Same machine kind: centrifugal pump (no closed case)

Same group: Fluid machines (no other closed case)

Same failure: leak (3 closed cases)

2026-11-23-metropt3-compressor    MetroPT-3 compressor
  data          one metro compressor, 7 months, 4 reported leaks
  machine       air compressor: air circuit of a metro train's air production unit
  goes wrong    leak
  question 5    faults in service    held back outcomes only
  methods       repeated-event; own-baseline
  H1 shows      supported
      During each reported air leak the compressor works more: the share of recorded time under load
      is higher than in the two weeks before.
  H2 shows      supported
      During each reported air leak the rest between loads is shorter: pressure falls back to the
      start level faster.
  H3 warns      rejected
      A simple daily watch on the under-load share would have warned before the reported start,
      without many false alerts.
  H4 warns      rejected
      An hourly watch on the under-load share would have warned in the 24 hours before the reported
      start, without many false alerts.
  review        - H1 and H2 are close to one result, not two: on days under load nearly all day the
                  rest is a single reading of 10 s, the sampling floor.
                - The daily grain dilutes short windows: failure 2's window is 6.5 hours overnight
                  across two days, and failure 4's is 4.5 hours.
                - H3 is rejected on the warning part alone: it warned for 0 of 4; its false-alert
                  share, 16.5%, is under the 20% rejection line.
                - The 'alerts in the 14 days before' in out/h3-warnings.csv are not warnings; they
                  fall on or just after high days that have no report (F3).
                - The git history does not show that the hourly rule (H4) was written before its
                  test ran; from now on a rule is committed before its test is run.
  rules         detect-is-not-predict, reports-are-not-the-full-record
```

</details>

- **Your plant data stay local:** as started above, every `ea mcp` tool is read-only (`readOnlyHint: true`). Only with `--decide` does the server write, and then only the answers you give on [a case's desk](#start-with-one-question-what-do-i-need-to-do-today). It reads only the ontology workbench and guides — never your raw CSV/Parquet files unless you explicitly ask the agent to analyze files in your own folder.
- **No R or `equipment-cards` required:** describe your data in plain words, let the agent draft `my-machine.json`, and run your actual sensor analysis in Python, MATLAB, SQL, Julia, or R (see [`docs/workflow.md`](docs/workflow.md)).

## See the Loop in One Minute

`ea/demo/` holds a small made-up workbench: one pump case, tested but not yet closed. One script closes it and asks the workbench before and after (the first run builds `ea` with cargo):

```sh
sh ea/demo/loop.sh
```

<details>
<summary>What the script prints</summary>

```text
# A made-up workbench: one pump case, tested but not closed. What has the workbench learned?

$ ea lessons --machine centrifugal-pump
no lesson

# The case closes: its verdicts go in, and the engineer approves the rule it found.

$ ea write
wrote cases/index.json

$ ea check
books ok (1 done, 0 in progress)

# The next analysis, on another pump, asks first:

$ ea lessons --machine centrifugal-pump
pump-seal  Pump seal
    centrifugal pump; own-baseline
    review  The first count took in the day of the seal change itself.
    rule    count-first: Count the units and the events before any statistics.

2 lessons in 1 closed case

$ ea like --record pump-b
Like data: pump-b has one-unit, normal-period, slow
  no closed case has: slow

  2 shared  pump-seal  Pump seal
      one-unit, normal-period
  (ea show CASE gives a case's verdicts, what review caught and the rules it added)
```

</details>

Before the case closes, the workbench has nothing to serve. Once its verdicts are in and the engineer approves the rule it found, `ea check` passes, and the next analysis on a pump is served that rule. `ea like` also names the one trait of the new data that no closed case has. What the script prints is pinned in `ea/demo/loop.txt`: `cargo test` fails if `ea` ever prints anything else.

## How It Grows

The workbench grows with every case you close. Nothing in it learns on its own: AI proposes the hypotheses and the rules, the engineer approves each rule when the case closes, and `ea check` refuses books that disagree with each other. Each analysis runs in three parts, as the PVD coating case did:

![A flow chart of the order of work handed to AI, in eight steps. Make: 1 the ontology serves fitting methods and past lessons, 2 AI lays out the machine and data first, 3 proposes seven hypotheses and stops, 4 the engineer sets the direction at the checkpoint. Test: 5 AI writes the deciding numbers and tests by script, 6 the analysis repository assembles and checks the verdicts. Carry forward: 7 AI feeds new rules and template sections back into the repository, 8 the ontology files the case with its tags, and the next case starts again at 1](docs/images/how-it-grows-loop.png)

*The order of work of the PVD coating case, and who did each step. Drawn from the case's plans and record; not data. From [Ontology, part 2](https://ie-on-ai.blogspot.com/2026/12/equipment-ontology-for-automating.html).*

- **Make.** Before any analysis code, AI asks the workbench: `ea methods` for the methods the data allow, `ea like` for the closed cases with similar data, and `ea lessons` for what their reviews caught and the rules they left. AI then lays out the machine and the data first (a full count of every file, what one run is, pictures), proposes hypotheses, each with what we would see if it is true and if it is false, and stops. The engineer sets the direction at one checkpoint.
- **Test.** The number that decides each hypothesis is written into the plan before its test runs. Each hypothesis has one script that writes one verdict file, and the verdicts are collected by script, never typed by hand. A second AI reviews the plans and the results.
- **Carry forward.** The case closes with its tags and the rules it found, once the engineer approves them, and `ea check` and `onto check` both pass. The next analysis starts again at step 1, and is served those rules.

[`skills/equipment-analysis/SKILL.md`](skills/equipment-analysis/SKILL.md) wires the look-ups before any analysis code and the check before closing a case into Claude Code, Codex or Antigravity; [Ontology, part 1](https://ie-on-ai.blogspot.com/2026/12/snowflake-and-databricks-shipped.html) walks through the four commands.

The PVD coating case, [`workbench/cases/2026-11-23-kamp-pvd-coating`](workbench/cases/2026-11-23-kamp-pvd-coating), went round this loop. Its data come from KAMP and are not included here (see the note under the cards below). Its record in the workbench begins (here `ea` stands for `cargo run --quiet --bin ea --`):

```text
$ ea show --root workbench 2026-11-23-kamp-pvd-coating
2026-11-23-kamp-pvd-coating    KAMP PVD coating    done
PVD coating machine PVD06: what normal operation looks like and what stands out

  question      2. Is it running right?
  data          one Korean coil-coating line, 5 months
  records       kamp-pvd72
  machine       PVD coater (Chamber process tools): ion source of a coil coating line
  goes wrong    drift with no failure
  faults        none
  held back     none
  methods       repeated-event
```

Asked by its machine kind, the workbench now serves the case's four rules, and the rule on charts it extended, to the next analysis. The five lessons found by independent review are cut here:

```text
$ ea lessons --root workbench --machine pvd-coater
2026-11-23-kamp-pvd-coating  KAMP PVD coating
    PVD coater; repeated-event
    rule    one-series-check: Before treating a file as one time series, test that time never steps
            backward along the row order.
    rule    change-driven-rows: Find out whether rows are written on a clock or on change, before
            reading a row count or a gap.
    rule    position-not-time: On a continuous line, compare signals at the same position along the
            product, not at the same clock time.
    rule    fix-the-decision-rule: Write the number that will decide a hypothesis before running its
            test, and build the rule on the stretch you mean to measure.
    extends charts-in-hanji: Draw charts with `gghanji`: the Hanji light theme, palette colours, and
            a transparent background.

10 lessons in 1 closed case
```

Later cases took the rules up. From each rule's tags in the workbench and its "Last used" line in `workbench/rules/`:

| Rule | Where it came from in the PVD case | In other public cases |
|---|---|---|
| `one-series-check` | The file was five tables joined end to end | Extended by a wind turbine case; last used by a battery case |
| `change-driven-rows` | Gaps in the record (H5) | Last used by a wind turbine case |
| `position-not-time` | Current compared at the same position along the strip (H1) | Only the PVD case so far |
| `fix-the-decision-rule` | H2, which could not be judged: its rule read from the counter reset, not from the stretch it meant to measure | Extended by five cases (a compressor, a battery and three wind turbine cases); last used by a fourth wind turbine case |

## When Several Agents Work One Case

An analysis, a redesign, a test and the close may each be done by another agent that starts fresh. Then four things go wrong on the way: a stage builds on a file that changed since, a caveat is dropped, a predicted number comes out as a measured one, and the case closes with something still owed. New in v0.6.0, `ea handoff` catches all four from a small file beside what was handed over. A case that one agent works from start to end needs none of this.

Each stage puts its files in `cases/<id>/handoffs/1-analysis/`, `2-redesign/` and so on:

```text
$ ea handoff write pump-seal analysis --by agent-1
wrote cases/pump-seal/handoffs/1-analysis.json
$ ea handoff check
handoffs ok (1 case, 1 manifest)
```

- **The manifest** names each file and each earlier manifest by SHA-256, the claims on the case's hypotheses (`predicted`, `measured`, `decided` or `demo-fixture`), and what is still owed. The agent adds the claims and what it leaves owed, and runs `write` again. The next stage takes over what is still owed.
- **The check** refuses a file that changed, a stage built on a replaced revision, a caveat that was dropped or reworded, and a measured claim that rests on a predicted file. `ea check` asks the same of every closed case, and lets one close only when what is still owed is written down where a person sees it.
- **For another tool:** `ea handoff export CASE --ceg` prints a closed case as a `ceg-source-1` document in JSON: each hypothesis with its verdict, what is still owed, and the files they rest on.

The digests show that a file changed. They are not a signature, and do not show who wrote it. None of the 20 public cases was worked this way, so none has handoffs yet.

## Graph & Coverage Explorer

[**Explore the 20 public cases live →**](https://ie-on-ai.github.io/engineer-ontology/)

[`ea/explorer/`](ea/explorer/) is a zero-backend static viewer over the publishable JSON written by `ea export` (`cases.json`, `records.json`, `methods.json`, `hypotheses.json`, `lists.json`, `rules.json`). It includes a Hanji Light/Dark theme toggle (`?theme=light|dark`, following `prefers-color-scheme`) alongside an `EN | 한국어` language toggle (English default, or `?lang=ko`), and syncs the equipment-group × five-question coverage matrix with an interactive four-layer graph (Cases, Hypothesis kinds, Methods, Rules), instant search (`/` or `⌘K`), 1-hop neighborhood highlighting, clickable verdict/kind pills, optional `media.json` figures, and a presentation tour (`T`, `←` / `→`).

![Graph & Coverage Explorer showing the 20-case public workbench, coverage matrix, four-layer graph, and KAMP PVD coating inspector](docs/images/graph-explorer.png)

Run it locally against this repository's `workbench/`:

```sh
cargo run --quiet --bin ea -- export --root workbench
python3 -m http.server 8000
# Open http://localhost:8000/ea/explorer/?data=../../workbench/export
```

Or open [`ea/explorer/index.html`](ea/explorer/index.html) directly from disk (`file://`) and click **Load folder…** to select `workbench/export/`. See [`ea/explorer/README.md`](ea/explorer/README.md) for optional `media.json` and `tour.json` manifests.

## Why This Exists

Since the 19th-century Industrial Revolution, **equipment** has been the physical engine of manufacturing productivity. Enterprise ontology platforms (Palantir, Snowflake, Databricks) solve company-wide governance and ERP write-back, but a plant engineer or small team does not need a year-long rollout or a graph database server to stop AI agents from picking wrong models or repeating past analytical mistakes.

- **Plain files stay the canonical source of truth** (version-controlled JSON & Markdown, zero vendor lock-in).
- **Deterministic checks fail loudly** whenever prose numbers, tags, datasets, or rules drift by even one byte.
- **Scales cleanly as volume grows:** start with plain files + ephemeral `.onto/index.sqlite` today → promote to persistent SQLite/FTS5 for hundreds–thousands of cases → layer a Vector DB strictly as a rebuildable derived index for unstructured repair logs and PDF manuals.

## Repository Layout

| Path | Role |
|---|---|
| `ea/`, `onto/`, `books/`, `frame/` | Zero-LLM Rust CLI tools (`ea`, `onto`) and shared libraries |
| `ea/explorer/` | Static Hanji light Graph & Coverage Explorer consuming `ea export` JSON and optional `media.json` |
| `ea/try/` | Static First checks (첫 점검) page consuming `ea export --first-checks` JSON, in Korean and English, with zero network requests after load |
| `ea/demo/` | A made-up workbench and `loop.sh`, the loop in one minute; its printout is pinned in `loop.txt`. `desk/` is a made-up workbench with two decisions of the agent's to keep or overrule |
| `ea/desk/` | The page of a case's desk, its tests (`node --test ea/desk/test.mjs`), and a stand-in host to see it in a browser |
| `workbench/ontology.json` | Declarative Data Catalog & Knowledge Graph manifest (`lists` + `uses` edge rules) |
| `workbench/labels/` | Korean labels (`ko.json`) and example setup (`first-checks.json`) for the First checks page |
| `workbench/lists/` | 10 controlled vocabulary JSON files (12 typed lists: domains, equipment, machine parts, signals, data shapes, 40 methods, hypothesis kinds, hold-back rules, failure/pitfall tags) |
| `workbench/datasets/` | 20 public dataset manifests (`shape` ticks, signal context, `publish.decision: "yes"`) |
| `workbench/cases/` | 20 closed cases: 5 full cards with `case.json`, `tags.json`, `card.json`, scripts, and reports, and 15 carried as experience only (`case.json`, `tags.json`, verdicts; no data). How to read them: [`workbench/docs/casebook.md`](workbench/docs/casebook.md) |
| `workbench/rules/` | 44 analytical rules in 3 files, distilled from the 20 cases |
| `workbench/docs/five-questions.md` | The 5 shop-floor equipment questions |
| `docs/workflow.md` | Onboarding FAQ ("Do I need `equipment-cards` or R?"), 4-step workflow, `same_as`, and Turtle export |
| `skills/equipment-analysis/SKILL.md` | Agent skill wiring the 5 questions to algorithm selection and hypothesis verification |
| `.github/` | The Pages and release workflows, plus their scripts: OS archives, third-party license notices, and the cross-platform Claude Desktop bundle (`build-mcpb.py`, `verify-mcpb.py`) |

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

> **Before you start — what do I need vs. not need?**
> - **You DO need:** (1) the unpacked `engineer-ontology` release archive (`ea`, `onto`, `workbench/`, `skills/`, `docs/workflow.md`), (2) one 7-line JSON shape descriptor for your dataset (keeping all raw plant data on your machine), and (3) your own analysis tool (**Python**, R, MATLAB, Julia, or SQL) for analyzing your sensor/log files.
> - **You do NOT need:** to clone [`ie-on-ai/equipment-cards`](https://github.com/ie-on-ai/equipment-cards) or install R (`Rscript` + `equipment-cards` are only needed if you want to re-run the R scripts in the 5 public reference cards via `ea run` / `ea reproduce`). See the step-by-step guide and clean private-workbench starter in [`docs/workflow.md`](docs/workflow.md).

The casebook answers the questions an engineer asks before an analysis. Your data stay on your machine: the tools read only the casebook and, when you give one, a short description of your data. In the commands below, `ea` stands for `cargo run --quiet --bin ea --`:

| Your question | Ask | What you get |
|---|---|---|
| My pump leaks. Has anyone studied a leak? | `ea like --root workbench --machine centrifugal-pump --fails leak` | The closed cases on the same machine kind, then in its group, then with the same failure on any machine (here 3), each with its data, methods and verdicts |
| My data are one machine read every second, with a normal period and the fault times. Which methods fit? | Copy any record in `workbench/datasets/` to `my-machine.json` and set its `shape` to `["one-unit", "seconds", "normal-period", "fault-times"]`. Then `ea methods --root workbench --for my-machine` | The methods, of the 40, that such data allow (here 5), each with when to use it and the cases that used it |
| Which closed cases had data like mine? | `ea like --root workbench --record my-machine` | The cases ranked by the ticks they share with your data, and the ticks no closed case has |
| I plan to forecast a degradation path. What went wrong for others? | `ea lessons --root workbench --method path-forecast` | What the reviews caught with that method on any machine, and the rules that came of it (here 38 lessons in 4 cases) |
| Can a battery's end of life be warned of early? | `ea hypotheses --root workbench --machine battery-cell` | Each hypothesis tested on battery cells, with its verdict (here 19) |
| What has been covered, and where are the gaps? | `ea coverage --root workbench` | Cases by machine group and question, methods by use, verdicts by kind, and data shapes by record |

The ticks a record can take are in `workbench/lists/data-shape.json`, and the machine kinds and failures are in `workbench/lists/equipment.json` and `workbench/lists/goes-wrong.json`. An AI agent can take the same steps with the skill in [`skills/equipment-analysis/`](skills/equipment-analysis/SKILL.md).

## Install

### Download

Each release on the [Releases page](https://github.com/ie-on-ai/engineer-ontology/releases) carries `ea` and `onto` built for four systems, ready to run without Rust or a C compiler:

| System | Archive |
|---|---|
| macOS 11 or later, Apple silicon | `engineer-ontology-v0.6.0-aarch64-apple-darwin.tar.gz` |
| Linux, x86_64 | `engineer-ontology-v0.6.0-x86_64-unknown-linux-musl.tar.gz` |
| Linux, arm64 | `engineer-ontology-v0.6.0-aarch64-unknown-linux-musl.tar.gz` |
| Windows, x86_64 | `engineer-ontology-v0.6.0-x86_64-pc-windows-msvc.zip` |
| Claude Desktop (macOS Apple silicon & Windows x86_64, read-only) | `engineer-ontology-v<version>.mcpb` |

The Linux programs are linked statically, so they run on any distribution, and the Windows programs carry the C runtime, so they need no Visual C++ Redistributable. Each archive holds the two programs, this README, the licenses, `THIRD-PARTY-LICENSES.md` (the notices of the crates built into the programs and, in the Linux archives, of musl, the C library linked in), [`docs/workflow.md`](docs/workflow.md), `skills/` (`equipment-analysis/SKILL.md`), `workbench/` (`docs/` + `rules/`), and `desk-demo/`, the made-up workbench for [the case desk](#start-with-one-question-what-do-i-need-to-do-today). The [release workflow](.github/workflows/release.yml) builds each one on a GitHub-hosted machine of its own system, after the tests have passed there, and runs it from the archive before the release. The macOS archives since v0.5.0 are the exception: they were built on the maintainer's own Mac with the same steps. `SHA256SUMS` gives the SHA-256 of each archive.

On macOS and Linux, with the archive and `SHA256SUMS` in one folder:

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing                     # macOS; on Linux: sha256sum -c SHA256SUMS --ignore-missing
tar -xzf engineer-ontology-v0.6.0-aarch64-apple-darwin.tar.gz
cd engineer-ontology-v0.6.0-aarch64-apple-darwin
./ea --version
./ea check --root workbench
./ea methods --root workbench --for uci-secom
./onto index --root workbench
```

On Windows, in PowerShell:

```powershell
Get-FileHash -Algorithm SHA256 engineer-ontology-v0.6.0-x86_64-pc-windows-msvc.zip   # compare with its line in SHA256SUMS
Expand-Archive engineer-ontology-v0.6.0-x86_64-pc-windows-msvc.zip -DestinationPath .
cd engineer-ontology-v0.6.0-x86_64-pc-windows-msvc
.\ea.exe --version
.\ea.exe check --root workbench
.\ea.exe methods --root workbench --for uci-secom
.\onto.exe index --root workbench
```

The programs are not signed. When macOS will not open `ea` because it cannot check it for malicious software, remove the mark the download left: `xattr -d com.apple.quarantine ea onto`. When Windows SmartScreen stops a program, choose "More info", then "Run anyway".

`ea reproduce` runs a case again from its data. It needs git, curl and R's `Rscript` on `PATH`, and a workbench that git tracks, such as a clone of this repository.

### Upgrade

Both `ea` and `onto` can check GitHub Releases from outside any repository and update themselves in place after verifying the downloaded archive against `SHA256SUMS` (replacing only the binary, leaving `workbench/` untouched):

```sh
ea --upgrade           # check if a newer release is out (or: ea upgrade --json)
ea --upgrade --apply   # download, verify SHA-256, and replace the binary (same for `onto`)
```

### Build from source

Every system needs the same three things:
- **Rust 1.89 or later, with `cargo`**;
- **a C compiler**, for `onto`, which builds SQLite into itself, so no system SQLite is needed;
- **`git`**, to clone this repository.

Everything else comes from crates.io, at the versions in `Cargo.lock`, on the first build.

#### macOS

```sh
xcode-select --install                                            # the C compiler and git
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # Rust and cargo, through rustup; then open a new shell
```

A package manager's Rust works as well, if it is 1.89 or later: check with `rustc --version`. Tested on 11 December 2026 on an Apple M5 Max with Rust 1.100 from MacPorts: the build, all 753 tests, and both checks.

#### Linux

```sh
sudo apt install build-essential git curl                         # Debian, Ubuntu; elsewhere gcc, git and curl from the distribution
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # Rust and cargo, through rustup; then open a new shell
```

A distribution's own Rust package can be older than 1.89: check with `rustc --version`.

Tested on 11 December 2026 with Rust 1.89 on Debian 12 (arm64, in a container, as an ordinary user): the build, all 753 tests, and `ea check` and `onto check` on `workbench/`.

#### Windows

The programs build and run on Windows itself. The release workflow builds them on Windows Server 2025 with Rust 1.89 (target `x86_64-pc-windows-msvc`), after running the tests there: all but the six below.

1. Install [Git for Windows](https://git-scm.com) and Rust with [rustup](https://rustup.rs). rustup's installer offers the Visual Studio Build Tools it needs, which also give the C compiler.
2. In PowerShell:

```powershell
git clone https://github.com/ie-on-ai/engineer-ontology.git
cd engineer-ontology
cargo build --release --locked                    # ea.exe and onto.exe, in target\release\
.\target\release\ea.exe check --root workbench
.\target\release\onto.exe check --root workbench
```

- `ea run`, `ea compare` and `ea reproduce` keep a scratch folder under `HOME` (or `XDG_CACHE_HOME`), or `USERPROFILE` when Windows has no `HOME`. `ea reproduce` also needs `Rscript.exe` in a folder on `PATH`.
- Run `cargo test` in Git Bash, which Git for Windows installs: the tests of `ea reproduce` run their made-up `run.R` files with its `sh`, in place of R. Six tests run only on macOS and Linux: the three of the demo, which runs `ea/demo/loop.sh`, and three that need a file link, Unix file modes, or `ea` ended by its process id. Four others leave out one check on Windows: three of a link or of file modes, and one of the temporary folder that the `sh` standing in for R reports.
- `ea/demo/loop.sh` has been run only on macOS and Linux: run it in WSL.

**WSL** runs Linux inside Windows and takes the Linux steps as they are. In PowerShell, as administrator:

```powershell
wsl --install                                     # installs WSL with Ubuntu; restart when it asks
```

Then open Ubuntu and follow the Linux steps there. Keep the clone in Linux's own files (`~/engineer-ontology`), not under `/mnt/c`.

#### On your PATH

`cargo install --path ea --locked` and `cargo install --path onto --locked` put `ea` and `onto` in cargo's `bin` folder (`~/.cargo/bin` by default), on every system.

## 5-Minute Quick Start

Requires Rust 1.89 or later with `cargo`: see [Install](#install). From a fresh clone with an empty cargo cache, the steps below and the demo above took 36 seconds in all on an Apple M5 Max (11 December 2026); 31 of them were the first `cargo test`, which downloads, builds and runs all 753 tests.

```sh
# 1. Build and verify all unit & integration tests
cargo test

# 2. Verify every book, dataset manifest, tag, card, and rule in workbench/
cargo run --quiet --bin ea -- check --root workbench
cargo run --quiet --bin onto -- check --root workbench

# 3. Ask which of the 40 methods fit a dataset's shape (Algorithm Selection Guide)
cargo run --quiet --bin ea -- methods --root workbench --for uci-secom

# 4. Find nearest closed cases & cross-machine pitfalls (Hypothesis & Verification Guide)
cargo run --quiet --bin ea -- like --root workbench --record metropt-3
cargo run --quiet --bin ea -- lessons --root workbench

# 5. Build the ephemeral SQLite Knowledge Graph index and run read-only SQL
cargo run --quiet --bin onto -- index --root workbench
cargo run --quiet --bin onto -- sql --root workbench "SELECT list, COUNT(*) AS items FROM item GROUP BY list ORDER BY list"

# 6. Export the publishable catalog and open the Graph & Coverage Explorer
cargo run --quiet --bin ea -- export --root workbench
python3 -m http.server 8000
# Open http://localhost:8000/ea/explorer/?data=../../workbench/export
# (Or open ea/explorer/index.html directly via file:// and pick workbench/export/)

# 7. Export derived RDF Turtle 1.1 (supports optional list `same_as` + declaration `prefixes`)
cargo run --quiet --bin onto -- export --format turtle --root workbench --out /tmp/workbench.ttl
```

## Wiring Into Claude Code, Codex, Gemini CLI, or Antigravity

No database server or API key is required. For the quickest plain-words MCP setup, see [Ask in Plain Words](#ask-in-plain-words-claude-code-codex-gemini-cli-antigravity) above. You can also copy the pre-flight and post-flight rules from [`skills/equipment-analysis/SKILL.md`](skills/equipment-analysis/SKILL.md) into your repository, or print any harness snippet directly (`--root workbench` pins the workbench path for sessions started in other folders):

```sh
./ea mcp --root workbench --print-config              # Claude Code, Codex, and Antigravity
./ea mcp --root workbench --print-config claude-code  # or codex | antigravity | json (for Gemini CLI)
```

## Licenses

- **Code:** MIT License ([`LICENSE`](LICENSE))
- **Text, docs, vocabularies, skills:** CC BY 4.0 ([`CONTENT-LICENSE.md`](CONTENT-LICENSE.md))
- **Datasets:** Public third-party datasets keep their original terms recorded in `workbench/datasets/*.json`; raw data files are not bundled.
