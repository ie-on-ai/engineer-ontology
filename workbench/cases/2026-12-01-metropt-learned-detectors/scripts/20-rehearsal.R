# Rehearsal inside 2020, forward in time, with the functions the test will use: each detector is fitted on
# the 2020 hours before a cut (mp_fit_hours) and judged on the hours after it, with its alert line at three
# quantiles; the 2020 case's hourly watch is judged on the same hours. Split A cuts on 2020-04-11 (four leaks
# judged), split B on 2020-05-22 (three). The test fits on all of 2020 and judges 2022.
local({
  H <- readRDS(file.path(mp_cache(), "hourly-2020.rds")); ev <- mp_events(2020L)
  rule <- mpt_watch_hourly(H[["hour"]], H[["share_load"]], H[["usable"]])
  cuts <- c(A = "2020-04-11", B = "2020-05-22"); qs <- c(0.99, 0.995, 0.999)
  grid <- CJ(split = names(cuts), kind = c("iforest", "autoencoder"), inputs = names(MP_INPUTS))
  res <- lapply(seq_len(nrow(grid)), function(i) {
    g <- grid[i]; cut <- as.numeric(as.POSIXct(cuts[[g[["split"]]]], tz = "UTC")) / 3600
    fit <- mp_fit_hours(H, ev, before = cut); J <- H[hour >= cut]; ej <- ev[as.numeric(start) >= cut * 3600]
    d <- mp_detect(fit, list(J), g[["inputs"]], g[["kind"]])
    lapply(qs, function(q) {
      W <- mp_sustain(J[["hour"]], d[["scores"]][[1L]] > mp_line(d[["val"]], q), J[["usable"]]); W[usable == FALSE, alert := NA]
      j <- mp_judge(W, ej)
      list(sum = data.table(split = g[["split"]], method = paste(g[["kind"]], g[["inputs"]]), q = q, fit_hours = nrow(fit), failures = nrow(ej),
                            warned_24h = sum(j[["by_failure"]][["warned_24h"]]), warned_2h_ahead = sum(j[["by_failure"]][["warned_2h_ahead"]]),
                            detected = sum(j[["by_failure"]][["detected_in_window"]]), quiet_days = j[["quiet_days"]], false_alert_days = j[["false_alert_days"]],
                            false_alert_share = round(j[["false_alert_share"]], 3)),
           fail = cbind(data.table(split = g[["split"]], method = paste(g[["kind"]], g[["inputs"]]), q = q), j[["by_failure"]]))
    })
  })
  res <- unlist(res, recursive = FALSE)
  rr <- lapply(names(cuts), function(s) {
    cut <- as.numeric(as.POSIXct(cuts[[s]], tz = "UTC")) / 3600; ej <- ev[as.numeric(start) >= cut * 3600]
    j <- mp_judge(rule[hour >= cut, list(hour, usable, alert, sustained_start, in_sustained)], ej)
    list(sum = data.table(split = s, method = "rule: hourly watch", q = NA_real_, fit_hours = NA_integer_, failures = nrow(ej),
                          warned_24h = sum(j[["by_failure"]][["warned_24h"]]), warned_2h_ahead = sum(j[["by_failure"]][["warned_2h_ahead"]]),
                          detected = sum(j[["by_failure"]][["detected_in_window"]]), quiet_days = j[["quiet_days"]], false_alert_days = j[["false_alert_days"]],
                          false_alert_share = round(j[["false_alert_share"]], 3)),
         fail = cbind(data.table(split = s, method = "rule: hourly watch", q = NA_real_), j[["by_failure"]]))
  })
  all <- c(res, rr)
  fwrite(rbindlist(lapply(all, `[[`, "sum"))[order(split, method, q)], "out/rehearsal-summary.csv")
  fwrite(rbindlist(lapply(all, `[[`, "fail"))[order(split, method, q, failure)], "out/rehearsal-by-failure.csv")
})
