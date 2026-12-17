# ea loop — demo video source

A 36-second, 16:9, seamlessly-looping bilingual product demo (`?lang=en|ko`) of `ea`
(the equipment-analysis workbench): the **make → test → keep** workflow, MCP integration
(`ea mcp --print-config`), and SHA-256 self-upgrade (`ea --upgrade --apply`).

- `ea.html` — the demo (`?lang=en` default or `?lang=ko`). Self-contained; `window.seek(t)` draws any frame of time `t`.
- `render.mjs` — renders `ea.html` to stills or an MP4 (optional motion blur and `--lang en|ko`).

## Render

Draft (fast, no motion blur):

```sh
node render.mjs ea.html draft-en.mp4 30 1 4 --lang en
node render.mjs ea.html draft-ko.mp4 30 1 4 --lang ko
```

Final (60 fps, motion blur):

```sh
node render.mjs ea.html final-en.mp4 60 8 4 --lang en
node render.mjs ea.html final-ko.mp4 60 8 4 --lang ko
```

Stills (contact sheet):

```sh
node render.mjs ea.html sheet-en.png --stills 3.5,10,15,21.5,28.5,32.5 --lang en
```

Requirements: Node ≥ 18, Playwright (resolved here from the global `@playwright/cli`
via `MX_PLAYWRIGHT_FROM`), ffmpeg. Fonts: Menlo (mono) and Pretendard / Apple SD
Gothic Neo for Korean labels (system-local; render warns if one falls back).

## The case desk

`desk.mjs` films the case desk in 34 seconds: the real page, on a public case of `workbench/` (the metro train compressor, MetroPT-3, CC BY 4.0), used with a real mouse. It also takes the README's picture of the page.

```sh
node docs/demo/desk.mjs case-desk-en.mp4 --lang en --fps 60
node docs/demo/desk.mjs docs/images/case-desk.png --still
```

## Audio

`render.mjs` writes a *silent* video. Add a music bed separately with ffmpeg
(normalise to about −16 LUFS integrated). The demo was scored with **"Your Breath"
by Eugenio Mininni, Mixkit #634** (Mixkit Stock Music Free License), downloaded at
runtime from `https://assets.mixkit.co/music/634/634.mp3` and **never committed**
(the licence does not allow redistributing the file). Check the current terms at
https://mixkit.co/license/#musicFree before publishing.

## Licence and credit

- `ea.html`, `render.mjs` and `desk.mjs`: MIT (repo `LICENSE`).
- The one-take visual grammar is adapted from `Barty-Bart/motion-graphics` (MIT).
- The on-screen terminal text is verbatim `ea` output.
