# Hourly inputs for the detectors (functions only; nothing is read when this file is sourced).
#
# Hour: a clock hour; usable: at least 30 minutes of record (as the 2020 case's hourly watch, H4). Each reading
# stands for the time to the next one, at most 60 s (the last for 10 s). 2022's 1 Hz record is first thinned
# to the 2020 file's grain: the first reading of every 10-second step.
# State of a reading, from the motor current (the 2020 case's census): off under 1 A, running without load from
# 1 to 5 A, under load at 5 A or more.
#
# With the state (inputs "state"), each signal read in its context, phase by phase (the four steps of the
# 2020 case and rule a-ramp-has-a-steady-rate):
#   activation: the state, from the motor current; a switch into load starts a load stretch;
#   ramp-up: the first reading of each load stretch (the motor spinning up), set apart;
#   steady under load: the rest of the load stretch; the tank pressure's rise rate (a straight line from the
#     first to the last steady reading) and the mean of each analogue signal;
#   ramp-down: the stretch running without load right after a load (the run-on), set apart; its length and the
#     tank pressure at the end of the load;
#   steady at rest: off stretches after their first reading; the rate at which the tank pressure falls (air used
#     by the train, and any leak).
# Inputs per hour: the share of time in each state; load starts; the median rise rate and fall rate; the steady
# means under load; the current and tank pressure at the start of load; the median run-on length and the tank
# pressure at the end of load; the oil temperature at rest; each digital signal's share of time on. A stretch
# is dated at the hour it starts in.
# Without the state (inputs "blind"): each of the 15 signals' mean and standard deviation over the hour.
# The first version of the inputs with the state ("state_means") is kept for the rehearsal's record only.
MP_ANALOGUE <- c("TP2", "TP3", "H1", "DV_pressure", "Reservoirs", "Oil_temperature", "Motor_current")
MP_DIGITAL <- setdiff(MP_SIGNALS, MP_ANALOGUE)

mp_thin10 <- function(x) {
  x <- x[order(t)]
  x[, bin := floor(t / 10)]
  x[x[, .I[1L], by = bin][["V1"]]][, bin := NULL][]
}
mp_hourly <- function(x) {
  x <- copy(x)[order(t)]
  x[, `:=`(dt = c(pmin(diff(t), 60), 10), hour = as.integer(floor(t / 3600)))]
  x[, state := fifelse(Motor_current >= 5, "load", fifelse(Motor_current >= 1, "unloaded", "off"))]
  x[, stretch := rleid(state)]
  x[, `:=`(k = seq_len(.N), n = .N), by = stretch]
  st <- x[, list(state = state[[1L]], hour = hour[[1L]], t0 = t[[1L]], t1 = t[[.N]]), by = stretch]
  st[, after_load := shift(state) == "load"]
  x[st, after_load := i.after_load, on = "stretch"]
  x[, phase := fifelse(state == "load", fifelse(k == 1L, "ramp_up", "load_steady"),
                fifelse(state == "unloaded", fifelse(after_load %in% TRUE, "ramp_down", "unloaded_other"), fifelse(k == 1L, "off_first", "off_steady")))]
  wm <- function(v, w) if (length(v) && sum(w) > 0) sum(v * w) / sum(w) else NA_real_
  # per stretch, dated at the hour it starts: rise rate, fall rate, start and peak pressure, run-on length
  rise <- x[phase == "load_steady", if (.N >= 3L) list(hour = hour[[1L]], rate = (TP3[[.N]] - TP3[[1L]]) / (t[[.N]] - t[[1L]]), peak = TP3[[.N]]), by = stretch][is.finite(rate)]
  fall <- x[phase == "off_steady", if (.N >= 8L) list(hour = hour[[1L]], rate = (TP3[[.N]] - TP3[[1L]]) / (t[[.N]] - t[[1L]])), by = stretch][is.finite(rate)]
  up <- x[phase == "ramp_up", list(hour, current_up = Motor_current, tp3_start = TP3)]
  runon <- st[state == "unloaded" & after_load %in% TRUE, list(hour, runon_s = t1 - t0 + 10)]
  per_hour <- function(d, f) d[, f(.SD), keyby = hour]
  a <- per_hour(rise, function(d) list(tp3_rise_rate = stats::median(d[["rate"]]), tp3_peak = stats::median(d[["peak"]])))
  b <- per_hour(fall, function(d) list(tp3_fall_rate = stats::median(d[["rate"]])))
  c1 <- per_hour(up, function(d) list(current_at_start = stats::median(d[["current_up"]]), tp3_at_start = stats::median(d[["tp3_start"]]), load_starts = nrow(d)))
  c2 <- per_hour(runon, function(d) list(runon_s = stats::median(d[["runon_s"]])))
  base <- x[, list(recorded_s = sum(dt), share_off = sum(dt[state == "off"]) / sum(dt), share_unloaded = sum(dt[state == "unloaded"]) / sum(dt),
                   share_load = sum(dt[state == "load"]) / sum(dt)), keyby = hour]
  steady <- x[, c(lapply(setNames(MP_ANALOGUE, paste0(MP_ANALOGUE, "_steady")), function(a) wm(get(a)[phase == "load_steady"], dt[phase == "load_steady"])),
                  list(Oil_temperature_rest = wm(Oil_temperature[state != "load"], dt[state != "load"])),
                  lapply(setNames(MP_DIGITAL, paste0(MP_DIGITAL, "_on")), function(a) wm(as.numeric(get(a) > 0.5), dt))), keyby = hour]
  # the first version of the inputs with the state, kept for the record of the rehearsal ("state_means"): each
  # analogue signal's mean over the whole load and the whole rest of the hour, ramps included, and the rise rate
  # over every reading under load
  rr1 <- x[state == "load", if (.N >= 3L) list(hour = hour[[1L]], rate = (TP3[[.N]] - TP3[[1L]]) / (t[[.N]] - t[[1L]])), by = stretch][is.finite(rate)]
  rr1 <- rr1[, list(tp3_rise_rate_all = stats::median(rate)), keyby = hour]
  means <- x[, c(lapply(setNames(MP_ANALOGUE, paste0(MP_ANALOGUE, "_load")), function(a) wm(get(a)[state == "load"], dt[state == "load"])),
                 lapply(setNames(MP_ANALOGUE, paste0(MP_ANALOGUE, "_rest")), function(a) wm(get(a)[state != "load"], dt[state != "load"]))), keyby = hour]
  blind <- x[, c(lapply(setNames(MP_SIGNALS, paste0(MP_SIGNALS, "_mean")), function(a) wm(get(a), dt)),
                 lapply(setNames(MP_SIGNALS, paste0(MP_SIGNALS, "_sd")), function(a) { m <- wm(get(a), dt); sqrt(wm((get(a) - m)^2, dt)) })), keyby = hour]
  out <- Reduce(function(l, r) r[l, on = "hour"], list(base, steady, a, b, c1, c2, rr1, means, blind))
  out[is.na(load_starts), load_starts := 0L]
  out[, usable := recorded_s >= 1800]
  setcolorder(out, c("hour", "recorded_s", "usable"))[]
}
MP_INPUTS <- list(
  state = c("share_off", "share_unloaded", "share_load", "load_starts", "tp3_rise_rate", "tp3_fall_rate", paste0(MP_ANALOGUE, "_steady"), "current_at_start", "tp3_at_start",
            "runon_s", "tp3_peak", "Oil_temperature_rest", paste0(MP_DIGITAL, "_on")),
  blind = c(paste0(MP_SIGNALS, "_mean"), paste0(MP_SIGNALS, "_sd")),
  state_means = c("share_off", "share_unloaded", "share_load", "load_starts", "tp3_rise_rate_all", paste0(MP_ANALOGUE, "_load"), paste0(MP_ANALOGUE, "_rest"), paste0(MP_DIGITAL, "_on")))
