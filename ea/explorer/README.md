# EA Graph & Coverage Explorer

A self-contained static viewer for the publishable catalog written by `ea export`. It requires no backend server, no external CDNs, and no npm packages.

## Quick start

1. In a working repository, generate the six publishable catalog files:

   ```sh
   ea export
   ```

   This writes `export/cases.json`, `export/records.json`, `export/methods.json`, `export/hypotheses.json`, `export/lists.json`, and `export/rules.json`.
   The Explorer reads these six only. The three more that `ea export --first-checks` writes are for the First checks page, and the Explorer needs none of them.

2. Open the explorer in one of three ways:

   - **Static HTTP server (default `./export` or `?data=<path>`):**
     From a repository root after `ea export`, run a local static server and open the explorer URL:

     ```sh
     python3 -m http.server 8000
     ```

     ```text
     http://localhost:8000/ea/explorer/?data=../../workbench/export
     http://localhost:8000/index.html?data=./export
     ```

   - **Local folder picker (`file://`, no server):**
     Open `ea/explorer/index.html` directly in a browser, click **Load folder…**, and select your `export/` directory (or a directory containing the six exported JSON files plus optional `media.json`, `tour.json`, and local figure/GIF files).

   - **Embedded static bundle (`window.__EA_EXPLORER_DATA__`):**
     Inline an object with `{ cases, records, methods, hypotheses, lists, rules, media?, tour? }` on `window.__EA_EXPLORER_DATA__` before loading `app.js`.

## Views and interactions

- **Coverage matrix:** Equipment groups from `export/lists.json` against Questions `Q1`–`Q5`, showing both populated cells and open gaps (`·`). Click any cell, group row, or question column to filter the graph; selecting a case highlights its group and questions in the matrix.
- **Four-layer graph:** Toggle **Cases**, **Hypothesis kinds**, **Methods**, and **Rules**. Cases are sized by hypothesis count with a segmented verdict-mix ring (indigo `supported`, vermilion `rejected`, ochre `cannot_tell`). Hover any edge for hypothesis statement/deciding text, method note, or rule relation (`added` solid plum vs `extended` dashed plum). Drag nodes freely, pan by dragging the canvas, zoom with wheel or controls.
- **Instant search (`/` or `⌘K`):** Multi-token search across case titles/IDs/machines/parts/failures, hypothesis statements and deciding text, methods and notes, and rule IDs. Use `↓`/`↑`/`Enter` to focus a node.
- **1-hop highlight & peer filtering:** Clicking a node dims non-neighbors and opens the inspector card on the right. Inside a case inspector, clicking a hypothesis-kind pill, method pill, or rule pill highlights peer cases across the graph.
- **Presentation tour (`T`, `←` / `→`, `Esc`):** Steps through curated stops from `tour.json` (or stops derived automatically from the loaded catalog), then drops directly into free exploration.
- **Language switcher (`EN | 한국어`):** English is the default. Toggle between English and Korean live in the top bar without losing selection or filters, pass `?lang=ko` (or `?lang=en`) in the URL, and preserve choice in `localStorage`.
- **Hanji Light / Dark toggle:** Follows `prefers-color-scheme` by default, or switches live between Hanji Light (`#F3EDDF`) and Hanji Dark (`#1E1C1A`) via the top-bar theme control, `?theme=light|dark` URL parameter, or `localStorage`.

## Optional `media.json` schema

Place `media.json` inside the `export/` directory (or beside `index.html`) to attach animated GIFs or static figures to cases, parts, machines, or equipment groups:

```json
{
  "cases": {
    "2026-01-05-pump-seal": {
      "src": "figures/pump-seal.gif",
      "alt": "Shaft seal pressure path animation",
      "caption": "Fluid path across the mechanical shaft seal",
      "fallback": "figures/pump-seal.png"
    }
  },
  "parts": {
    "shaft-seal": {
      "src": "figures/shaft-seal.gif",
      "alt": "Shaft seal assembly",
      "caption": "Reusable part-level animation"
    }
  },
  "machines": {
    "pump": {
      "src": "figures/pump.gif",
      "alt": "Centrifugal pump overview"
    }
  },
  "groups": {
    "fluid-machines": {
      "src": "figures/fluid-machines.gif",
      "alt": "Fluid machines overview"
    }
  }
}
```

Lookup precedence for a case is `cases[id]` -> `parts[part]` (checking `parts[]`, `part`, and its slug) -> `machines[machine]` -> `groups[group]`. If `src` fails to load, the viewer automatically falls back to `fallback`. String fields (`src`, `alt`, `caption`, `fallback`) may be either plain strings or bilingual objects (`{ "en": "...", "ko": "..." }`, or `*_ko` sibling keys). `src` and `fallback` also accept `src_dark` / `fallback_dark` sibling keys (or `{ "light": ..., "dark": ... }` maps) for dark-mode figures; light-only images automatically render on a `#F3EDDF` frame in dark mode.

## Optional `tour.json` schema

Place `tour.json` inside the `export/` directory (or beside `index.html`) to define custom presentation stops:

```json
[
  {
    "title": "Catalog overview",
    "caption": "Two publishable cases across fluid and forming machines.",
    "select": null,
    "filter": null,
    "layers": ["case", "kind", "method", "rule"]
  },
  {
    "title": "Pump seal deep-dive",
    "caption": "Inspecting the seal-leak hypotheses and baseline method note.",
    "select": "case:2026-01-05-pump-seal",
    "filter": null,
    "layers": ["case", "kind", "method", "rule"]
  }
]
```

Node IDs for `select` use layer prefixes: `case:<id>`, `kind:<id>`, `method:<id>`, or `rule:<id>`. Like `media.json`, `title` and `caption` may be plain strings, `{ "en": "...", "ko": "..." }` objects, or include `title_ko` / `caption_ko` sibling fields.

## Running the tests

```sh
node --test ea/explorer/test.mjs
```
