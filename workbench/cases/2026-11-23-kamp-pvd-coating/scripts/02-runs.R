# Stage 3: a PROPOSED run reconstruction (the author confirms or corrects it at the checkpoint).
#
# The file is several tables stacked one after another: time restarts at each join.
# Only the first block carries ion-source readings. Within it, the coated-length counter
# (item_length_ionsrc) climbs while the line coats and drops back when a new coil starts.
# Proposal: a stretch = the rows between two drops of that counter; a run = a stretch whose
# counter reached at least `min_length`. Shorter stretches are threading, tests or idling.
suppressPackageStartupMessages(library(data.table))

PVD_MIN_LENGTH <- 1000   # proposal; see out/runs-length-distribution.csv for why

# Every stretch in block 1, in row order.
pvd_stretches <- function(dt, min_length = PVD_MIN_LENGTH) {
  b <- pvd_blocks(dt)[block == 1L]
  if (anyNA(b[["item_length_ionsrc"]])) stop("counter has ", sum(is.na(b[["item_length_ionsrc"]])), " missing values in block 1")
  b[, stretch := 1L + cumsum(c(FALSE, diff(item_length_ionsrc) < 0))]
  b[, advanced := c(FALSE, diff(item_length_ionsrc) > 0)]
  last <- max(b[["stretch"]])
  s <- b[, list(row_start = min(row), row_end = max(row), t_start = min(t), t_end = max(t),
                n_rows = .N, len_max = max(item_length_ionsrc),
                t_coat_start = t[which(item_length_ionsrc > 0)[1L]],
                t_last_advance = if (any(advanced)) t[max(which(advanced))] else t[NA_integer_]), by = stretch]
  s[, minutes := as.numeric(difftime(t_end, t_start, units = "mins"))]
  # span: first advance to the last row before the next reset (includes any idle at the end)
  s[, coat_minutes := as.numeric(difftime(t_end, t_coat_start, units = "mins"))]
  # advancing time: first advance to last advance, by the clock
  s[, advance_minutes := as.numeric(difftime(t_last_advance, t_coat_start, units = "mins"))]
  s[, closed := stretch != last]          # the last stretch has no closing reset in the data
  s[, is_run := len_max >= min_length]
  s[]
}

pvd_runs <- function(dt, min_length = PVD_MIN_LENGTH) {
  r <- pvd_stretches(dt, min_length)[is_run == TRUE]
  r[, run_id := seq_len(.N)]
  r[, list(run_id, row_start, row_end, t_start, t_end, n_rows, minutes, len_max, closed, t_coat_start, coat_minutes,
           t_last_advance, advance_minutes)]
}

if (exists("pvd_load") && dir.exists("out")) {
  dt <- pvd_load()
  b <- pvd_blocks(dt)
  # the analysis rests on this structure; stop if the file ever reads differently
  stopifnot(max(b[["block"]]) == 5L, b[block == 1L, .N] == 424900L)
  ion <- c("setup_volt_ionsrc", "voltage_ionsrc", "curr_ionsrc", "power_ionsrc", "item_length_ionsrc")
  fwrite(b[, c(list(row_start = min(row), row_end = max(row), rows = .N,
                    t_start = format(min(t)), t_end = format(max(t)), minutes_seen = uniqueN(t)),
               lapply(.SD, uniqueN)), by = block, .SDcols = c(ion, "sts_ionsrc", "temp_value", "humi_value")],
         "out/blocks.csv")

  s <- pvd_stretches(dt)
  # where the threshold sits: how many stretches reach each length
  edges <- c(0, 10, 50, 100, 300, 500, 1000, 2000, 3000, 4000, 5000, 6000, 7000)
  fwrite(s[, list(stretches = .N, rows = sum(n_rows)),
           keyby = list(len_max_from = edges[findInterval(len_max, edges)])],
         "out/runs-length-distribution.csv")

  # independent check: signals the rule did not use
  b1 <- b[block == 1L]
  b1[, stretch := 1L + cumsum(c(FALSE, diff(item_length_ionsrc) < 0))]
  chk <- b1[, list(set_levels = uniqueN(round(setup_volt_ionsrc[setup_volt_ionsrc >= 100])),
                   minutes_with_power = uniqueN(t[power_ionsrc > 0]),
                   minutes_seen = uniqueN(t)), by = stretch]
  chk <- merge(s, chk, by = "stretch")
  chk[, many_set_levels := set_levels >= 3L]
  chk[, long_powered := minutes_with_power >= 60L]
  chk[, agrees := (is_run == many_set_levels) & (is_run == long_powered)]
  # a check of the BOUNDARIES, from a signal the rule did not use: is the output off
  # (power 0) in a row next to the reset? Looked at within 3 rows either side of each drop.
  drops <- which(c(FALSE, diff(b1[["item_length_ionsrc"]]) < 0))
  off <- b1[["power_ionsrc"]] == 0
  near <- vapply(drops, function(i) any(off[max(1L, i - 3L):min(nrow(b1), i + 3L)]), logical(1))
  prev_is_run <- s[["is_run"]][b1[["stretch"]][drops] - 1L]
  fwrite(data.table(reset_after = ifelse(prev_is_run, "a run", "a short stretch"), output_off_within_3_rows = near)[
    , list(resets = .N), keyby = list(reset_after, output_off_within_3_rows)], "out/runs-boundary-check.csv")
  fwrite(chk[, list(stretch, is_run, len_max, n_rows, minutes, minutes_seen, minutes_with_power, set_levels,
                    many_set_levels, long_powered, agrees, t_start = format(t_start), t_end = format(t_end))],
         "out/runs-check.csv")
  fwrite(chk[, list(stretches = .N), keyby = list(is_run, many_set_levels, long_powered)], "out/runs-check-summary.csv")

  r <- pvd_runs(dt)
  r <- merge(r, chk[, list(row_start, minutes_seen, minutes_with_power, set_levels)], by = "row_start")[order(run_id)]
  fwrite(r[, list(run_id, row_start, row_end, t_start = format(t_start), t_coat_start = format(t_coat_start),
                  t_last_advance = format(t_last_advance), t_end = format(t_end), advance_minutes, coat_minutes, n_rows, minutes,
                  minutes_seen, minutes_with_power, len_max, set_levels, closed)], "out/runs.csv")
  q <- function(x) as.list(round(quantile(x, c(0, .25, .5, .75, 1)), 1))
  fwrite(rbindlist(list(c(list(measure = "minutes from first to last row"), q(r[["minutes"]])),
                        c(list(measure = "minutes from first advance to last row before the next reset"), q(r[["coat_minutes"]])),
                        c(list(measure = "minutes from first advance to last advance (clock)"), q(r[["advance_minutes"]])),
                        c(list(measure = "minute stamps holding at least one row"), q(r[["minutes_seen"]])),
                        c(list(measure = "counter units per clock minute of advancing"), q(r[["len_max"]] / r[["advance_minutes"]])),
                        c(list(measure = "counter units per minute stamp with a powered row"), q(r[["len_max"]] / r[["minutes_with_power"]])),
                        c(list(measure = "coated length reached"), q(r[["len_max"]])),
                        c(list(measure = "set-power levels"), q(r[["set_levels"]])),
                        c(list(measure = "rows"), q(r[["n_rows"]])))), "out/runs-summary.csv")
  fwrite(r[, list(runs = .N), keyby = list(day = format(t_start, "%Y-%m"))], "out/runs-per-month.csv")
  per_day <- r[, list(runs = .N), by = list(day = format(t_coat_start, "%Y-%m-%d"))]
  fwrite(per_day[, list(days = .N), keyby = runs], "out/runs-per-day.csv")
  span <- as.numeric(difftime(max(b1[["t"]]), min(b1[["t"]]), units = "mins"))
  fwrite(data.table(block1_span_minutes = span, advancing_minutes = sum(r[["advance_minutes"]]),
                    share_advancing = round(sum(r[["advance_minutes"]]) / span, 4),
                    days_in_span = round(span / 1440, 1), days_with_a_run_start = nrow(per_day)), "out/runs-time-share.csv")
  # gaps in the machine's own series (block 1 only), inside the advancing part of runs
  g <- rbindlist(lapply(seq_len(nrow(r)), function(i) {
    x <- b1[t >= r[["t_coat_start"]][[i]] & t <= r[["t_last_advance"]][[i]] & row >= r[["row_start"]][[i]] & row <= r[["row_end"]][[i]]]
    gg <- ea_gaps(x[["t"]], min_gap_minutes = 10)
    if (nrow(gg)) gg[, list(run_id = r[["run_id"]][[i]], start = format(start), end = format(end), gap_minutes)] else NULL }))
  fwrite(g, "out/runs-gaps-while-advancing.csv")
  fwrite(data.table(runs = nrow(r), runs_with_a_gap_over_10_min = uniqueN(g[["run_id"]]), gaps = nrow(g),
                    longest_gap_minutes = max(g[["gap_minutes"]]), median_gap_minutes = median(g[["gap_minutes"]])),
         "out/runs-gaps-summary.csv")
  # small facts quoted in the documents
  steps <- diff(b1[["item_length_ionsrc"]]); steps <- steps[steps > 0]
  fwrite(data.table(step = steps)[, list(times = .N), keyby = step][order(-times)][1:5], "out/counter-steps.csv")
  fwrite(data.table(fact = c("largest counter value among stretches that are not runs", "smallest counter value among runs",
                             "counter resets", "rows outside block 1", "rows with a temperature of 1000 or more"),
                    value = c(max(s[is_run == FALSE, len_max]), min(s[is_run == TRUE, len_max]), length(drops),
                              nrow(b) - nrow(b1), nrow(b[temp_value >= 1000]))),
         "out/facts.csv")
  rows_in_runs <- sum(r[["n_rows"]])
  fwrite(data.table(block1_rows = nrow(b1), rows_in_runs = rows_in_runs,
                    share_in_runs = round(rows_in_runs / nrow(b1), 4), runs = nrow(r), stretches = nrow(s),
                    min_length = PVD_MIN_LENGTH), "out/runs-coverage.csv")
}
