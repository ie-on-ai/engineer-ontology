# R rules

## python-pinned-in-the-case: Run Python only where R cannot, called from R, in an environment pinned inside the case.

**Why:** Some files and models have no R reader: MATLAB v7.3 files, forecasting models built on PyTorch. An unpinned Python environment drifts, and a rebuild then gives other numbers.
**How to apply:** Put the Python steps in the case's `py/`, with `pyproject.toml` and `uv.lock` committed. Keep the environment under `EA_CACHE` (`UV_PROJECT_ENVIRONMENT`), never in the repo. Call the steps from R with `uv run --frozen` and `python -I`. Pin model weights to a revision. Run on the CPU with fixed threads and seeds, round the outputs, and check that two runs give byte-identical files. Keep everything after reading and forecasting in R. Say so before adding a Python package. Never unpickle a downloaded file directly: list the classes its opcodes name without loading it (`pickletools.genops`), then load it with an unpickler that allows only those.
**Last used:** 2026-12-07-chronos3-timestral-battery-replication — Chronos-3 and Timestral forecasts from py/ pinned by uv.lock, weights pinned to HF revision SHAs, CPU with fixed threads and seed, cached by window md5; rebuilds reuse the cache

## names-from-what-was-read: When a tool outside R picks columns, name the result from what the tool returned, not from the order the columns were asked for.

**Why:** `cut -f 9,2,5` returns fields 2, 5 and 9 in the file's order. Named in the order asked, every column carries another's name, and the numbers still look like numbers.
**How to apply:** Sort the positions before asking and name from the sorted list, or read the tool's own header; then put the columns in the order wanted. Check the first read against known ranges (power in kW, wind in m/s, angles below 360) before caching it.
**Last used:** 2026-11-30-kelmarsh-turbines-change-points — the first read named wind speed "power"; caught from the ranges, the cache deleted

## charts-in-hanji: Draw charts with `gghanji`: the Hanji light theme, palette colours, and a transparent background.

**Why:** Cases are read as PDFs exported with the Hanji article template. A chart saved on opaque white shows as a white box on the warm paper page, and hand-typed colours drift from the palette the page uses.
**How to apply:** `library(gghanji)` next to `ggplot2`, then `theme_set(theme_hanji_light(base_size = 11) + theme(plot.title.position = "plot"))`. Single marks take `hanji_color("blue")`, `"red"`, `"green"` and so on; groups take `scale_colour_hanji()` or `scale_fill_hanji()` (up to 12 levels). Many or ordered levels may keep a sequential scale such as viridis. When red already marks something in the chart (rings, limits, change lines), leave it out of the series colours: `scale_colour_manual(values = unname(hanji_pal()[-4]))`. Leave `ggsave()`'s background alone, so the PNG stays transparent. Neutral greys for reference lines are fine. Only for a document or page shown in dark mode: `theme_hanji_dark()` with `scale_*_hanji(theme = "dark")`. When a chart has two legends (a shape and a line type), give each an order with `guides(... = guide_legend(order = 1), ...)`: ggplot2 placed two legends of equal rank in either order from one session to the next, and a rebuild was no longer byte-identical. A chart that goes on a web page is saved through cairo, `ggsave(..., type = "cairo")`: on macOS R's default PNG device is quartz, which adds an Apple colour profile (an iCCP chunk) and an eXIf chunk, and a site's image check refused both.
**Last used:** 2026-11-23-kamp-pvd-coating — the site card's picture of one run, saved through cairo after the site refused the quartz device's colour profile and eXIf chunk (scripts/85-card-figure.R)
