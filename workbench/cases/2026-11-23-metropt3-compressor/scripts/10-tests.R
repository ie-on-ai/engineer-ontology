# H1, H2, H3. Rules agreed with the author on 2026-11-23 (checkpoint.md sections 4 and 7), fixed before any
# failure window was looked at. Seen beforehand: the overall census, the cycle table, one 45-minute
# window in February, and the under-load share per month.
#
# Usable day: at least 12 hours of record.
# Window days of a failure: the usable days that overlap its reported window.
# Baseline days: the usable days from 16 to 3 days before the window's first day, leaving out days
#   inside an earlier failure's window or within 2 days after its maintenance.
# Quiet days: usable days more than 7 days from any failure window or maintenance date.
# A failure with no usable window day or fewer than 5 baseline days is not judged; with fewer than 3
#   judged failures the verdict is cannot_tell.
#
# H1  judged failures where the median under-load share on the window days is at least 1.5 times the
#     baseline median. supported if at least 3 of 4; rejected if at most 1 of 4; otherwise cannot_tell.
# H2  judged failures where the median of the daily median rest time on the window days is at most two
#     thirds of the baseline median. supported if at least 3 of 4; rejected if at most 1; otherwise cannot_tell.
# H3  the alert: a day's under-load share above the median + 3 MAD of the previous 14 usable days.
#     Warned = the alert fires on at least one of the 3 days before the window's first day.
#     False-alert share = alerting quiet days / quiet days that can be judged.
#     supported if warned for at least 3 of 4 failures AND the false-alert share is at most 5%;
#     rejected if warned for at most 1 of 4, or the false-alert share is above 20%; otherwise cannot_tell.
suppressPackageStartupMessages(library(data.table))
day <- fread("out/days.csv"); day[, day := as.IDate(day)]
e <- mpt_events(); e[, first_day := as.IDate(start)]; e[, last_day := as.IDate(end)]; e[, maint_day := as.IDate(maintenance_as_read)]
win_days <- function(i) day[usable == TRUE & day >= e[["first_day"]][[i]] & day <= e[["last_day"]][[i]], day]
excl <- function(i) { if (i == 1L) return(as.IDate(character()))
  as.IDate(unlist(lapply(seq_len(i - 1L), function(k) c(seq(e[["first_day"]][[k]], e[["last_day"]][[k]], by = 1L),
    if (!is.na(e[["maint_day"]][[k]])) e[["maint_day"]][[k]] + 0:2)))) }
per <- rbindlist(lapply(seq_len(nrow(e)), function(i) {
  w <- win_days(i); b <- mpt_baseline_days(e[["first_day"]][[i]], day[["day"]], day[["usable"]], excl(i))
  dw <- day[day %in% w]; db <- day[day %in% b]
  data.table(failure = e[["failure"]][[i]], window_days = length(w), baseline_days = length(b), judged = length(w) >= 1L && length(b) >= 5L,
             share_window = median(dw[["under_load_share"]]), share_baseline = median(db[["under_load_share"]]),
             rest_window = median(dw[["rest_s_median"]], na.rm = TRUE), rest_baseline = median(db[["rest_s_median"]], na.rm = TRUE))
}))
per[, share_ratio := round(share_window / share_baseline, 2)]; per[, rest_ratio := round(rest_window / rest_baseline, 2)]
per[, h1 := judged & share_ratio >= 1.5]; per[, h2 := judged & rest_ratio <= 2 / 3]
fwrite(per, "out/h1-h2-by-failure.csv")
nj <- sum(per[["judged"]])
v12 <- function(n) if (nj < 3L) "cannot_tell" else if (n >= 3L) "supported" else if (n <= 1L) "rejected" else "cannot_tell"
ea_write_verdict("H1", v12(sum(per[["h1"]])), sum(per[["h1"]]), sprintf("%d of %d judged failures have an under-load share of at least 1.5 times baseline. %s",
  sum(per[["h1"]]), nj, paste(per[, sprintf("failure %d: %.3f against %.3f (%.2f times)", failure, share_window, share_baseline, share_ratio)], collapse = "; ")))
ea_write_verdict("H2", v12(sum(per[["h2"]])), sum(per[["h2"]]), sprintf("%d of %d judged failures have a rest time of at most two thirds of baseline. %s",
  sum(per[["h2"]]), nj, paste(per[, sprintf("failure %d: %.0f s against %.0f s (%.2f times)", failure, rest_window, rest_baseline, rest_ratio)], collapse = "; ")))

# ---- H3
w <- mpt_watch(day[["day"]], day[["under_load_share"]], day[["usable"]])
near <- as.IDate(unlist(lapply(seq_len(nrow(e)), function(i) c(seq(e[["first_day"]][[i]] - 7L, e[["last_day"]][[i]] + 7L, by = 1L),
                                                                if (!is.na(e[["maint_day"]][[i]])) e[["maint_day"]][[i]] + (-7:7)))))
w[, quiet := usable & !(day %in% near)]
fwrite(w[, list(day = format(day), under_load_share = value, usable, previous_usable, threshold = round(threshold, 4), alert, quiet)], "out/h3-watch-by-day.csv")
warn <- rbindlist(lapply(seq_len(nrow(e)), function(i) {
  f <- e[["first_day"]][[i]]; pre <- w[day >= f - 3L & day <= f - 1L]; back <- w[day >= f - 14L & day <= f - 1L & alert %in% TRUE]
  data.table(failure = e[["failure"]][[i]], first_day = format(f), judgeable_days_in_the_3_before = sum(!is.na(pre[["alert"]])),
             warned = any(pre[["alert"]] %in% TRUE), alerts_in_the_14_days_before = nrow(back),
             earliest_alert_days_ahead = if (nrow(back)) as.integer(f - min(back[["day"]])) else NA_integer_,
             alert_on_first_day = isTRUE(w[day == f, alert]))
}))
fwrite(warn, "out/h3-warnings.csv")
qd <- w[quiet == TRUE & !is.na(alert)]; fa <- mean(qd[["alert"]]); nw <- sum(warn[["warned"]])
fwrite(data.table(quiet_days_judged = nrow(qd), alerting_quiet_days = sum(qd[["alert"]]), false_alert_share = round(fa, 4), failures_warned = nw,
                  failures = nrow(e), all_days_judged = sum(!is.na(w[["alert"]])), all_alert_days = sum(w[["alert"]] %in% TRUE)), "out/h3-summary.csv")
ea_write_verdict("H3", if (nw >= 3L && fa <= 0.05) "supported" else if (nw <= 1L || fa > 0.20) "rejected" else "cannot_tell", nw, sprintf(
  "the watch fires in the 3 days before %d of %d failures; on quiet days it fires on %d of %d (%.1f%%). %s", nw, nrow(e), sum(qd[["alert"]]), nrow(qd), 100 * fa,
  paste(warn[, sprintf("failure %d: %s", failure, ifelse(warned, "warned", "not warned"))], collapse = "; ")))
# out/h3-warnings.csv also lists alert days in the 14 days before each failure. They are not warnings:
# read after the tests, they fall on or just after high days that have no report (out/days-under-load-40pct-or-more.csv).
