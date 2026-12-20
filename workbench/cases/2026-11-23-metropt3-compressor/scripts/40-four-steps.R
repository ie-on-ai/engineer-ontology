# Reading one parameter in its context: the four steps, shown on the pressure in the air tank (TP3).
# DESCRIBED AFTER THE TESTS. Written on 2026-11-28, after the verdicts of scripts/10-tests.R and 85-hourly.R.
# It changes no rule, verdict or finding and writes only new files (out/four-steps-*.csv).
suppressPackageStartupMessages(library(data.table))
fx <- function(v) vapply(v, function(z) format(z, scientific = FALSE, trim = TRUE), "")   # plain decimals in the files, never 7.76e-06; one number at a time so none is padded
d <- mpt_load(); e <- mpt_events()
LOAD_A <- 5; OFF_A <- 1; GAP_S <- 60; DROP_N <- 1L; MIN_N <- 8L; MAX_DT <- 15     # cuts, written to out/four-steps-cuts.csv
x <- mpt_prepare(d, LOAD_A, OFF_A, GAP_S)
q <- function(v, p) as.numeric(quantile(v, p, na.rm = TRUE))

# ---- Step 1: the context that sets the parameter (the unit's state) and the stretches where it holds
runs <- x[, list(state = state[1L], readings = .N, seconds = t[.N] - t[1L]), by = run]
fwrite(runs[, list(stretches = .N, readings = sum(readings), share_of_readings = round(sum(readings) / nrow(x), 4),
                   median_seconds = as.numeric(median(seconds)), median_readings = as.numeric(median(readings)), longest_hours = round(max(seconds) / 3600, 2)), keyby = state],
       "out/four-steps-state-runs.csv")
# does the state mean what it says? Signals the state does not use (source definitions, UCI page): COMP, "active when there is
# no air intake", so COMP == 0 means the unit is taking in air; DV_eletric, the signal that controls the compressor outlet valve,
# "active when the compressor is functioning under load"; and the compressor's own outlet pressure
fwrite(x[, list(readings = .N, no_air_intake_signal_off_share = round(mean(COMP == 0), 3), outlet_valve_signal_on_share = round(mean(DV_eletric == 1), 3),
                outlet_pressure_median = round(median(TP2), 2)), keyby = state], "out/four-steps-state-check.csv")

# ---- Step 2: the steady part. Pressure is not flat while under load; the rate of rise is what holds steady.
fit <- mpt_stretch_fit(x, DROP_N, MIN_N)
st <- data.table(stretches_fitted = nrow(fit), over_10_minutes = sum(fit[["seconds"]] > 600),
                 slope_p25 = round(q(fit[["slope"]], .25), 4), slope_median = round(median(fit[["slope"]]), 4), slope_p75 = round(q(fit[["slope"]], .75), 4),
                 r2_undefined_flat = sum(is.na(fit[["r2"]])), r2_p25 = round(q(fit[["r2"]], .25), 3), r2_median = round(median(fit[["r2"]], na.rm = TRUE), 3),
                 share_r2_over_0.95 = round(mean(fit[["r2"]] > 0.95, na.rm = TRUE), 3),
                 pressure_start_median = round(median(fit[["p_start"]]), 2), pressure_end_median = round(median(fit[["p_end"]]), 2),
                 current_start_median = round(median(fit[["current_start"]]), 2), current_end_median = round(median(fit[["current_end"]]), 2),
                 seconds_median = median(fit[["seconds"]]))
fwrite(st, "out/four-steps-stretch-fit.csv")
off_fit <- { z <- x[state == "off" & k > DROP_N]; z[, m := .N, by = run]; z <- z[m >= MIN_N]
  z[, list(slope = cov(t, TP3) / var(t), r2 = if (var(TP3) > 0) cov(t, TP3)^2 / (var(t) * var(TP3)) else NA_real_, seconds = t[.N] - t[1L]), by = run] }
fwrite(data.table(stretches_fitted = nrow(off_fit), slope_median = round(median(off_fit[["slope"]]), 5), slope_p25 = round(q(off_fit[["slope"]], .25), 5),
                  slope_p75 = round(q(off_fit[["slope"]], .75), 5), r2_median = round(median(off_fit[["r2"]], na.rm = TRUE), 3)), "out/four-steps-off-fit.csv")

# ---- Step 3: ramps and switching, and how they were cut
# (a) the first readings after the unit goes under load, and the first readings after it comes off load
ld <- x[state == "under load" & n >= 10 & k <= 8, list(after = "going under load", reading = k, current = median(Motor_current), outlet_pressure = median(TP2),
                                                       oil_temperature = median(Oil_temperature), stretches = .N), keyby = k]
rn <- unique(x[, list(run, state, first = t[1L], n = .N, gap_before = is.na(dt[1L]) | dt[1L] > GAP_S), by = run][, list(run, state, n, gap_before)])
prev_load <- rn[["state"]][match(rn[["run"]] - 1L, rn[["run"]])] == "under load"
after_runs <- rn[prev_load & !gap_before & n >= 6, run]
ofl <- x[run %in% after_runs & k <= 6, list(after = "coming off load", reading = k, current = median(Motor_current), outlet_pressure = median(TP2),
                                            oil_temperature = median(Oil_temperature), stretches = .N), keyby = k]
fwrite(rbind(ld[, !"k"], ofl[, !"k"])[, `:=`(current = round(current, 3), outlet_pressure = round(outlet_pressure, 3), oil_temperature = round(oil_temperature, 3))],
       "out/four-steps-switch-ramp.csv")
# (b) what each cut removed
lp <- x[state == "under load"]
pairs_all <- lp[k >= 2L]; pairs_kept <- mpt_pairs(x, DROP_N, MAX_DT)
fwrite(data.table(
  item = c("readings in the file", "left out: not under load (off or running offloaded)", "left out: first reading of each load stretch",
           "kept readings under load after the first of each stretch", "under-load neighbour pairs after the first reading", "of those, left out: more than 15 s apart", "pairs kept for the rise rate",
           "load stretches", "load stretches long enough for a line (8 readings after the cut)", "load stretches too short for a line", "load stretches longer than 10 minutes"),
  value = c(nrow(x), sum(x[["state"]] != "under load"), uniqueN(lp[["run"]]), sum(lp[["k"]] > DROP_N), nrow(lp[k >= DROP_N + 2L]), nrow(lp[k >= DROP_N + 2L]) - nrow(pairs_kept), nrow(pairs_kept),
            uniqueN(lp[["run"]]), nrow(fit), uniqueN(lp[["run"]]) - nrow(fit), runs[state == "under load" & seconds > 600, .N])), "out/four-steps-readings-kept.csv")
fwrite(data.table(
  item = c("under-load threshold, motor current, A", "off threshold, motor current, A", "a hole in the record that ends a stretch, seconds",
           "first readings of a load stretch left out", "readings a stretch needs for its own line", "neighbours counted as consecutive when this close, seconds"),
  value = c(LOAD_A, OFF_A, GAP_S, DROP_N, MIN_N, MAX_DT),
  why = c("the case's own definition of under load (scripts/02-cycles.R); the current is about 0.04 A off, about 3.7 A offloaded and 5.6 A or more under load (out/four-steps-switch-ramp.csv)",
          "separates off from running offloaded; only used to describe the stretches", "the case's definition of a hole",
          "the first reading after a switch shows the unit still spinning up: its current and outlet pressure sit below the next readings (out/four-steps-switch-ramp.csv)",
          "a line through fewer points says little", "keeps pairs from straddling a missing reading")), "out/four-steps-cuts.csv")

# ---- the pictures' data: one ordinary day (the case's picture day), its context and its ramps
DAY <- as.IDate("2020-02-10")
t0 <- as.numeric(as.POSIXct("2020-02-10 12:00:00", tz = "UTC"))
ex <- x[t >= t0 & t < t0 + 5400]
CACHE <- file.path(ea_cache_root(), "2026-11-23-metropt3-compressor"); dir.create(CACHE, recursive = TRUE, showWarnings = FALSE)
# raw readings (figure series), so they go to the cache, not out/
fwrite(ex[, list(seconds = t - t0, motor_current = round(Motor_current, 3), tp3 = round(TP3, 3), state)], file.path(CACHE, "four-steps-context-excerpt.csv"))
one <- x[day == DAY & state == "under load" & k > DROP_N]; one[, m := .N, by = run]; one <- one[m >= MIN_N]
one[, stretch := .GRP, by = run]
# raw readings (figure series), so they go to the cache, not out/
fwrite(one[, list(stretch, seconds_since_first_kept = round(t - min(t)), tp3 = round(TP3, 3)), by = run][, !"run"], file.path(CACHE, "four-steps-one-day-stretches.csv"))

# ---- Step 4: the anomaly, in the pressure's rate of rise while under load
p <- mpt_pairs(x, DROP_N, MAX_DT)
day <- p[, list(pairs = .N, rise_rate = mpt_rate(.SD)), keyby = day]
w <- fread("out/h3-watch-by-day.csv"); w[, day := as.IDate(day)]
day <- merge(day, w[, list(day, usable, quiet, under_load_share)], by = "day", all.x = TRUE)
e[, first_day := as.IDate(start)]; e[, last_day := as.IDate(end)]; e[, maint_day := as.IDate(maintenance_as_read)]
day[, in_reported_window := FALSE]
for (i in seq_len(nrow(e))) day[day >= e[["first_day"]][[i]] & day <= e[["last_day"]][[i]], in_reported_window := TRUE]
fwrite(day[, list(day = format(day), pairs, rise_rate = fx(signif(rise_rate, 4)), usable, quiet, in_reported_window)], "out/four-steps-rise-rate-by-day.csv")
dayall <- fread("out/days.csv"); dayall[, day := as.IDate(day)]
excl <- function(i) { if (i == 1L) return(as.IDate(character()))
  as.IDate(unlist(lapply(seq_len(i - 1L), function(k) c(seq(e[["first_day"]][[k]], e[["last_day"]][[k]], by = 1L), if (!is.na(e[["maint_day"]][[k]])) e[["maint_day"]][[k]] + 0:2)))) }
by_f <- rbindlist(lapply(seq_len(nrow(e)), function(i) {
  s0 <- as.numeric(e[["start"]][[i]]); s1 <- as.numeric(e[["end"]][[i]]); z <- p[t >= s0 & t <= s1]
  b <- mpt_baseline_days(e[["first_day"]][[i]], dayall[["day"]], dayall[["usable"]], excl(i))
  data.table(failure = e[["failure"]][[i]], window_hours = round((s1 - s0) / 3600, 1), pairs_in_window = nrow(z), window_rate = fx(signif(mpt_rate(z), 3)),
             baseline_days = length(b), baseline_median_rate = fx(signif(median(day[day %in% b, rise_rate]), 3)),
             current_under_load_in_window = round(median(x[state == "under load" & t >= s0 & t <= s1, Motor_current]), 2),
             current_under_load_everywhere = round(median(x[state == "under load", Motor_current]), 2))
}))
by_f[, window_over_baseline := fx(signif(as.numeric(window_rate) / as.numeric(baseline_median_rate), 2))]
fwrite(by_f, "out/four-steps-rise-rate-by-failure.csv")
ord <- day[quiet == TRUE & !is.na(rise_rate)]
hi <- fread("out/days-under-load-40pct-or-more.csv"); hi <- hi[reported_window == FALSE]; hi[, day := as.IDate(day)]
fwrite(data.table(item = c("quiet days judged", "median daily rise rate on quiet days, bar per second", "25th percentile", "75th percentile",
                           "quiet days with a rise rate under 0.005 bar per second", "of those, days among the eight high days with no report"),
                  value = c(nrow(ord), signif(median(ord[["rise_rate"]]), 3), signif(q(ord[["rise_rate"]], .25), 3), signif(q(ord[["rise_rate"]], .75), 3),
                            sum(ord[["rise_rate"]] < 0.005), sum(ord[["rise_rate"]] < 0.005 & ord[["day"]] %in% hi[["day"]]))),
       "out/four-steps-ordinary-days.csv")
before <- rbindlist(lapply(seq_len(nrow(e)), function(i) day[day >= e[["first_day"]][[i]] - 4L & day <= e[["first_day"]][[i]],
  list(failure = e[["failure"]][[i]], days_before_first_day = as.integer(e[["first_day"]][[i]] - day), day = format(day), rise_rate = fx(signif(rise_rate, 3)), usable)]))
fwrite(before, "out/four-steps-days-before.csv")
fwrite(merge(hi[, list(day, under_load_share)], day[, list(day, rise_rate = fx(signif(rise_rate, 3)))], by = "day")[, day := format(day)], "out/four-steps-eight-days.csv")
# an instance for the picture: three hours on the ordinary day against three hours inside the third reported leak
t1 <- as.numeric(as.POSIXct("2020-06-06 12:00:00", tz = "UTC"))
inst <- rbind(x[t >= t0 & t < t0 + 10800, list(which = "an ordinary day", hours = (t - t0) / 3600, tp3 = TP3, state)],
              x[t >= t1 & t < t1 + 10800, list(which = "inside a reported leak", hours = (t - t1) / 3600, tp3 = TP3, state)])
# raw readings (figure series), so they go to the cache, not out/
fwrite(inst[, list(hours = round(hours, 4), tp3 = round(tp3, 3), which, state)], file.path(CACHE, "four-steps-instance.csv"))
# the numbers the text quotes about the picture, as a summary
fwrite(inst[, list(readings = .N, tp3_median = round(median(tp3), 2), tp3_lowest = round(min(tp3), 2), tp3_highest = round(max(tp3), 2)), keyby = which], "out/four-steps-instance-summary.csv")
message("four steps written")
