# PROPOSED unit (the author confirms at the checkpoint): the load cycle.
# The compressor goes under load when pressure in the air production unit falls to its start level,
# pumps until the pressure is back up, then rests (off or running offloaded) until the next start.
# "Under load" is read from the motor current, by the description's own bands: about 7 A under load,
# about 4 A offloaded, about 0 A off. Here: under load = motor current of 5 A or more.
# One cycle = one stretch under load and the rest that follows. Rows are about 10 s apart, so a hole
# of more than 60 s in the record ends a cycle instead of bridging it.
suppressPackageStartupMessages(library(data.table))
d <- mpt_load()
cy <- ea_cycles(d[["t"]], d[["Motor_current"]] >= 5, d[["TP3"]], max_gap_s = 60)
setnames(cy, c("heat_s", "cool_s", "temp_at_on", "temp_peak"), c("load_s", "rest_s", "tp3_at_start", "tp3_peak"))
cy[, start := as.POSIXct(t_on, origin = "1970-01-01", tz = "UTC")]
cy[, day := as.IDate(start)]
fwrite(cy[, list(start = format(start), load_s, rest_s, closed, tp3_at_start = round(tp3_at_start, 3), tp3_peak = round(tp3_peak, 3))], "out/cycles.csv")
q <- function(x) as.list(round(quantile(x, c(0.01, 0.25, 0.5, 0.75, 0.99), na.rm = TRUE), 2))
fwrite(rbindlist(list(c(list(measure = "time under load, s"), q(cy[closed == TRUE, load_s])), c(list(measure = "rest before the next load, s"), q(cy[["rest_s"]])),
                      c(list(measure = "panel pressure TP3 when the load starts, bar"), q(cy[["tp3_at_start"]])),
                      c(list(measure = "highest TP3 while under load, bar"), q(cy[["tp3_peak"]])))), "out/cycles-summary.csv")
fwrite(data.table(cycles = nrow(cy), closed = sum(cy[["closed"]]), with_a_rest_measured = sum(!is.na(cy[["rest_s"]])),
                  load_under_20s = sum(cy[["load_s"]] < 20)), "out/cycles-count.csv")
# per day: hours of record, share of the recorded time under load, cycles, and the typical cycle
dd <- d[, list(dt = c(pmin(diff(t), 60), 10), load = Motor_current >= 5, day = as.IDate(timestamp))]
day <- dd[, list(hours_recorded = round(sum(dt) / 3600, 2), under_load_share = round(sum(dt[load]) / sum(dt), 4)), keyby = day]
day <- merge(day, cy[, list(cycles = .N, load_s_median = median(load_s[closed]), rest_s_median = median(rest_s, na.rm = TRUE)), keyby = day], by = "day", all.x = TRUE)
day[, usable := hours_recorded >= 12]
fwrite(day, "out/days.csv")
fwrite(day[, list(days = .N, usable_days = sum(usable), days_with_no_load = sum(is.na(cycles) | cycles == 0))], "out/days-count.csv")
