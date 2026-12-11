# H6. Decision rule, fixed in the plan before any run:
#  The stretches in question: not runs, with at least 100 minute stamps holding a powered row
#  (expected exactly three; stop otherwise).
#  For each run and each such stretch, over rows with power above zero:
#   plateau; up_steps = upward changes of the rounded set value before the plateau is first reached;
#   cur_median = median current at the plateau value;
#   cur_drop = median current over the last third of plateau rows minus the first third;
#   powered_stamps = minute stamps with a powered row.
#  A stretch is run-like when its plateau is used by at least one run, cur_median and cur_drop
#  both lie between the runs' 5th and 95th percentile, and up_steps >= 1.
#  supported if all three are run-like; rejected if none; otherwise cannot_tell.
dt <- pvd_load(); b1 <- pvd_blocks(dt)[block == 1L]; st <- pvd_stretches(dt)
feat <- function(x) {
  x <- x[power_ionsrc > 0]
  p <- pvd_plateau(x)
  if (is.na(p)) return(data.table(plateau = NA_real_, up_steps = NA_integer_, cur_median = NA_real_, cur_drop = NA_real_, powered_stamps = uniqueN(x[["t"]])))
  s <- round(x[["setup_volt_ionsrc"]], 1); first <- which(s == p)[1L]
  before <- s[seq_len(first)]; ch <- diff(before[c(TRUE, diff(before) != 0)])
  y <- x[round(setup_volt_ionsrc, 1) == p]; n3 <- max(1L, floor(nrow(y) / 3))
  data.table(plateau = p, up_steps = sum(ch > 0), cur_median = median(y[["curr_ionsrc"]]),
             cur_drop = median(tail(y[["curr_ionsrc"]], n3)) - median(head(y[["curr_ionsrc"]], n3)),
             powered_stamps = uniqueN(x[["t"]]))
}
f <- rbindlist(lapply(seq_len(nrow(st)), function(i)
  cbind(st[i, list(stretch, is_run, t_start = format(t_start), len_max)], feat(b1[row >= st[["row_start"]][[i]] & row <= st[["row_end"]][[i]]]))))
odd <- f[is_run == FALSE & powered_stamps >= 100]
if (nrow(odd) != 3L) stop("expected exactly three powered non-run stretches, found ", nrow(odd))
r <- f[is_run == TRUE]
q <- function(v) quantile(v, c(0.05, 0.95), na.rm = TRUE)
qm <- q(r[["cur_median"]]); qd <- q(r[["cur_drop"]])
odd[, plateau_used_by_runs := plateau %in% r[["plateau"]]]
odd[, cur_median_in_range := cur_median >= qm[[1]] & cur_median <= qm[[2]]]
odd[, cur_drop_in_range := cur_drop >= qd[[1]] & cur_drop <= qd[[2]]]
odd[, stepped_up := up_steps >= 1L]
odd[, run_like := plateau_used_by_runs & cur_median_in_range & cur_drop_in_range & stepped_up]
ref <- data.table(stretch = NA_integer_, is_run = TRUE, t_start = "runs: 5th and 95th percentile", len_max = NA_real_,
                  plateau = NA_real_, up_steps = NA_integer_, cur_median = c(qm[[1]], qm[[2]]), cur_drop = c(qd[[1]], qd[[2]]),
                  powered_stamps = as.integer(round(quantile(r[["powered_stamps"]], c(0.05, 0.95)))))
fwrite(rbindlist(list(odd, ref), fill = TRUE), "out/h6-features.csv")
fwrite(r[, list(runs = .N), keyby = plateau], "out/h6-run-plateaus.csv")
n <- sum(odd[["run_like"]])
fails <- odd[, paste0(t_start, ": ", ifelse(run_like, "run-like", paste("fails", paste(c("plateau", "current level", "current drop", "step-up")[
  !c(plateau_used_by_runs, cur_median_in_range, cur_drop_in_range, stepped_up)], collapse = ", "))), collapse = ""), by = stretch][["V1"]]
pvd_write_verdict("H6", if (n == 3L) "supported" else if (n == 0L) "rejected" else "cannot_tell", n, sprintf(
  "%d of 3 stretches are run-like. %s. Powered minute stamps of the two 2023-12-11 stretches together: %d; runs' median: %d",
  n, paste(fails, collapse = "; "), sum(odd[grepl("^2023-12-11", t_start), powered_stamps]), as.integer(median(r[["powered_stamps"]]))))
