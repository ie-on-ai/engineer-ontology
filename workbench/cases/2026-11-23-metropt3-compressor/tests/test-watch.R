# The daily watch: a usable day alerts when its value is above the median + 3 MAD of the previous
# 14 USABLE days. A day without 14 previous usable days cannot be judged (NA), and an unusable day
# neither alerts nor counts as one of the 14.
suppressPackageStartupMessages(library(data.table))
for (f in list.files("R", full.names = TRUE)) source(f)
source("cases/2026-11-23-metropt3-compressor/scripts/04-helpers.R")
d0 <- as.IDate("2020-03-01")
x <- data.table(day = d0 + 0:17, usable = TRUE, value = c(rep(c(0.10, 0.12), 7), 0.11, 0.30, 0.11, 0.11))
x[3, usable := FALSE]                       # one unusable day early on
a <- mpt_watch(x[["day"]], x[["value"]], x[["usable"]])
#  days 1-14 (index) cannot be judged: fewer than 14 previous usable days. Index 15 has only 13 (one was unusable).
stopifnot(all(is.na(a[["alert"]][1:15])), identical(a[["alert"]][16:18], c(TRUE, FALSE, FALSE)),
          is.na(a[["alert"]][[3]]), a[["previous_usable"]][[16]] == 14L)
# the threshold on index 16 comes from the 14 usable days before it: values 0.10/0.12 alternating plus 0.11
stopifnot(a[["threshold"]][[16]] > 0.11, a[["threshold"]][[16]] < 0.30)
# baseline days: from 16 to 3 days before the first day, usable only, leaving out excluded days
b <- mpt_baseline_days(first_day = d0 + 17, days = x[["day"]], usable = x[["usable"]], exclude = d0 + c(5, 6))
stopifnot(identical(b, setdiff(d0 + 1:14, c(d0 + 2, d0 + 5, d0 + 6)) |> as.IDate()))
# The hourly watch: an hour alerts when its value is above median + 3 x max(MAD, 0.01) of the usable
# hours among the `lookback` hours before it that were not part of a sustained alert; it is judged only
# with at least `min_n` such hours. A sustained alert is two usable hours in a row both alerting.
h <- 0:29
v <- c(rep(c(0.10, 0.12), 10), 0.50, 0.55, 0.11, 0.60, 0.11, 0.11, 0.11, 0.11, 0.11, 0.11)
u <- rep(TRUE, 30); u[25] <- FALSE
a <- mpt_watch_hourly(h, v, u, lookback = 20, min_n = 10)
#  index 1-10: fewer than 10 earlier hours -> not judged. Ordinary hours (0.10 / 0.12) never alert.
#  Index 21, 22 (0.50, 0.55) alert and form a sustained alert starting at 21; they leave later baselines.
#  Index 23 (0.11) does not alert. Index 24 (0.60) alerts alone: index 25 is unusable, so it is not sustained.
stopifnot(all(is.na(a[["alert"]][1:10])), !any(a[["alert"]][11:20]), identical(a[["alert"]][21:24], c(TRUE, TRUE, FALSE, TRUE)),
          is.na(a[["alert"]][[25]]), identical(which(a[["sustained_start"]]), 21L), a[["threshold"]][[23]] < 0.2,
          identical(which(a[["in_sustained"]]), 21:22))
# three alerting hours in a row are ONE sustained alert, not two
a3 <- mpt_watch_hourly(0:23, c(rep(c(0.10, 0.12), 10), 0.5, 0.5, 0.5, 0.11), rep(TRUE, 24), lookback = 20, min_n = 10)
stopifnot(identical(which(a3[["sustained_start"]]), 21L), identical(which(a3[["in_sustained"]]), 21:23))
# hours with a gap in the hour index are not "in a row"
a2 <- mpt_watch_hourly(c(0:19, 20, 22), c(rep(c(0.10, 0.12), 10), 0.5, 0.5), rep(TRUE, 22), lookback = 20, min_n = 10)
stopifnot(identical(a2[["alert"]][21:22], c(TRUE, TRUE)), !any(a2[["sustained_start"]]))
# a constant baseline (MAD 0) does not make every slightly higher hour alert: the spread has a floor
a4 <- mpt_watch_hourly(0:21, c(rep(0.10, 20), 0.12, 0.14), rep(TRUE, 22), lookback = 20, min_n = 10)
stopifnot(identical(a4[["alert"]][21:22], c(FALSE, TRUE)))
