# H4: an hourly watch on the under-load share would have warned in the 24 hours before the reported
# start, without many false alerts. Rule fixed on 2026-11-23 in checkpoint.md section 8, before any
# hourly value was computed, and amended the same day (still before any hourly value) after a unit
# test showed the first wording collapses.
#
# Hour: a clock hour. Usable hour: at least 30 minutes of record.
# Hourly under-load share: share of the hour's recorded time with motor current of 5 A or more.
# Baseline of an hour: the usable hours in the 168 hours before it, leaving out hours inside a
#   sustained alert; at least 72 of them, else the hour is not judged.
# Alerting hour: share above the baseline's median + 3 x max(MAD, 0.01).
# Sustained alert: two usable hours in a row both alerting, dated at its first hour.
# Warned: a sustained alert begins in the 24 hours before the reported start, both hours ending before it.
# Quiet day: a usable day more than 7 days from any reported window or maintenance date. The eight
#   high days with no report stay in.
# False-alert share: quiet days on which a sustained alert begins / quiet days with at least 12 judged hours.
# supported if warned for at least 3 of 4 failures and the false-alert share is at most 5%;
# rejected if warned for at most 1 of 4, or the false-alert share is above 20%; otherwise cannot_tell.
suppressPackageStartupMessages(library(data.table))
d <- mpt_load(); e <- mpt_events()
x <- d[, list(dt = c(pmin(diff(t), 60), 10), load = Motor_current >= 5, hour = as.integer(floor(t / 3600)))]
hr <- x[, list(recorded_s = sum(dt), share = sum(dt[load]) / sum(dt)), keyby = hour]
hr[, usable := recorded_s >= 1800]
w <- mpt_watch_hourly(hr[["hour"]], hr[["share"]], hr[["usable"]])
w[, time := as.POSIXct(hour * 3600, origin = "1970-01-01", tz = "UTC")]; w[, day := as.IDate(time)]
fwrite(w[, list(hour_start = format(time), share = round(value, 4), usable, baseline_hours, threshold = round(threshold, 4), alert, sustained_start, in_sustained)],
       "out/h4-hours.csv")
fwrite(data.table(hours = nrow(w), usable_hours = sum(w[["usable"]]), judged_hours = sum(!is.na(w[["alert"]])), alerting_hours = sum(w[["alert"]] %in% TRUE),
                  sustained_alerts = sum(w[["sustained_start"]]), median_share = round(median(w[usable == TRUE, value]), 4),
                  median_threshold = round(median(w[["threshold"]], na.rm = TRUE), 4)), "out/h4-hours-summary.csv")
s0 <- as.numeric(e[["start"]]); s1 <- as.numeric(e[["end"]])
ss <- w[sustained_start == TRUE]
by_f <- rbindlist(lapply(seq_len(nrow(e)), function(i) {
  pre <- ss[hour * 3600 >= s0[[i]] - 24 * 3600 & (hour + 2L) * 3600 <= s0[[i]]]
  inw <- ss[(hour + 1L) * 3600 > s0[[i]] & hour * 3600 <= s1[[i]]]
  jud <- w[hour * 3600 >= s0[[i]] - 24 * 3600 & (hour + 1L) * 3600 <= s0[[i]]]
  data.table(failure = e[["failure"]][[i]], start = format(e[["start"]][[i]]), judged_hours_in_the_24_before = sum(!is.na(jud[["alert"]])),
             alerting_hours_in_the_24_before = sum(jud[["alert"]] %in% TRUE), warned = nrow(pre) > 0L,
             earliest_sustained_hours_before = if (nrow(pre)) round((s0[[i]] - min(pre[["hour"]]) * 3600) / 3600, 1) else NA_real_,
             first_sustained_touching_window_relative_to_start_h = if (nrow(inw)) round((min(inw[["hour"]]) * 3600 - s0[[i]]) / 3600, 1) else NA_real_)
}))
# description: every sustained alert that begins from 24 hours before the reported start to its end,
# with its start relative to the reported start (negative = before). A sustained alert that begins less
# than two hours before the start is not "warned" by the rule, since its second hour ends after the start.
around <- rbindlist(lapply(seq_len(nrow(e)), function(i) {
  a <- ss[hour * 3600 >= s0[[i]] - 24 * 3600 & hour * 3600 <= s1[[i]]]
  if (!nrow(a)) return(NULL)
  a[, list(failure = e[["failure"]][[i]], sustained_alert_begins = format(time), hours_relative_to_reported_start = round((hour * 3600 - s0[[i]]) / 3600, 1),
           share_in_that_hour = round(value, 3))] }))
fwrite(around, "out/h4-sustained-alerts-around-failures.csv")
by_f[, earliest_sustained_relative_to_start_h := vapply(failure, function(f) { v <- around[failure == f, hours_relative_to_reported_start]; if (length(v)) min(v) else NA_real_ }, numeric(1))]
fwrite(by_f, "out/h4-by-failure.csv")
day <- fread("out/days.csv"); day[, day := as.IDate(day)]
near <- as.IDate(unlist(lapply(seq_len(nrow(e)), function(i) c(seq(as.IDate(e[["start"]][[i]]) - 7L, as.IDate(e[["end"]][[i]]) + 7L, by = 1L),
                                                                if (!is.na(e[["maintenance_as_read"]][[i]])) as.IDate(e[["maintenance_as_read"]][[i]]) + (-7:7)))))
qd <- merge(day[usable == TRUE & !(day %in% near), list(day)], w[, list(judged = sum(!is.na(alert)), sustained = sum(sustained_start)), keyby = day], by = "day")
qd <- qd[judged >= 12L]
high <- as.IDate(fread("out/days-under-load-40pct-or-more.csv")[reported_window == FALSE, day])
fa <- mean(qd[["sustained"]] > 0); nw <- sum(by_f[["warned"]])
fwrite(data.table(quiet_days_judged = nrow(qd), quiet_days_with_a_sustained_alert = sum(qd[["sustained"]] > 0), false_alert_share = round(fa, 4),
                  failures_warned = nw, failures = nrow(e),
                  quiet_days_without_the_8_high_days = nrow(qd[!(day %in% high)]),
                  with_a_sustained_alert_without_them = sum(qd[!(day %in% high), sustained] > 0),
                  share_without_them = round(mean(qd[!(day %in% high), sustained] > 0), 4)), "out/h4-summary.csv")
fwrite(qd[sustained > 0, list(day = format(day), sustained_alerts = sustained, one_of_the_8_high_days = day %in% high)], "out/h4-quiet-days-with-alerts.csv")
ea_write_verdict("H4", if (nw >= 3L && fa <= 0.05) "supported" else if (nw <= 1L || fa > 0.20) "rejected" else "cannot_tell", nw, sprintf(
  "the hourly watch gives a sustained alert in the 24 hours before %d of %d failures; a sustained alert begins on %d of %d quiet days (%.1f%%). %s", nw, nrow(e),
  sum(qd[["sustained"]] > 0), nrow(qd), 100 * fa, paste(by_f[, sprintf("failure %d: %s%s", failure, ifelse(warned, "warned", "not warned"),
    ifelse(is.na(earliest_sustained_relative_to_start_h), "", sprintf(", earliest sustained alert begins %.1f h relative to the reported start", earliest_sustained_relative_to_start_h)))], collapse = "; ")))
# Read after the test: under a looser reading of "warned" (a sustained alert that begins any time in the
# 24 hours before the start, even if its second hour ends after it), more failures would count; the
# verdict does not change, because the false-alert share alone is above the rejection line.
loose <- vapply(seq_len(nrow(e)), function(i) any(ss[["hour"]] * 3600 >= s0[[i]] - 24 * 3600 & ss[["hour"]] * 3600 < s0[[i]]), logical(1))
fwrite(data.table(warned_strict = nw, warned_if_begun_before_the_start = sum(loose), failures = nrow(e), false_alert_share = round(fa, 4),
                  rejection_line_for_false_alerts = 0.20), "out/h4-looser-reading.csv")
