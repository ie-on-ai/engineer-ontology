# H2. Decision rule, fixed in the plan before any run:
#  Per run, rows from row_start to row_end with set value >= 100, in row order.
#  plateau = pvd_plateau of those rows. counter_at_plateau = counter at the first row whose
#  rounded set value equals the plateau. only_up = every change of the rounded set value
#  before that row is an increase. A run fits when only_up and counter_at_plateau < 1000.
#  A run with no plateau is not eligible. share = fitting / eligible.
#  supported at >= 0.80, rejected at <= 0.50, needs 20 eligible runs.
dt <- pvd_load(); b1 <- pvd_blocks(dt)[block == 1L]; runs <- pvd_runs(dt)
h2 <- rbindlist(lapply(seq_len(nrow(runs)), function(i) {
  x <- b1[row >= runs[["row_start"]][[i]] & row <= runs[["row_end"]][[i]] & setup_volt_ionsrc >= 100]
  p <- pvd_plateau(x)
  if (is.na(p)) return(data.table(run_id = runs[["run_id"]][[i]], plateau = NA_real_))
  s <- round(x[["setup_volt_ionsrc"]], 1); first <- which(s == p)[1L]
  before <- s[seq_len(first)]; lev <- before[c(TRUE, diff(before) != 0)]; ch <- diff(lev)
  data.table(run_id = runs[["run_id"]][[i]], t_coat_start = format(runs[["t_coat_start"]][[i]]), plateau = p,
             changes_before_plateau = length(ch), up = sum(ch > 0), down = sum(ch < 0),
             only_up = all(ch > 0), counter_at_plateau = x[["item_length_ionsrc"]][first],
             first_set = lev[[1L]],
             wait_minutes = as.numeric(difftime(runs[["t_coat_start"]][[i]], x[["t"]][[1L]], units = "mins")),
             changes_from_first_advance = { y <- round(x[t >= runs[["t_coat_start"]][[i]], setup_volt_ionsrc], 1); sum(diff(y) != 0) })
}), fill = TRUE)
h2[, eligible := !is.na(plateau)]
h2[, fits := eligible & only_up & counter_at_plateau < 1000]
# KAMP's terms let derived numbers out, never the data: the counter where the plateau is reached and the first
# set value are readings; the file keeps whether the plateau came before counter 1,000, which the rule uses
# (2026-12-11, before the case went public in full).
h2[, plateau_before_1000 := counter_at_plateau < 1000]
fwrite(h2[, !c("counter_at_plateau", "first_set")], "out/h2-per-run.csv")
e <- h2[eligible == TRUE]; share <- mean(e[["fits"]])
# why the rule could not decide: what the 61 runs that "start at the plateau" were doing
z <- e[changes_before_plateau == 0]
fwrite(data.table(runs_starting_at_plateau = nrow(z),
                  median_minutes_from_first_row_at_100_to_first_advance = median(z[["wait_minutes"]]),
                  runs_with_a_set_value_change_after_first_advance = sum(e[["changes_from_first_advance"]] > 0),
                  eligible_runs = nrow(e)), "out/h2-why-undecided.csv")
pvd_write_verdict("H2", pvd_verdict(share, nrow(e), hi = 0.80, lo = 0.50, n_min = 20), round(share, 4), sprintf(
  "%d of %d runs fit (%.1f%%): only upward steps before the plateau and plateau reached before counter 1,000. %d runs start directly at the plateau; %d have a downward step before it; %d reach the plateau at counter 1,000 or later; median %d upward steps",
  sum(e[["fits"]]), nrow(e), 100 * share, sum(e[["changes_before_plateau"]] == 0), sum(e[["down"]] > 0),
  sum(e[["counter_at_plateau"]] >= 1000), as.integer(median(e[["up"]]))))
