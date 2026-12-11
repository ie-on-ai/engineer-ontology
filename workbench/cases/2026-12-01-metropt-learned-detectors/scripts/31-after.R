# Described after the tests (2026-12-01). Nothing here changes a rule or a verdict.
#   1. how much of each 2022 month each detector (fitted on 2020, as in the test) spent alerting, against the rule
#   2. which inputs with the state moved from 2020 to 2022: on quiet 2022 hours, each input's median against the
#      2020 fit hours' median, in units of their interquartile range, and the share outside their 1% to 99% range
#   3. refitted on recent normal hours: each detector fitted on each 2022 file's own first hours (usable, not near
#      a reported failure, not on a high day, up to two weeks before the file's first reported failure: 2022-02-14
#      and 2022-05-21), its line as in the test, judged on the rest of the file the same way, beside the rule on
#      the same hours
#   4. fitted on 2020 as in the test, but without the two inputs whose scale changed in the January-to-June file
#      (the reservoir pressure and the pressure switch; item 2), judged on 2022 as in the test
options(metropt.open_held = TRUE)
local({
  H20 <- readRDS(file.path(mp_cache(), "hourly-2020.rds")); ev20 <- mp_events(2020L); e22 <- mp_events(2022L)
  fit <- mp_fit_hours(H20, ev20); files <- names(MP_HELD)
  H22 <- lapply(files, function(f) readRDS(file.path(mp_cache(), sprintf("hourly-2022-%s-v1.rds", f)))); names(H22) <- files
  methods <- CJ(kind = c("iforest", "autoencoder"), inputs = c("state", "blind"))
  month <- function(h) format(as.POSIXct(h * 3600, origin = "1970-01-01", tz = "UTC"), "%Y-%m")

  # 1. alerting share by month
  al <- rbindlist(lapply(seq_len(nrow(methods)), function(i) { m <- methods[i]; d <- mp_detect(fit, unname(H22), m[["inputs"]], m[["kind"]]); line <- mp_line(d[["val"]], 0.99)
    rbindlist(lapply(seq_along(files), function(k) H22[[k]][, list(method = paste(m[["kind"]], m[["inputs"]]), file = files[[k]], hour, usable, alert = d[["scores"]][[k]] > line)])) }))
  rl <- rbindlist(lapply(files, function(f) { H <- H22[[f]]; w <- mpt_watch_hourly(H[["hour"]], H[["share_load"]], H[["usable"]]); w[, list(method = "rule: hourly watch", file = f, hour, usable, alert)] }))
  al <- rbind(al, rl)
  fwrite(al[usable == TRUE, list(usable_hours = .N, judged_hours = sum(!is.na(alert)), alerting_share = round(mean(alert, na.rm = TRUE), 3)), keyby = list(method, file, month = month(hour))], "out/after-alerting-by-month.csv")
  saveRDS(al, file.path(mp_cache(), "after-alerts-2022.rds"))

  # 2. inputs that moved
  q22 <- rbindlist(lapply(files, function(f) { H <- H22[[f]][usable == TRUE]; H[!mp_near(hour, e22[file == f])][, file := f] }))
  fwrite(rbindlist(lapply(MP_INPUTS[["state"]], function(v) { a <- fit[[v]]; med <- stats::median(a, na.rm = TRUE); iqr <- stats::IQR(a, na.rm = TRUE); lo <- stats::quantile(a, 0.01, na.rm = TRUE); hi <- stats::quantile(a, 0.99, na.rm = TRUE)
    q22[, list(input = v, median_2020 = signif(med, 4), median_2022 = signif(stats::median(get(v), na.rm = TRUE), 4), shift_in_iqr = if (iqr > 0) round((stats::median(get(v), na.rm = TRUE) - med) / iqr, 2) else NA_real_,
               outside_2020_range = round(mean(get(v) < lo | get(v) > hi, na.rm = TRUE), 3)), by = file] }))[order(file, -abs(shift_in_iqr))], "out/after-drift-inputs.csv")

  # 3. refitted on recent normal hours
  cuts <- c(`jan-jun` = "2022-02-14", `apr-jul` = "2022-05-21")
  rr <- lapply(files, function(f) {
    cut <- as.numeric(as.POSIXct(cuts[[f]], tz = "UTC")) / 3600; H <- H22[[f]]; ev <- e22[file == f]
    ft <- mp_fit_hours(H, ev, before = cut); J <- H[hour >= cut]
    out <- lapply(seq_len(nrow(methods)), function(i) { m <- methods[i]; d <- mp_detect(ft, list(J), m[["inputs"]], m[["kind"]])
      W <- mp_sustain(J[["hour"]], d[["scores"]][[1L]] > mp_line(d[["val"]], 0.99), J[["usable"]]); W[usable == FALSE, alert := NA]
      j <- mp_judge(W, ev); list(method = paste(m[["kind"]], m[["inputs"]]), j = j) })
    w <- mpt_watch_hourly(H[["hour"]], H[["share_load"]], H[["usable"]])[hour >= cut]
    out <- c(out, list(list(method = "rule: hourly watch", j = mp_judge(w[, list(hour, usable, alert, sustained_start, in_sustained)], ev))))
    lapply(out, function(o) list(sum = data.table(method = o[["method"]], file = f, fit_hours = nrow(ft), failures = nrow(o[["j"]][["by_failure"]]),
                                                  detected = sum(o[["j"]][["by_failure"]][["detected_in_window"]]), warned_2h_ahead = sum(o[["j"]][["by_failure"]][["warned_2h_ahead"]]),
                                                  quiet_days = o[["j"]][["quiet_days"]], false_alert_days = o[["j"]][["false_alert_days"]]),
                                 by = cbind(data.table(method = o[["method"]], file = f, type = ev[["type"]]), o[["j"]][["by_failure"]])))
  })
  rr <- unlist(rr, recursive = FALSE)
  s <- rbindlist(lapply(rr, `[[`, "sum"))
  fwrite(rbind(s, s[, list(file = "both", fit_hours = sum(fit_hours), failures = sum(failures), detected = sum(detected), warned_2h_ahead = sum(warned_2h_ahead),
                            quiet_days = sum(quiet_days), false_alert_days = sum(false_alert_days)), by = method])[, false_alert_share := round(false_alert_days / quiet_days, 3)][order(method, file)],
         "out/after-refit-recent.csv")
  fwrite(rbindlist(lapply(rr, `[[`, "by"))[order(method, file, failure)], "out/after-refit-recent-by-failure.csv")

  # 4. without the two moved inputs
  MP_INPUTS[["state_without_two"]] <<- setdiff(MP_INPUTS[["state"]], c("Pressure_switch_on", "Reservoirs_steady"))
  MP_INPUTS[["blind_without_two"]] <<- setdiff(MP_INPUTS[["blind"]], c("Pressure_switch_mean", "Pressure_switch_sd", "Reservoirs_mean", "Reservoirs_sd"))
  m2 <- CJ(kind = c("iforest", "autoencoder"), inputs = c("state_without_two", "blind_without_two"))
  w2 <- lapply(seq_len(nrow(m2)), function(i) { m <- m2[i]; d <- mp_detect(fit, unname(H22), m[["inputs"]], m[["kind"]]); line <- mp_line(d[["val"]], 0.99)
    o <- lapply(seq_along(files), function(k) { H <- H22[[k]]; W <- mp_sustain(H[["hour"]], d[["scores"]][[k]] > line, H[["usable"]]); W[usable == FALSE, alert := NA]
      j <- mp_judge(W, e22[file == files[[k]]]); data.table(file = files[[k]], detected = sum(j[["by_failure"]][["detected_in_window"]]), warned_2h_ahead = sum(j[["by_failure"]][["warned_2h_ahead"]]),
                                                         oil_leaks_detected = sum(j[["by_failure"]][e22[file == files[[k]], type] == "Oil leak", detected_in_window]), quiet_days = j[["quiet_days"]], false_alert_days = j[["false_alert_days"]]) })
    o <- rbindlist(o); rbind(o, o[, list(file = "both", detected = sum(detected), warned_2h_ahead = sum(warned_2h_ahead), oil_leaks_detected = sum(oil_leaks_detected), quiet_days = sum(quiet_days), false_alert_days = sum(false_alert_days))])[
      , `:=`(method = paste(m[["kind"]], m[["inputs"]]), false_alert_share = round(false_alert_days / quiet_days, 3))][] })
  fwrite(rbindlist(w2)[, c("method", "file", "detected", "warned_2h_ahead", "oil_leaks_detected", "quiet_days", "false_alert_days", "false_alert_share"), with = FALSE][order(method, file)], "out/after-without-two-inputs.csv")
})
