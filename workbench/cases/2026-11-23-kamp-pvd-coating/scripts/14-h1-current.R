# H1. Decision rule, fixed in the plan before any run:
#  A run is eligible when its set value is constant on rows with counter in [900, 4100]
#  (pvd_set_constant) and current exists at both 900-1,100 and 3,900-4,100 (pvd_at).
#  share = eligible runs whose current at 3,900-4,100 is lower than at 900-1,100.
#  supported at >= 0.80, rejected at <= 0.60, needs 20 eligible runs.
dt <- pvd_load(); b1 <- pvd_blocks(dt)[block == 1L]; runs <- pvd_runs(dt)
h1 <- rbindlist(lapply(seq_len(nrow(runs)), function(i) {
  x <- pvd_run_rows(b1, runs[i])
  data.table(run_id = runs[["run_id"]][[i]], t_coat_start = format(runs[["t_coat_start"]][[i]]),
             set_constant = pvd_set_constant(x, 900, 4100), set_at_1000 = pvd_at(x, 900, 1100, "setup_volt_ionsrc"),
             cur_1000 = pvd_at(x, 900, 1100), cur_4000 = pvd_at(x, 3900, 4100))
}))
h1[, both := !is.na(cur_1000) & !is.na(cur_4000)]
h1[, eligible := both & set_constant]
h1[, change := cur_4000 - cur_1000]
h1[, change_pct := round(100 * change / cur_1000, 2)]
fwrite(h1, "out/h1-per-run.csv")
e <- h1[eligible == TRUE]; a <- h1[both == TRUE]; share <- if (nrow(e)) mean(e[["change"]] < 0) else NA_real_
pvd_write_verdict("H1", pvd_verdict(share, nrow(e), hi = 0.80, lo = 0.60, n_min = 20), round(share, 4), sprintf(
  "%d of %d eligible runs (set value unchanged from counter 900 to 4,100) have lower current at 3,900-4,100 (%.1f%%); median change %.2f (%.1f%%). Looser version, set value not held fixed: %d of %d runs with both positions",
  sum(e[["change"]] < 0), nrow(e), 100 * share, median(e[["change"]]), median(e[["change_pct"]]), sum(a[["change"]] < 0), nrow(a)))
