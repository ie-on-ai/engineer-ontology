# The assembler takes verdicts only from the verdict files: a missing or doubled verdict stops it,
# and it leaves findings and the case status alone.
suppressPackageStartupMessages(library(data.table))
source("cases/2026-11-23-kamp-pvd-coating/scripts/90-assemble.R")
d <- tempfile(); dir.create(d)
cj <- file.path(d, "case.json")
jsonlite::write_json(list(id = "x", status = "testing",
  hypotheses = list(list(id = "H1", statement = "a", status = "agreed"), list(id = "H2", statement = "b", status = "agreed")),
  tests = list(), verdicts = list(), findings = list(list(id = "F0", statement = "kept", tests = list("T1")))), cj, auto_unbox = TRUE)
tests <- data.table(hypothesis = c("H1", "H2"), script = c("scripts/a.R", "scripts/b.R"), output = c("out/a.csv", "out/b.csv"))
w <- function(id, rows = 1L) fwrite(data.table(hypothesis = id, verdict = "supported", deciding_number = 0.9, deciding_text = "t")[rep(1L, rows)],
                                    file.path(d, paste0("verdict-", id, ".csv")))
w("H1"); w("H2")
r <- pvd_assemble(cj, d, tests)
stopifnot(length(r[["tests"]]) == 2L, length(r[["verdicts"]]) == 2L, r[["verdicts"]][[1]][["test"]] == "T1",
          r[["verdicts"]][[2]][["hypothesis"]] == "H2", r[["tests"]][[2]][["script"]] == "scripts/b.R",
          all(vapply(r[["hypotheses"]], function(h) h[["status"]], "") == "tested"),
          r[["findings"]][[1]][["statement"]] == "kept", r[["status"]] == "testing")
file.remove(file.path(d, "verdict-H2.csv"))
e <- tryCatch(pvd_assemble(cj, d, tests), error = function(e) conditionMessage(e)); stopifnot(is.character(e), grepl("missing verdict for H2", e))
w("H2"); w("H1", rows = 2L)
e <- tryCatch(pvd_assemble(cj, d, tests), error = function(e) conditionMessage(e)); stopifnot(is.character(e), grepl("more than one verdict row for H1", e))
# a verdict value outside the three allowed ones is refused, not written
fwrite(data.table(hypothesis = "H1", verdict = "maybe", deciding_number = 1, deciding_text = "t"), file.path(d, "verdict-H1.csv"))
e <- tryCatch(pvd_assemble(cj, d, tests), error = function(e) conditionMessage(e)); stopifnot(is.character(e), grepl("verdict for H1", e))
