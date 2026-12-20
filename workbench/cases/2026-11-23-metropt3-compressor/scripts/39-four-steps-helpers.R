# Helpers for the four-steps section (described after the tests, 2026-11-28). Functions only.
suppressPackageStartupMessages(library(data.table))

# One table of the readings with the state, the stretch each reading belongs to, and its place in it.
# State by motor current: off below off_a, under load from load_a, running offloaded between.
# A stretch ends where the state changes or where the record has a hole of more than gap_s seconds.
mpt_prepare <- function(d, load_a = 5, off_a = 1, gap_s = 60) {
  x <- d[, list(t, day = as.IDate(timestamp), TP2, TP3, Oil_temperature, Motor_current, DV_eletric, COMP)]
  x[, state := fifelse(Motor_current < off_a, "off", fifelse(Motor_current < load_a, "running offloaded", "under load"))]
  x[, dt := c(NA_real_, diff(t))]
  x[, run := cumsum(is.na(dt) | dt > gap_s | c(TRUE, state[-1L] != state[-.N]))]
  x[, k := seq_len(.N), by = run]
  x[, n := .N, by = run]
  x[, dP := c(NA_real_, diff(TP3))]
  x[]
}

# Pairs of neighbouring readings, both under load, both after the first drop_n readings of their stretch,
# at most max_dt seconds apart. The pooled rise rate of a set of pairs = pressure gained / seconds.
mpt_pairs <- function(x, drop_n = 1L, max_dt = 15) x[state == "under load" & k >= drop_n + 2L & dt <= max_dt]
mpt_rate <- function(p) if (nrow(p)) sum(p[["dP"]]) / sum(p[["dt"]]) else NA_real_

# Straight-line fit of pressure on time in each under-load stretch, after the first drop_n readings,
# for stretches with at least min_n readings left. r2 is NA where the pressure did not change at all (a flat line).
mpt_stretch_fit <- function(x, drop_n = 1L, min_n = 8L) {
  z <- x[state == "under load" & k > drop_n]
  z[, m := .N, by = run]
  z <- z[m >= min_n]
  z[, list(first_t = t[1L], readings = .N, seconds = t[.N] - t[1L], slope = cov(t, TP3) / var(t), r2 = if (var(TP3) > 0) cov(t, TP3)^2 / (var(t) * var(TP3)) else NA_real_,
           current_start = Motor_current[1L], current_end = Motor_current[.N], p_start = TP3[1L], p_end = TP3[.N]), by = run]
}
