# H3. Decision rule, fixed in the plan before any run:
#  plateau per run as in H2, in run order. A level episode = consecutive runs with the same
#  plateau; its days = last run's t_coat_start minus the first run's, plus 1.
#  levels_for_90 = the smallest number of distinct plateau values that hold at least 90% of runs.
#  share_long = runs in episodes of 7 days or more, over all runs.
#  supported if levels_for_90 <= 6 and share_long >= 0.80; rejected if the median episode holds
#  2 runs or fewer; otherwise cannot_tell.
dt <- pvd_load(); b1 <- pvd_blocks(dt)[block == 1L]; runs <- pvd_runs(dt)
h3 <- rbindlist(lapply(seq_len(nrow(runs)), function(i) {
  x <- b1[row >= runs[["row_start"]][[i]] & row <= runs[["row_end"]][[i]] & setup_volt_ionsrc >= 100]
  data.table(run_id = runs[["run_id"]][[i]], t_coat_start = runs[["t_coat_start"]][[i]], plateau = pvd_plateau(x))
}))
h3[, episode := rleid(plateau)]
ep <- h3[, list(plateau = plateau[1L], runs = .N, first = format(min(t_coat_start), "%Y-%m-%d"), last = format(max(t_coat_start), "%Y-%m-%d"),
                days = as.numeric(difftime(max(t_coat_start), min(t_coat_start), units = "days")) + 1), by = episode]
h3 <- merge(h3, ep[, list(episode, episode_days = days)], by = "episode")[order(run_id)]   # unrounded: the 7-day line is applied as written
ep[, days := round(days, 2)]
fwrite(h3[, list(run_id, t_coat_start = format(t_coat_start), plateau, episode, episode_days = round(episode_days, 3))], "out/h3-per-run.csv")
fwrite(ep, "out/h3-episodes.csv")
lv <- h3[, list(runs = .N), by = plateau][order(-runs)]
lv[, cum_share := cumsum(runs) / sum(runs)]
fwrite(lv, "out/h3-levels.csv")
levels_for_90 <- which(lv[["cum_share"]] >= 0.90)[1L]
share_long <- mean(h3[["episode_days"]] >= 7)
v <- if (levels_for_90 <= 6 && share_long >= 0.80) "supported" else if (median(ep[["runs"]]) <= 2) "rejected" else "cannot_tell"
pvd_write_verdict("H3", v, round(share_long, 4), sprintf(
  "%d plateau values hold 90%% of runs (%d distinct in all); %d episodes, median %g runs per episode; %d of %d runs (%.1f%%) sit in episodes of 7 days or more. The dates each level changed are in out/h3-episodes.csv",
  levels_for_90, nrow(lv), nrow(ep), median(ep[["runs"]]), sum(h3[["episode_days"]] >= 7), nrow(h3), 100 * share_long))
