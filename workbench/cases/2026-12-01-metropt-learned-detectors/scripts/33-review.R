# Found in review (2026-12-01). Nothing here changes a rule or a verdict.
#   1. the test, file by file: detections, warnings and false-alert days per method in each 2022 file
#   2. how much each method alerted in the 24 hours before each failure, inside it, and on quiet days, per file
#   3. the channels that read flat or zero in the January-to-June file: the three switches' share of time on,
#      and the reservoir pressure's spread and its correlation with the tank pressure across hours, per period
#   4. fitted on 2020 without all four of those inputs, judged as in the test, per file
#   5. the test's numbers at lines at the 99.5th and 99.9th percentile
#   6. leaving out each failure in turn: each method's detections and warnings on the other four
options(metropt.open_held = TRUE)
local({
  H20 <- readRDS(file.path(mp_cache(), "hourly-2020.rds")); ev20 <- mp_events(2020L); e22 <- mp_events(2022L)
  fit <- mp_fit_hours(H20, ev20); files <- names(MP_HELD)
  H22 <- lapply(files, function(f) readRDS(file.path(mp_cache(), sprintf("hourly-2022-%s-v1.rds", f)))); names(H22) <- files
  methods <- CJ(kind = c("iforest", "autoencoder"), inputs = c("state", "blind"))
  judge_files <- function(alerts_by_file) rbindlist(lapply(files, function(f) { W <- alerts_by_file[[f]]; j <- mp_judge(W, e22[file == f])
    data.table(file = f, failures = nrow(j[["by_failure"]]), detected = sum(j[["by_failure"]][["detected_in_window"]]), warned_2h_ahead = sum(j[["by_failure"]][["warned_2h_ahead"]]),
               oil_leaks_detected = sum(j[["by_failure"]][e22[file == f, type] == "Oil leak", detected_in_window]), quiet_days = j[["quiet_days"]], false_alert_days = j[["false_alert_days"]]) }))
  detector_alerts <- function(inputs, kind, q) { d <- mp_detect(fit, unname(H22), inputs, kind); line <- mp_line(d[["val"]], q)
    setNames(lapply(seq_along(files), function(k) { H <- H22[[k]]; W <- mp_sustain(H[["hour"]], d[["scores"]][[k]] > line, H[["usable"]]); W[usable == FALSE, alert := NA]; W }), files) }
  rule_alerts <- setNames(lapply(files, function(f) { H <- H22[[f]]; mpt_watch_hourly(H[["hour"]], H[["share_load"]], H[["usable"]])[, list(hour, usable, alert, sustained_start, in_sustained)] }), files)

  # 1 and 2: the test, file by file, and alerting around the failures
  al <- c(lapply(seq_len(nrow(methods)), function(i) list(method = paste(methods[i][["kind"]], methods[i][["inputs"]]), a = detector_alerts(methods[i][["inputs"]], methods[i][["kind"]], 0.99))),
          list(list(method = "rule: hourly watch", a = rule_alerts)))
  fwrite(rbindlist(lapply(al, function(x) judge_files(x[["a"]])[, method := x[["method"]]]))[, false_alert_share := round(false_alert_days / quiet_days, 3)][order(file, method)], "out/after-review-by-file.csv")
  fwrite(rbindlist(lapply(al, function(x) rbindlist(lapply(files, function(f) { W <- x[["a"]][[f]]; ev <- e22[file == f]; tt <- W[["hour"]] * 3600
    before <- Reduce(`|`, lapply(seq_len(nrow(ev)), function(i) tt >= as.numeric(ev[["start"]][[i]]) - 24 * 3600 & tt + 3600 <= as.numeric(ev[["start"]][[i]])), FALSE)
    inside <- Reduce(`|`, lapply(seq_len(nrow(ev)), function(i) tt + 3600 > as.numeric(ev[["start"]][[i]]) & tt <= as.numeric(ev[["end"]][[i]])), FALSE)
    quiet <- mp_day(W[["hour"]]) %in% mp_quiet_days(W, ev)[["day"]]
    data.table(method = x[["method"]], file = f, alerting_24h_before = round(mean(W[["alert"]][before], na.rm = TRUE), 3), alerting_inside = round(mean(W[["alert"]][inside], na.rm = TRUE), 3),
               alerting_quiet_days = round(mean(W[["alert"]][quiet], na.rm = TRUE), 3)) })))), "out/after-review-alerting-around.csv")

  # 3: the four channels
  per <- rbind(H20[usable == TRUE][, period := "2020"], rbindlist(lapply(files, function(f) H22[[f]][usable == TRUE][, period := f])), fill = TRUE)
  fwrite(per[, list(hours = .N, pressure_switch_on = round(stats::median(Pressure_switch_on), 3), oil_level_on = round(stats::median(Oil_level_on), 3), caudal_impulses_on = round(stats::median(Caudal_impulses_on), 3),
                    reservoirs_median = round(stats::median(Reservoirs_mean), 3), reservoirs_sd_across_hours = round(stats::sd(Reservoirs_mean), 3),
                    reservoirs_tp3_correlation = round(stats::cor(Reservoirs_mean, TP3_mean, use = "complete.obs"), 3)), keyby = period], "out/after-review-channels.csv")

  # 4: without the four inputs
  MP_INPUTS[["state_without_four"]] <<- setdiff(MP_INPUTS[["state"]], c("Pressure_switch_on", "Oil_level_on", "Caudal_impulses_on", "Reservoirs_steady"))
  MP_INPUTS[["blind_without_four"]] <<- setdiff(MP_INPUTS[["blind"]], paste0(rep(c("Pressure_switch", "Oil_level", "Caudal_impulses", "Reservoirs"), each = 2L), c("_mean", "_sd")))
  w4 <- rbindlist(lapply(c("iforest", "autoencoder"), function(k) rbindlist(lapply(c("state_without_four", "blind_without_four"), function(inp) judge_files(detector_alerts(inp, k, 0.99))[, method := paste(k, inp)]))))
  fwrite(rbind(w4, w4[, list(file = "both", failures = sum(failures), detected = sum(detected), warned_2h_ahead = sum(warned_2h_ahead), oil_leaks_detected = sum(oil_leaks_detected),
                              quiet_days = sum(quiet_days), false_alert_days = sum(false_alert_days)), by = method])[, false_alert_share := round(false_alert_days / quiet_days, 3)][order(method, file)],
         "out/after-review-without-four.csv")

  # 5: other lines
  fwrite(rbindlist(lapply(c(0.995, 0.999), function(q) rbindlist(lapply(seq_len(nrow(methods)), function(i) {
    j <- judge_files(detector_alerts(methods[i][["inputs"]], methods[i][["kind"]], q))
    j[, list(line = q, method = paste(methods[i][["kind"]], methods[i][["inputs"]]), detected = sum(detected), warned_2h_ahead = sum(warned_2h_ahead), oil_leaks_detected = sum(oil_leaks_detected),
             quiet_days = sum(quiet_days), false_alert_days = sum(false_alert_days), false_alert_share = round(sum(false_alert_days) / sum(quiet_days), 3))] })))), "out/after-review-lines.csv")

  # 6: leaving out each failure (from the test's own per-failure table)
  bf <- fread("out/test-by-failure.csv")
  fwrite(rbindlist(lapply(seq_len(nrow(e22)), function(i) { f <- e22[["file"]][[i]]; n <- e22[["failure"]][[i]]
    bf[!(file == f & failure == n), list(left_out = paste(f, n, e22[["type"]][[i]]), detected = sum(detected_in_window), warned_2h_ahead = sum(warned_2h_ahead), oil_leaks_detected = sum(detected_in_window[type == "Oil leak"])), by = method] })),
    "out/after-review-leave-one-failure.csv")
})
