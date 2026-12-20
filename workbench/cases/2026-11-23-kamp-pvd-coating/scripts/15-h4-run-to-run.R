# H4. Decision rule, fixed in the plan before any run:
#  Per run: plateau, and cur = median current at counter 900-1,100 on rows at the plateau value.
#  Within one plateau level (at least 8 runs with cur), runs in order: d = differences of cur
#  between consecutive runs; mad_d = median absolute deviation of d. A jump = a positive d
#  greater than 3 * mad_d. Jumps cut the level into segments; a segment needs at least 4 runs.
#  Per segment: Spearman's rho between run order and cur. A level shows the pattern when it has
#  at least one jump and at least half of its segments have rho <= -0.5.
#  supported if the level with the most runs shows the pattern; rejected if no level has a jump
#  and every segment has |rho| < 0.2; otherwise cannot_tell; no level with 8 runs: cannot_tell.
#
#  Found after the run, in review: "at least half of its segments" can be read two ways, over the
#  segments with at least 4 runs (the reading coded before the run) or over all segments the jumps
#  cut. The rule itself is not changed. Both readings are computed; where they disagree the rule
#  cannot be applied as written and the verdict is cannot_tell.
dt <- pvd_load(); b1 <- pvd_blocks(dt)[block == 1L]; runs <- pvd_runs(dt)
h4 <- rbindlist(lapply(seq_len(nrow(runs)), function(i) {
  x <- pvd_run_rows(b1, runs[i]); p <- pvd_plateau(b1[row >= runs[["row_start"]][[i]] & row <= runs[["row_end"]][[i]] & setup_volt_ionsrc >= 100])
  data.table(run_id = runs[["run_id"]][[i]], t_coat_start = format(runs[["t_coat_start"]][[i]]), plateau = p,
             cur = if (is.na(p)) NA_real_ else pvd_at(x[round(setup_volt_ionsrc, 1) == p], 900, 1100))
}))
h4 <- h4[!is.na(cur)]
h4[, n_level := .N, by = plateau]
lv <- h4[n_level >= 8]
if (nrow(lv)) {
  lv[, d := c(NA_real_, diff(cur)), by = plateau]
  lv[, mad_d := mad(d, constant = 1, na.rm = TRUE), by = plateau]
  lv[, jump := !is.na(d) & d > 0 & d > 3 * mad_d]
  lv[, segment := 1L + cumsum(jump), by = plateau]
  seg <- lv[, list(runs = .N, first = t_coat_start[1L], last = t_coat_start[.N], cur_first = cur[1L], cur_last = cur[.N],
                   rho = if (.N >= 4L) suppressWarnings(cor(seq_len(.N), cur, method = "spearman")) else NA_real_),
            by = list(plateau, segment)]
  seg[, judged := runs >= 4L & !is.na(rho)]
} else seg <- data.table()
fwrite(merge(h4, lv[, list(run_id, d, mad_d, jump, segment)], by = "run_id", all.x = TRUE)[order(run_id)], "out/h4-per-run.csv")
fwrite(seg, "out/h4-segments.csv")
if (!nrow(lv)) { v <- "cannot_tell"; num <- NA_real_; txt <- "no plateau level has 8 runs" } else {
  big <- lv[, list(n = .N, jumps = sum(jump)), by = plateau][order(-n)]
  bs <- seg[plateau == big[["plateau"]][[1L]] & judged == TRUE]
  num <- if (nrow(bs)) mean(bs[["rho"]] <= -0.5) else NA_real_
  all_seg <- seg[plateau == big[["plateau"]][[1L]]]
  num_all <- sum(all_seg[["judged"]] & all_seg[["rho"]] <= -0.5, na.rm = TRUE) / nrow(all_seg)
  shows_judged <- big[["jumps"]][[1L]] >= 1L && nrow(bs) > 0L && num >= 0.5
  shows_all <- big[["jumps"]][[1L]] >= 1L && num_all >= 0.5
  ambiguous <- shows_judged != shows_all
  shows <- shows_judged && shows_all
  js <- seg[judged == TRUE]
  none <- sum(big[["jumps"]]) == 0L && nrow(js) > 0L && all(abs(js[["rho"]]) < 0.2)
  v <- if (shows) "supported" else if (none) "rejected" else "cannot_tell"
  txt <- sprintf("%slargest level: plateau %g with %d runs, %d jumps, %d judged segments, %s of them with rho <= -0.5. Levels with 8+ runs: %s. The file has no product identity, so this speaks of a pattern and names no cause",
                 if (ambiguous) sprintf("The rule reads two ways and they disagree: %d of %d segments with 4+ runs (would be supported), %d of %d segments in all (would not). Undecided. ",
                                        sum(bs[["rho"]] <= -0.5), nrow(bs), sum(bs[["rho"]] <= -0.5), nrow(all_seg)) else "",
                 big[["plateau"]][[1L]], big[["n"]][[1L]], big[["jumps"]][[1L]], nrow(bs), if (is.na(num)) "none judged" else sprintf("%.0f%%", 100 * num),
                 paste(sprintf("%g (%d runs, %d jumps)", big[["plateau"]], big[["n"]], big[["jumps"]]), collapse = "; "))
}
pvd_write_verdict("H4", v, round(num, 4), txt)
