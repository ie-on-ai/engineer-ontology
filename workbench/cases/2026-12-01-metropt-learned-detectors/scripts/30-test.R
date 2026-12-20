# The test. Rules as agreed at the checkpoint (checkpoint.md, case.json) and committed before the 2022 data
# was opened beyond its shape and one quiet day.
#
# Fit: every detector on all 2020 fit hours (mp_fit_hours), its line the 99th percentile of its scores on the
# last fifth of them. Judged: each 2022 file on its own reported failures (the two files are two units' records,
# out/hold-back-overlap.csv), 2022's 1 Hz record thinned to 10 s; counts pooled over the two files (detections
# and warnings summed; false-alert share = quiet days with a sustained alert beginning, summed, over quiet days,
# summed). Rival: the 2020 case's hourly watch on the share of time under load, run on each 2022 file.
# H1 isolation forest with the state: detected >= 4 of 5 and false-alert share <= 0.10 supported; detected <= 2
#    or false-alert share > 0.25 rejected; otherwise cannot tell.
# H2 autoencoder with the state: as H1.
# H3 isolation forest with the state against the rule: false-alert share ratio (detector / rule) <= 0.5 and
#    detected >= the rule's supported; ratio >= 1 or detected <= the rule's - 2 rejected; otherwise cannot tell.
#    If the rule has no false alert: rejected if the detector has any, otherwise cannot tell.
# H4 autoencoder with the state against the rule: as H3.
# H5 early warning: the most failures warned 2 h ahead by any of the four detectors: >= 2 supported, 0 rejected,
#    1 cannot tell.
# H6 the state helps: for each detector, with the state against without, on (detected, false-alert days):
#    better = at least as many detected and no more false-alert days, one of them strictly; worse = the reverse.
#    Both detectors better supported; both worse rejected; otherwise cannot tell.
# H7 the oil leaks: detections of the two oil leaks by the two detectors with the state (of 4): 4 supported,
#    0 rejected, otherwise cannot tell.
options(metropt.open_held = TRUE)
local({
  H20 <- readRDS(file.path(mp_cache(), "hourly-2020.rds")); ev20 <- mp_events(2020L); e22 <- mp_events(2022L)
  fit <- mp_fit_hours(H20, ev20)
  files <- names(MP_HELD)
  H22 <- lapply(files, function(f) {
    key <- file.path(mp_cache(), sprintf("hourly-2022-%s-v1.rds", f))
    if (!file.exists(key)) saveRDS(mp_hourly(mp_thin10(mp_load_held(f)[, c("t", MP_SIGNALS), with = FALSE])), key)
    readRDS(key)
  }); names(H22) <- files
  fwrite(rbindlist(lapply(files, function(f) H22[[f]][, list(file = f, hours = .N, usable_hours = sum(usable), first = format(as.POSIXct(min(hour) * 3600, origin = "1970-01-01", tz = "UTC")),
                                                           last = format(as.POSIXct(max(hour) * 3600, origin = "1970-01-01", tz = "UTC")))]))[, fit_hours_2020 := nrow(fit)][], "out/test-hours.csv")
  judge_one <- function(f, W) { ev <- e22[file == f]; j <- mp_judge(W, ev)
    list(by = cbind(data.table(file = f, type = ev[["type"]]), j[["by_failure"]]), quiet = j[["quiet_days"]], fa = j[["false_alert_days"]]) }
  methods <- CJ(kind = c("iforest", "autoencoder"), inputs = c("state", "blind"))
  res <- lapply(seq_len(nrow(methods)), function(i) {
    m <- methods[i]; d <- mp_detect(fit, unname(H22), m[["inputs"]], m[["kind"]]); line <- mp_line(d[["val"]], 0.99)
    out <- lapply(seq_along(files), function(k) { H <- H22[[k]]; W <- mp_sustain(H[["hour"]], d[["scores"]][[k]] > line, H[["usable"]]); W[usable == FALSE, alert := NA]; judge_one(files[[k]], W) })
    list(method = paste(m[["kind"]], m[["inputs"]]), line = line, out = out)
  })
  rule <- list(method = "rule: hourly watch", line = NA_real_, out = lapply(files, function(f) {
    H <- H22[[f]]; w <- mpt_watch_hourly(H[["hour"]], H[["share_load"]], H[["usable"]]); judge_one(f, w[, list(hour, usable, alert, sustained_start, in_sustained)]) }))
  allr <- c(res, list(rule))
  by_f <- rbindlist(lapply(allr, function(r) rbindlist(lapply(r[["out"]], `[[`, "by"))[, method := r[["method"]]]))
  summ <- rbindlist(lapply(allr, function(r) { b <- rbindlist(lapply(r[["out"]], `[[`, "by")); q <- sum(vapply(r[["out"]], `[[`, 0L, "quiet")); fa <- sum(vapply(r[["out"]], `[[`, 0L, "fa"))
    data.table(method = r[["method"]], line = signif(r[["line"]], 4), failures = nrow(b), detected = sum(b[["detected_in_window"]]), warned_24h = sum(b[["warned_24h"]]),
               warned_2h_ahead = sum(b[["warned_2h_ahead"]]), oil_leaks_detected = sum(b[type == "Oil leak", detected_in_window]), quiet_days = q, false_alert_days = fa, false_alert_share = round(fa / q, 4)) }))
  fwrite(summ, "out/test-summary.csv")
  fwrite(by_f[, list(method, file, failure, type, judged_hours_before, warned_24h, warned_2h_ahead, earliest_hours_before, detected_in_window)][order(method, file, failure)], "out/test-by-failure.csv")

  g <- function(m) summ[method == m]; rl <- g("rule: hourly watch")
  three <- function(sup, rej) if (sup) "supported" else if (rej) "rejected" else "cannot_tell"
  for (h in list(list("H1", "iforest state"), list("H2", "autoencoder state"))) { s <- g(h[[2L]])
    ea_write_verdict(h[[1L]], three(s[["detected"]] >= 4L && s[["false_alert_share"]] <= 0.10, s[["detected"]] <= 2L || s[["false_alert_share"]] > 0.25), s[["detected"]],
                     sprintf("%s: detected %d of %d failures; false alerts on %d of %d quiet days (%.3f)", h[[2L]], s[["detected"]], s[["failures"]], s[["false_alert_days"]], s[["quiet_days"]], s[["false_alert_share"]])) }
  for (h in list(list("H3", "iforest state"), list("H4", "autoencoder state"))) { s <- g(h[[2L]])
    ratio <- if (rl[["false_alert_share"]] > 0) s[["false_alert_share"]] / rl[["false_alert_share"]] else NA_real_
    v <- if (is.na(ratio)) (if (s[["false_alert_share"]] > 0) "rejected" else "cannot_tell") else three(ratio <= 0.5 && s[["detected"]] >= rl[["detected"]], ratio >= 1 || s[["detected"]] <= rl[["detected"]] - 2L)
    ea_write_verdict(h[[1L]], v, round(ratio, 3), sprintf("%s against the rule: false-alert share %.3f against %.3f (ratio %.3f); detected %d against %d", h[[2L]], s[["false_alert_share"]], rl[["false_alert_share"]], ratio, s[["detected"]], rl[["detected"]])) }
  det4 <- summ[!grepl("^rule", method)]; best <- det4[which.max(warned_2h_ahead)]
  ea_write_verdict("H5", three(best[["warned_2h_ahead"]] >= 2L, best[["warned_2h_ahead"]] == 0L), best[["warned_2h_ahead"]],
                   sprintf("most failures warned 2 h ahead by any detector: %d of %d (%s)", best[["warned_2h_ahead"]], best[["failures"]], best[["method"]]))
  cmp <- vapply(c("iforest", "autoencoder"), function(k) { s <- g(paste(k, "state")); b <- g(paste(k, "blind"))
    ge <- s[["detected"]] >= b[["detected"]] && s[["false_alert_days"]] <= b[["false_alert_days"]]; le <- s[["detected"]] <= b[["detected"]] && s[["false_alert_days"]] >= b[["false_alert_days"]]
    strict <- s[["detected"]] != b[["detected"]] || s[["false_alert_days"]] != b[["false_alert_days"]]
    if (ge && strict) "better" else if (le && strict) "worse" else "mixed or equal" }, "")
  ea_write_verdict("H6", three(all(cmp == "better"), all(cmp == "worse")), sum(cmp == "better"),
                   sprintf("with the state against without: isolation forest %s, autoencoder %s", cmp[["iforest"]], cmp[["autoencoder"]]))
  oil <- g("iforest state")[["oil_leaks_detected"]] + g("autoencoder state")[["oil_leaks_detected"]]
  ea_write_verdict("H7", three(oil == 4L, oil == 0L), oil, sprintf("oil leaks detected by the two detectors with the state: %d of 4 (isolation forest %d, autoencoder %d; rule %d of 2)",
                   oil, g("iforest state")[["oil_leaks_detected"]], g("autoencoder state")[["oil_leaks_detected"]], rl[["oil_leaks_detected"]]))
})
