# pvd_blocks splits the stacked file where time steps backward; pvd_runs cuts block 1 at
# each reset of the coated-length counter and keeps only stretches that coated enough.
suppressPackageStartupMessages(library(data.table))
for (f in list.files("R", full.names = TRUE)) source(f)
source("cases/2026-11-23-kamp-pvd-coating/scripts/00-load.R")
source("cases/2026-11-23-kamp-pvd-coating/scripts/02-runs.R")
t0 <- as.POSIXct("2023-09-12 00:00", tz = "Asia/Seoul")
len <- c(seq(0, 1200, by = 100),      # rows 0-12: a run, 13 rows, one per 10 minutes
         0, 6, 18,                    # rows 13-15: a blip (threading), must not count
         seq(0, 1500, by = 100),      # rows 16-31: a run still open at the end of the block
         1500, 1500)                  # rows 32-33: a second stacked block (time restarts)
tt <- c(t0 + 600 * (0:31), t0 + 600 * (0:1))
d <- data.table(row = 0:33, t = tt, item_length_ionsrc = len)
b <- pvd_blocks(d)
stopifnot(identical(b[["block"]], c(rep(1L, 32), rep(2L, 2))))
r <- pvd_runs(d, min_length = 1000)
stopifnot(nrow(r) == 2L,
          identical(r[["row_start"]], c(0L, 16L)), identical(r[["row_end"]], c(12L, 31L)),
          identical(r[["run_id"]], 1:2),
          all(r[["minutes"]] == c(120, 150)), all(r[["len_max"]] == c(1200, 1500)),
          identical(r[["closed"]], c(TRUE, FALSE)),
          all(r[["row_start"]][-1] > r[["row_end"]][-nrow(r)]))
s <- pvd_stretches(d)                 # every stretch, runs and blips alike
stopifnot(nrow(s) == 3L, identical(s[["is_run"]], c(TRUE, FALSE, TRUE)), s[["len_max"]][[2]] == 18)
# a lower threshold turns the blip into a run: the threshold is an argument, not a constant
stopifnot(nrow(pvd_runs(d, min_length = 10)) == 3L)
# coating starts at the first row where the counter has advanced, not at the reset itself
stopifnot(identical(as.numeric(r[["t_coat_start"]]), as.numeric(t0 + 600 * c(1, 17))),
          all(r[["coat_minutes"]] == c(110, 140)))
# time spent advancing is first advance to LAST advance: idle rows before the next reset do not count
d2 <- data.table(row = 0:5, t = t0 + 600 * (0:5), item_length_ionsrc = c(0, 500, 1000, 1000, 1000, 0))
r2 <- pvd_runs(d2, min_length = 1000)
stopifnot(nrow(r2) == 1L, r2[["advance_minutes"]] == 10, r2[["coat_minutes"]] == 30)
# a missing counter value must stop, never spread NA through every later stretch
d3 <- copy(d2); d3[3, item_length_ionsrc := NA_real_]
e <- tryCatch(pvd_stretches(d3), error = function(e) conditionMessage(e)); stopifnot(is.character(e), grepl("missing", e))
# the cache never stands in for the file: a wrong file stops even when a cache exists
old <- Sys.getenv("EA_DATA_ROOT"); tmp <- tempfile(); rec <- ea_dataset("kamp-pvd72")
dir.create(file.path(tmp, dirname(rec[["rel_path"]])), recursive = TRUE); writeLines("x", file.path(tmp, rec[["rel_path"]]))
Sys.setenv(EA_DATA_ROOT = tmp)
e <- tryCatch(pvd_load(), error = function(e) conditionMessage(e))
if (nzchar(old)) Sys.setenv(EA_DATA_ROOT = old) else Sys.unsetenv("EA_DATA_ROOT")
stopifnot(is.character(e), grepl("mismatch for kamp-pvd72", e))
