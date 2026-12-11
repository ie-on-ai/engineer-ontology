# H5 and H8. Decision rules, fixed in the plan before any run:
#  A gap = two consecutive rows of a run's advancing span more than 10 minutes apart.
#  H8: share = gaps whose counter before is <= 100, over all gaps.
#      supported at >= 0.80, rejected at <= 0.50, needs 20 gaps.
#  H5 part B: share_b = gaps whose counter change (after - before) is <= 7, over all gaps.
#  H5 part A: each run's advancing span is cut into consecutive 30-minute windows by the clock.
#      A window is usable with no gap over 2 minutes and at least 25 distinct minute stamps.
#      rate = (last counter - first counter) / (last stamp - first stamp, minutes).
#      share_a = usable windows within +-3% of their own run's median window rate.
#  H5: supported if share_a >= 0.90 and share_b >= 0.90; rejected if share_b <= 0.50;
#      otherwise cannot_tell; fewer than 200 usable windows or 20 gaps: cannot_tell.
dt <- pvd_load(); b1 <- pvd_blocks(dt)[block == 1L]; runs <- pvd_runs(dt)

gaps <- pvd_gaps(b1, runs)   # moved into scripts/04-helpers.R unchanged on 2026-12-11, so the figure can share it
# KAMP's terms let derived numbers out, never the data: the counter readings on each side of a gap stay in
# memory, and the file keeps the change across it (2026-12-11, before the case went public in full).
fwrite(gaps[, list(run_id, start, end, minutes, counter_change)], "out/h5-gaps.csv")

wins <- rbindlist(lapply(seq_len(nrow(runs)), function(i) {
  x <- pvd_run_rows(b1, runs[i])
  x[, w := floor(as.numeric(difftime(t, t[1L], units = "mins")) / 30)]
  x[, list(run_id = runs[["run_id"]][[i]], stamps = uniqueN(t),
           max_gap = if (.N > 1L) max(diff(as.numeric(t))) / 60 else NA_real_,
           minutes = as.numeric(difftime(t[.N], t[1L], units = "mins")),
           counter_change = item_length_ionsrc[.N] - item_length_ionsrc[1L]), by = w]
}))
wins[, usable := !is.na(max_gap) & max_gap <= 2 & stamps >= 25 & minutes > 0]
u <- wins[usable == TRUE]
u[, rate := counter_change / minutes]
u[, run_median := median(rate), by = run_id]
u[, within3 := abs(rate / run_median - 1) <= 0.03]
fwrite(u[, list(run_id, w, stamps, minutes, counter_change, rate = round(rate, 3), run_median = round(run_median, 3), within3)],
       "out/h5-windows.csv")

share_a <- mean(u[["within3"]]); share_b <- mean(gaps[["counter_change"]] <= 7)
v5 <- if (nrow(u) < 200L || nrow(gaps) < 20L) "cannot_tell" else
      if (share_a >= 0.90 && share_b >= 0.90) "supported" else if (share_b <= 0.50) "rejected" else "cannot_tell"
pvd_write_verdict("H5", v5, round(share_b, 4), sprintf(
  "%d of %d gaps (%.1f%%) show a counter change of at most 7; %d of %d usable 30-minute windows (%.1f%%) are within 3%% of their run's median rate; median window rate %.2f counter units per minute",
  sum(gaps[["counter_change"]] <= 7), nrow(gaps), 100 * share_b, sum(u[["within3"]]), nrow(u), 100 * share_a, median(u[["rate"]])))

pos <- gaps[, list(gaps = .N, median_minutes = median(minutes)),
            keyby = list(counter_before_from = c(0, 101, 500, 1000, 2000, 3000, 4000, 5000)[findInterval(counter_before, c(0, 101, 500, 1000, 2000, 3000, 4000, 5000))])]
fwrite(pos, "out/h8-gap-positions.csv")
share8 <- mean(gaps[["counter_before"]] <= 100)
pvd_write_verdict("H8", pvd_verdict(share8, nrow(gaps), hi = 0.80, lo = 0.50, n_min = 20), round(share8, 4), sprintf(
  "%d of %d gaps (%.1f%%) begin at a counter of 100 or less", sum(gaps[["counter_before"]] <= 100), nrow(gaps), 100 * share8))
