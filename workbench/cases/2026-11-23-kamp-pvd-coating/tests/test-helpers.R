# Helpers for the hypothesis tests: a run with too little data gives NA (not a score),
# a share exactly on a threshold belongs to the side the rule names, and a set value that
# changes inside a stretch makes that stretch "not constant".
suppressPackageStartupMessages(library(data.table))
for (f in list.files("R", full.names = TRUE)) source(f)
for (s in c("00-load.R", "02-runs.R", "04-helpers.R")) source(file.path("cases/2026-11-23-kamp-pvd-coating/scripts", s))
t0 <- as.POSIXct("2023-09-12 00:00", tz = "Asia/Seoul")
x <- data.table(row = 0:7, t = t0 + 60 * c(0, 1, 2, 3, 3, 4, 5, 6),
  item_length_ionsrc = c(0, 500, 1000, 2000, 2000, 3000, 4000, 4000),
  setup_volt_ionsrc = c(90, 130, 150, 150, 150, 150, 150.04, 140),
  curr_ionsrc = c(1, 30, 28, 27, 29, 26, 25, 24))
stopifnot(pvd_plateau(x) == 150)                       # 150 on 4 minute stamps (150.04 rounds to 150), 130 and 140 on 1
stopifnot(is.na(pvd_plateau(x[setup_volt_ionsrc < 100])))
stopifnot(pvd_at(x, 900, 1100) == 28, pvd_at(x, 1900, 2100) == 28, is.na(pvd_at(x, 5000, 6000)))
stopifnot(pvd_set_constant(x, 1000, 3000), !pvd_set_constant(x, 1000, 4000), !pvd_set_constant(x, 5000, 6000))
stopifnot(pvd_verdict(0.80, 30, hi = 0.8, lo = 0.6, n_min = 20) == "supported",    # boundary belongs to supported
          pvd_verdict(0.60, 30, 0.8, 0.6, 20) == "rejected",                        # boundary belongs to rejected
          pvd_verdict(0.70, 30, 0.8, 0.6, 20) == "cannot_tell",
          pvd_verdict(0.95, 19, 0.8, 0.6, 20) == "cannot_tell",                     # too few to judge
          pvd_verdict(NA_real_, 30, 0.8, 0.6, 20) == "cannot_tell")
run <- data.table(row_start = 1L, row_end = 6L, t_coat_start = t0 + 60, t_last_advance = t0 + 300)
stopifnot(identical(pvd_run_rows(x, run)[["row"]], 1:6))
e <- tryCatch(pvd_write_verdict("H1", "maybe", 1, "x"), error = function(e) conditionMessage(e))
stopifnot(is.character(e), grepl("verdict", e))
