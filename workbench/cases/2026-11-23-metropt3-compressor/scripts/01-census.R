# Census: what the file holds along time, and what state the machine is in.
d <- mpt_load()
dt <- diff(d[["t"]])
fwrite(data.table(rows = nrow(d), columns = ncol(d) - 1L, first = format(min(d[["timestamp"]])), last = format(max(d[["timestamp"]])),
                  backward_steps = sum(dt < 0), index_step = paste(unique(diff(d[["idx"]])), collapse = "/"),
                  share_10s = round(mean(dt > 9 & dt <= 10), 4), share_under_10s = round(mean(dt <= 9), 4), share_over_11s = round(mean(dt > 11), 4),
                  gaps_over_1h = sum(dt > 3600), longest_gap_hours = round(max(dt) / 3600, 1),
                  hours_covered = round(sum(dt[dt <= 60]) / 3600), hours_in_span = round((max(d[["t"]]) - min(d[["t"]])) / 3600)), "out/census-file.csv")
g <- ea_gaps(d[["timestamp"]], 60)
fwrite(g[, list(start = format(start), end = format(end), gap_hours = round(gap_minutes / 60, 2))][order(-gap_hours)], "out/census-gaps.csv")
ana <- c("TP2", "TP3", "H1", "DV_pressure", "Reservoirs", "Oil_temperature", "Motor_current")
fwrite(rbindlist(lapply(ana, function(a) { q <- quantile(d[[a]], c(0, .01, .5, .99, 1)); data.table(signal = a, min = round(q[[1]], 2), p01 = round(q[[2]], 2),
  median = round(q[[3]], 2), p99 = round(q[[4]], 2), max = round(q[[5]], 2), missing = sum(is.na(d[[a]]))) })), "out/census-analogue.csv")
dig <- c("COMP", "DV_eletric", "Towers", "MPG", "LPS", "Pressure_switch", "Oil_level", "Caudal_impulses")
fwrite(rbindlist(lapply(dig, function(a) data.table(signal = a, share_active = round(mean(d[[a]] == 1), 4), distinct = uniqueN(d[[a]])))), "out/census-digital.csv")
# operating state from the motor current, by the description's own bands: about 0 A off, 4 A offloaded, 7 A under load
d[, state := fifelse(Motor_current < 1, "off", fifelse(Motor_current < 5, "running offloaded", "under load"))]
fwrite(d[, list(rows = .N, share = round(.N / nrow(d), 4), dv_electric_active = round(mean(DV_eletric == 1), 3), comp_active = round(mean(COMP == 1), 3),
                tp2_median = round(median(TP2), 2)), keyby = state], "out/census-state.csv")
fwrite(d[, list(rows = .N, days = uniqueN(as.IDate(timestamp)), under_load_share = round(mean(Motor_current >= 5), 4)), keyby = list(month = format(timestamp, "%Y-%m"))],
       "out/census-months.csv")
# the operator's reports against the record: is there data in each reported window?
e <- mpt_events()
fwrite(e[, list(failure, start = format(start), end = format(end), maintenance_as_read = format(maintenance_as_read),
                rows_in_window = vapply(seq_len(.N), function(i) d[timestamp >= start[i] & timestamp <= end[i], .N], integer(1)),
                window_hours = round(as.numeric(difftime(end, start, units = "hours")), 1))], "out/census-events.csv")
