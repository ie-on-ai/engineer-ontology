# ea loop — demo video source

A 30-second, 16:9, seamlessly-looping product demo of `ea` (the equipment-analysis
workbench): the **make → test → keep** workflow, shown through real CLI output.

- `ea.html` — the demo. Self-contained; `window.seek(t)` draws any frame of time `t`.
- `render.mjs` — renders `ea.html` to stills or an MP4 (optional motion blur).

## Render

Draft (fast, no motion blur):

```sh
node render.mjs ea.html draft.mp4 30 1 4
```

Final (60 fps, motion blur):

```sh
node render.mjs ea.html final.mp4 60 8 4
```

Stills (contact sheet):

```sh
node render.mjs ea.html sheet.png --stills 0.5,3,5,8,12,14.5,20.5,28
```

Requirements: Node ≥ 18, Playwright (resolved here from the global `@playwright/cli`
via `MX_PLAYWRIGHT_FROM`), ffmpeg. Fonts: Menlo (mono) and Pretendard / Apple SD
Gothic Neo for Korean labels (system-local; render warns if one falls back).

## Audio

`render.mjs` writes a *silent* video. Add a music bed separately with ffmpeg
(normalise to about −16 LUFS integrated). The demo was scored with **"Your Breath"
by Eugenio Mininni, Mixkit #634** (Mixkit Stock Music Free License), downloaded at
runtime from `https://assets.mixkit.co/music/634/634.mp3` and **never committed**
(the licence does not allow redistributing the file). Check the current terms at
https://mixkit.co/license/#musicFree before publishing.

## Licence and credit

- `ea.html` and `render.mjs`: MIT (repo `LICENSE`).
- The one-take visual grammar is adapted from `Barty-Bart/motion-graphics` (MIT).
- The on-screen terminal text is verbatim `ea` output.
