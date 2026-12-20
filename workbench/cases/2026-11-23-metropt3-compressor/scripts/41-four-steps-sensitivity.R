# Do the cuts decide the answer? DESCRIBED AFTER THE TESTS (2026-11-28). No rule, verdict or finding is changed.
# One cut is moved at a time; the others stay at the values of scripts/40-four-steps.R:
#   under-load threshold 5 A, first reading left out 1, 8 readings for a line, neighbours within 15 s.
# Measures: the median slope of the per-stretch lines, how many stretches are fitted, the pooled rise rate in each
# of the four reported windows, the median daily rate on quiet days, and the largest window rate over that median.
suppressPackageStartupMessages(library(data.table))
fx <- function(v) vapply(v, function(z) format(z, scientific = FALSE, trim = TRUE), "")   # plain decimals in the files, never 7.76e-06; one number at a time so none is padded
d <- mpt_load(); e <- mpt_events()
w <- fread("out/h3-watch-by-day.csv"); w[, day := as.IDate(day)]; quiet_days <- w[quiet == TRUE, day]
one <- function(label, value, load_a = 5, drop_n = 1L, min_n = 8L, max_dt = 15) {
  x <- mpt_prepare(d, load_a, 1, 60)
  fit <- mpt_stretch_fit(x, drop_n, min_n); p <- mpt_pairs(x, drop_n, max_dt)
  day <- p[, list(rate = mpt_rate(.SD)), keyby = day]
  ord <- median(day[day %in% quiet_days, rate], na.rm = TRUE)
  wr <- vapply(seq_len(nrow(e)), function(i) mpt_rate(p[t >= as.numeric(e[["start"]][[i]]) & t <= as.numeric(e[["end"]][[i]])]), numeric(1))
  data.table(moved = label, value = value, stretches_fitted = nrow(fit), median_slope = round(median(fit[["slope"]]), 4), ordinary_daily_median = round(ord, 4),
             window_rate_1 = fx(signif(wr[[1L]], 3)), window_rate_2 = fx(signif(wr[[2L]], 3)), window_rate_3 = fx(signif(wr[[3L]], 3)), window_rate_4 = fx(signif(wr[[4L]], 3)),
             largest_window_over_ordinary = signif(max(wr) / ord, 2))
}
res <- rbindlist(c(
  list(one("none (as used)", 0)),
  lapply(c(4.5, 5.5), function(a) one("under-load threshold, A", a, load_a = a)),
  lapply(c(0L, 2L, 3L), function(k) one("first readings left out", k, drop_n = k)),
  lapply(c(4L, 12L, 16L), function(m) one("readings a stretch needs for a line", m, min_n = m)),
  lapply(c(11, 30), function(m) one("neighbours counted when within, seconds", m, max_dt = m))))
# the unmoved row against the main script's own files
b <- res[1L]; bf <- fread("out/four-steps-rise-rate-by-failure.csv"); sf <- fread("out/four-steps-stretch-fit.csv")
stopifnot(identical(signif(as.numeric(c(b[["window_rate_1"]], b[["window_rate_2"]], b[["window_rate_3"]], b[["window_rate_4"]])), 3), signif(as.numeric(bf[["window_rate"]]), 3)),
          b[["stretches_fitted"]] == sf[["stretches_fitted"]], b[["median_slope"]] == sf[["slope_median"]])
fwrite(res, "out/four-steps-sensitivity.csv")
