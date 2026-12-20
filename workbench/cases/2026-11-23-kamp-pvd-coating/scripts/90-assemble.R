# Puts the verdict files into case.json, so that no verdict is typed by hand.
# Touches only: tests, verdicts, and each hypothesis's status. Runs last.
suppressPackageStartupMessages(library(data.table))

pvd_assemble <- function(case_json, verdict_dir, tests) {
  x <- jsonlite::fromJSON(case_json, simplifyVector = FALSE)
  ids <- vapply(x[["hypotheses"]], function(h) h[["id"]], "")
  tl <- list(); vl <- list()
  for (k in seq_along(ids)) {
    id <- ids[[k]]
    f <- file.path(verdict_dir, paste0("verdict-", id, ".csv"))
    if (!file.exists(f)) stop("missing verdict for ", id)
    v <- fread(f)
    if (nrow(v) > 1L) stop("more than one verdict row for ", id)
    if (nrow(v) == 0L || !identical(as.character(v[["hypothesis"]][[1L]]), id)) stop("missing verdict for ", id)
    if (!(v[["verdict"]][[1L]] %in% c("supported", "rejected", "cannot_tell"))) stop("unknown verdict for ", id, ": ", v[["verdict"]][[1L]])
    tt <- tests[hypothesis == id]
    if (nrow(tt) != 1L) stop("no single test listed for ", id)
    tid <- paste0("T", sub("^H", "", id))
    tl[[k]] <- list(id = tid, hypothesis = id, script = tt[["script"]][[1L]], output = tt[["output"]][[1L]])
    vl[[k]] <- list(hypothesis = id, verdict = v[["verdict"]][[1L]], deciding_number = v[["deciding_number"]][[1L]],
                    deciding_text = v[["deciding_text"]][[1L]], test = tid)
    x[["hypotheses"]][[k]][["status"]] <- "tested"
  }
  x[["tests"]] <- tl; x[["verdicts"]] <- vl
  x
}

PVD_TESTS <- data.table(
  hypothesis = paste0("H", 1:8),
  script = c("scripts/14-h1-current.R", "scripts/12-h2-startup.R", "scripts/13-h3-plateau.R", "scripts/15-h4-run-to-run.R",
             "scripts/10-h5-h8-gaps.R", "scripts/11-h6-odd-stretches.R", "scripts/16-h7-temperature.R", "scripts/10-h5-h8-gaps.R"),
  output = c("out/h1-per-run.csv", "out/h2-per-run.csv", "out/h3-episodes.csv", "out/h4-segments.csv",
             "out/h5-gaps.csv", "out/h6-features.csv", "out/h7-per-day.csv", "out/h8-gap-positions.csv"))

if (exists("pvd_load") && dir.exists("out") && file.exists("case.json")) {
  x <- pvd_assemble("case.json", "out", PVD_TESTS)
  writeLines(jsonlite::toJSON(x, auto_unbox = TRUE, pretty = 2, null = "null", na = "null", digits = NA), "case.json")
}
