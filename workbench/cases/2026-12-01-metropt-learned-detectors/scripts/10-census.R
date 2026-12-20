# Census of the known part, 2020 (MetroPT-3), in the hours the detectors read; and the reported failures of
# both periods, as the documentation gives them (the 2022 data itself is not read here).
local({
  H <- mp_hourly(mpt_load()[, c("t", MP_SIGNALS), with = FALSE]); ev <- mp_events(2020L)
  saveRDS(H, file.path(mp_cache(), "hourly-2020.rds"))
  fwrite(H[, list(hours = .N, usable_hours = sum(usable), first = format(as.POSIXct(min(hour) * 3600, origin = "1970-01-01", tz = "UTC")),
                  last = format(as.POSIXct(max(hour) * 3600, origin = "1970-01-01", tz = "UTC")), median_recorded_min = round(stats::median(recorded_s) / 60, 1))], "out/census-2020-hours.csv")
  hd <- mp_high_days(H)
  rep_days <- unique(unlist(lapply(seq_len(nrow(ev)), function(i) as.integer(seq(as.IDate(ev[["start"]][[i]]), as.IDate(ev[["end"]][[i]]), by = 1L)))))
  fwrite(hd[, list(day, share = round(share, 4), in_a_reported_window = as.integer(day) %in% rep_days)], "out/census-2020-high-days.csv")
  fit <- mp_fit_hours(H, ev)
  fwrite(data.table(usable_hours = sum(H[["usable"]]), near_a_reported_failure = H[usable == TRUE, sum(mp_near(hour, ev))],
                    on_a_high_day = H[usable == TRUE & !mp_near(hour, ev), sum(mp_day(hour) %in% hd[["day"]])], fit_hours = nrow(fit)), "out/census-2020-fit-hours.csv")
  U <- H[usable == TRUE]
  fwrite(rbindlist(lapply(names(MP_INPUTS), function(g) rbindlist(lapply(MP_INPUTS[[g]], function(v) data.table(inputs = g, input = v,
    median = signif(stats::median(U[[v]], na.rm = TRUE), 4), iqr = signif(stats::IQR(U[[v]], na.rm = TRUE), 4), missing = round(mean(is.na(U[[v]])), 3)))))), "out/census-inputs.csv")
  e22 <- mp_events(2022L)
  fwrite(rbind(ev[, list(period = "2020", file = "metropt-3", failure, start = format(start), end = format(end), type, hours = round(as.numeric(end - start, units = "hours"), 1))],
               e22[, list(period = "2022", file, failure, start = format(start), end = format(end), type, hours = round(as.numeric(end - start, units = "hours"), 1))]), "out/census-events.csv")
})
