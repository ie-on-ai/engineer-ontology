# First checks

A page that asks three things (the machine, what goes wrong, what the data has) and answers
from a workbench's closed cases: the methods the data allows, the methods one condition short,
the nearest cases, and the mistakes those cases say to avoid first. It needs a browser and
nothing else: no install, no account, no server of its own.

Nothing picked or typed on the page is sent anywhere. The page reads the catalog's files from
its own site once, when it opens, and makes no request after that. Its policy
(`Content-Security-Policy`) lets it read its own site's files and run its own three scripts, and
nothing more. It keeps nothing in the browser between visits.

## Opening it over a workbench

1. Write the catalog with the three files the page reads beside the usual six:

   ```sh
   ea export --first-checks
   ```

   `--without-book BOOK` leaves the rules of `rules/BOOK.md` out of the lessons, for a rule file
   that is about the workbench's own tooling and not about a machine. A later `ea export`
   without `--first-checks` removes the three files again.

2. Serve the folders over HTTP and open the page. From a repository that has `ea/` and
   `workbench/` side by side:

   ```sh
   python3 -m http.server 8000
   ```

   ```text
   http://localhost:8000/ea/try/?data=../../workbench/export
   ```

   Without `?data=`, the page reads `../export/`. The folder must be on the page's own site;
   another site's address is not read. `?lang=ko` or `?lang=en` sets the language, and
   `?theme=light` or `?theme=dark` the theme; without them the browser's own are used.

A catalog written without `--first-checks` is not shown half-way: the page names the files it
lacks and the command above.

## What it reads

| File | From | Needed |
|---|---|---|
| `cases.json`, `records.json`, `methods.json`, `hypotheses.json`, `lists.json`, `rules.json` | `ea export` | yes |
| `data-shape.json`, `like.json`, `lessons.json` | `ea export --first-checks` | yes |
| `labels.ko.json` | written by hand | no |
| `first-checks.json` | written by hand | no |

`labels.ko.json` gives the Korean for what the catalog names in English. An id without a label
is shown in English, so a partial file is safe:

```json
{
  "equipment": {"GROUP": {"title": "...", "does": "..."}},
  "machines": {"KIND": "..."},
  "goes_wrong": {"FAILURE": {"title": "...", "means": "..."}},
  "data_shape": {"questions": {"QUESTION": "..."}, "ticks": {"TICK": "..."}},
  "methods": {"METHOD": {"title": "...", "when": "..."}},
  "rules": {"RULE": "..."}
}
```

`first-checks.json` gives the example that one button fills in, and where a case is read in
full. The example is used only when every id of it is on the catalog's lists, and the address
only when it is an `https` one; the case's id is added to its end:

```json
{
  "example": {
    "title": {"en": "a pump that leaks", "ko": "새는 펌프"},
    "machine": "KIND",
    "fails": ["FAILURE"],
    "ticks": ["TICK", "TICK"]
  },
  "cases_at": "https://example.org/workbench/cases/"
}
```

## How it decides

The page orders and chooses nothing that the tool would order or choose otherwise. Its rules are
in `model.js`, as plain functions, and `test.mjs` holds each to the tool's own answer:

| On the page | The tool |
|---|---|
| Methods your data allows | `ea methods --for RECORD` |
| Nearest closed cases, by machine kind, group and failure | `ea like --machine KIND --fails FAILURE --all` |
| Cases with data like yours, when no case shares the machine or the failure | `ea like --record RECORD` |
| Mistakes to avoid first | `ea lessons`, of the cases listed by name and of no other |

When no closed case is in the machine's group, the page says so and shows no other machine's
lessons as the engineer's own.

## Tests

```sh
node --test ea/try/test.mjs
```

The tests export the made-up books of `ea/tests/fixtures/books` into a temporary folder.
`EA_BIN` names the program to run (else `cargo run`). `EA_TRY_ROOT` names another workbench to
hold the page's rules to as well, and `EA_TRY_LABELS` its label file, which must then have a
label for every id the page can show. `EA_TRY_SETUP` names its `first-checks.json`, whose
example and address must then be ones the page will use.
