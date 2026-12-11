# Helpers for the MetroPT-3 tests. Functions only.
suppressPackageStartupMessages(library(data.table))

# The daily watch. For each usable day: threshold = median + 3 MAD (R's default MAD) of the value on
# the 14 most recent usable days before it; alert = value above the threshold. NA when the day is not
# usable or has fewer than 14 usable days before it.
mpt_watch <- function(day, value, usable) {
  o <- order(day); n <- length(day)
  out <- data.table(day = day[o], value = value[o], usable = usable[o], previous_usable = NA_integer_, threshold = NA_real_, alert = NA)
  for (i in seq_len(n)) {
    prev <- which(out[["usable"]][seq_len(i - 1L)])
    out[i, previous_usable := length(prev)]
    if (!out[["usable"]][[i]] || length(prev) < 14L) next
    v <- out[["value"]][tail(prev, 14L)]
    th <- median(v) + 3 * mad(v)
    out[i, `:=`(threshold = th, alert = value > th)]
  }
  out[]
}

# Baseline days of a failure: usable days from 16 to 3 days before its first day, without excluded days.
mpt_baseline_days <- function(first_day, days, usable, exclude = as.IDate(character())) {
  d <- days[usable & days >= first_day - 16L & days <= first_day - 3L]
  as.IDate(setdiff(d, exclude))
}

# The hourly watch. hour = an integer hour index (hours since some origin), value, usable.
# threshold = median + 3 x max(MAD, 0.01) of the usable hours among the `lookback` hours before,
# leaving out hours that were part of a sustained alert; needs at least `min_n` of them.
# A sustained alert = two usable hours in a row (index and index + 1) both alerting; sustained_start
# marks its first hour. Single alerting hours stay in the baseline: leaving every alerting hour out
# makes the baseline shrink until ordinary hours alert.
mpt_watch_hourly <- function(hour, value, usable, lookback = 168L, min_n = 72L, mad_floor = 0.01) {
  o <- order(hour); hour <- hour[o]; value <- value[o]; usable <- usable[o]; n <- length(hour)
  alert <- rep(NA, n); th <- rep(NA_real_, n); nb <- rep(NA_integer_, n); in_sust <- rep(FALSE, n); start <- rep(FALSE, n)
  for (i in seq_len(n)) {
    if (!usable[[i]]) next
    j <- which(hour < hour[[i]] & hour >= hour[[i]] - lookback & usable & !in_sust)
    nb[[i]] <- length(j)
    if (length(j) < min_n) next
    th[[i]] <- median(value[j]) + 3 * max(mad(value[j]), mad_floor)
    alert[[i]] <- value[[i]] > th[[i]]
    if (isTRUE(alert[[i]]) && i > 1L && hour[[i - 1L]] == hour[[i]] - 1L && isTRUE(alert[[i - 1L]])) {
      if (!in_sust[[i - 1L]]) start[[i - 1L]] <- TRUE
      in_sust[c(i - 1L, i)] <- TRUE
    }
  }
  data.table(hour = hour, value = value, usable = usable, baseline_hours = nb, threshold = th, alert = alert, sustained_start = start, in_sustained = in_sust)
}
