# H7. Decision rule, fixed in the plan before any run:
#  Temperature: rows of block 5, dropping temp_value >= 1000, one value per minute stamp (median).
#  A temperature minute is powered if its stamp holds a block-1 row with power above zero, else idle.
#  Days from 2023-12-12; usable with at least 60 powered and 60 idle temperature minutes.
#  diff_day = median powered - median idle. scatter = MAD across usable days of the idle medians.
#  Part 1 holds when median diff_day > scatter and at least 80% of usable days have diff_day > 0.
#  Part 2: runs whose advancing span starts on or after 2023-12-12 with at least 60 temperature
#  minutes: rise = median temperature in the last third of the span minus the first third (clock).
#  Part 2 holds when at least 70% of such runs have rise > 0.
#  supported if both parts hold; rejected if median diff_day <= 0; otherwise cannot_tell;
#  fewer than 10 usable days: cannot_tell.
dt <- pvd_load(); b <- pvd_blocks(dt); b1 <- b[block == 1L]; b5 <- b[block == 5L]; runs <- pvd_runs(dt)
bad <- b5[temp_value >= 1000, .N]
tm <- b5[temp_value < 1000, list(temp = median(temp_value)), keyby = t]
pw <- unique(b1[power_ionsrc > 0, t])
fwrite(data.table(block5_rows = nrow(b5), rows_dropped_as_impossible = bad, temperature_minutes = nrow(tm),
                  first = format(min(tm[["t"]])), last = format(max(tm[["t"]])),
                  powered_stamps_from_first = sum(pw >= min(tm[["t"]])),
                  powered_stamps_without_temperature = sum(pw >= min(tm[["t"]]) & !(pw %in% tm[["t"]]))),
       "out/h7-temperature-census.csv")
tm[, powered := t %in% pw]
tm[, day := format(t, "%Y-%m-%d")]
dd <- tm[day >= "2023-12-12", list(powered_minutes = sum(powered), idle_minutes = sum(!powered),
                                   temp_powered = median(temp[powered]), temp_idle = median(temp[!powered])), keyby = day]
dd[, usable := powered_minutes >= 60 & idle_minutes >= 60]
dd[, diff_day := temp_powered - temp_idle]
fwrite(dd, "out/h7-per-day.csv")
u <- dd[usable == TRUE]
scatter <- mad(u[["temp_idle"]], constant = 1); med_diff <- median(u[["diff_day"]]); pos <- mean(u[["diff_day"]] > 0)
pr <- rbindlist(lapply(which(runs[["t_coat_start"]] >= as.POSIXct("2023-12-12", tz = "Asia/Seoul")), function(i) {
  x <- tm[t >= runs[["t_coat_start"]][[i]] & t <= runs[["t_last_advance"]][[i]]]
  if (nrow(x) < 60L) return(data.table(run_id = runs[["run_id"]][[i]], temperature_minutes = nrow(x), rise = NA_real_))
  f <- as.numeric(difftime(x[["t"]], runs[["t_coat_start"]][[i]], units = "mins")) / runs[["advance_minutes"]][[i]]
  data.table(run_id = runs[["run_id"]][[i]], temperature_minutes = nrow(x),
             rise = median(x[["temp"]][f >= 2 / 3]) - median(x[["temp"]][f <= 1 / 3]))
}))
fwrite(pr, "out/h7-per-run.csv")
p2 <- pr[!is.na(rise)]; share2 <- if (nrow(p2)) mean(p2[["rise"]] > 0) else NA_real_
part1 <- med_diff > scatter && pos >= 0.80; part2 <- !is.na(share2) && share2 >= 0.70
v <- if (nrow(u) < 10L) "cannot_tell" else if (part1 && part2) "supported" else if (med_diff <= 0) "rejected" else "cannot_tell"
pvd_write_verdict("H7", v, round(med_diff, 2), sprintf(
  "%d usable days: median powered-minus-idle temperature %.1f (tenths of a degree as recorded), scatter of idle medians %.1f, %.0f%% of days positive. Rise through a run: %d of %d runs positive (%.0f%%), median rise %.1f",
  nrow(u), med_diff, scatter, 100 * pos, sum(p2[["rise"]] > 0), nrow(p2), 100 * share2, median(p2[["rise"]])))
