# Hold back before the first look (rules pick-on-one-half-judge-on-the-other, validate-forward-in-time,
# held-back-may-be-in-the-known). The detectors are fitted on 2020 and used later on the same unit, so all of
# 2022 is held back: both files. Read here: their header lines and their time stamps (shape), and, to settle
# whether the two 2022 files are one train's record, one day's values from each, on a day 20 days from the
# nearest reported failure in either file's list (2022-05-10; the lists are printed in the documentation),
# compared at the same seconds and at clock shifts of up to 3 hours either way. Result: two different records
# for the overlap, so each 2022 file is judged on its own reported failures (out/hold-back-overlap.csv).
local({
  hdr <- lapply(names(MP_HELD), mp_held_header); names(hdr) <- names(MP_HELD)
  cols <- sort(unique(c(MP_SIGNALS, unlist(hdr))))
  fwrite(data.table(column = cols, in_2020 = cols %chin% c("timestamp", MP_SIGNALS), in_jan_jun = cols %chin% hdr[["jan-jun"]], in_apr_jul = cols %chin% hdr[["apr-jul"]],
                    used = cols %chin% MP_SIGNALS), "out/hold-back-columns.csv")

  tm <- lapply(names(MP_HELD), mp_held_times); names(tm) <- names(MP_HELD)
  x20 <- mpt_load()
  shape <- function(t, side, file) { d <- diff(as.numeric(t)); data.table(file = file, side = side, rows = length(t), first = min(t), last = max(t),
    days_with_rows = uniqueN(as.IDate(t)), median_step_s = as.numeric(stats::median(d)), share_step_1s = round(mean(d == 1), 3), share_step_10s = round(mean(d == 10), 3),
    backward_steps = sum(d < 0)) }
  fwrite(rbind(shape(as.POSIXct(x20[["t"]], origin = "1970-01-01", tz = "UTC"), "known", "metropt-3 (2020)"),
               shape(tm[["jan-jun"]], "held", "metropt-2022-jan-jun"), shape(tm[["apr-jul"]], "held", "metropt-2022-apr-jul")), "out/hold-back.csv")

  # the overlap of the two 2022 files, by the second
  lo <- max(min(tm[["jan-jun"]]), min(tm[["apr-jul"]])); hi <- min(max(tm[["jan-jun"]]), max(tm[["apr-jul"]]))
  a <- unique(floor(as.numeric(tm[["jan-jun"]][tm[["jan-jun"]] >= lo & tm[["jan-jun"]] <= hi])))
  b <- unique(floor(as.numeric(tm[["apr-jul"]][tm[["apr-jul"]] >= lo & tm[["apr-jul"]] <= hi])))
  ov <- data.table(overlap_from = lo, overlap_to = hi, seconds_jan_jun = length(a), seconds_apr_jul = length(b), seconds_in_both = length(intersect(a, b)))

  # one quiet day's values from each file, compared at the seconds both hold
  day <- "2022-05-10"
  rd <- function(which) {
    x <- fread(cmd = sprintf("grep '^%s' %s", day, shQuote(mp_held_path(which))), header = FALSE, col.names = mp_held_header(which), showProgress = FALSE)
    x[, s := floor(as.numeric(as.POSIXct(substr(timestamp, 1L, 19L), format = "%Y-%m-%d %H:%M:%S", tz = "UTC")))]
    unique(x[, c("s", MP_SIGNALS), with = FALSE], by = "s")
  }
  d1 <- rd("jan-jun"); d2 <- rd("apr-jul"); m <- d1[d2, on = "s", nomatch = NULL]
  same <- vapply(c("TP2", "TP3", "Oil_temperature", "Motor_current"), function(v) round(mean(abs(m[[v]] - m[[paste0("i.", v)]]) < 1e-6), 3), 0)
  # a clock offset between the files? on the same day, shift one file by -3 h to +3 h in 10 s steps; at each
  # shift, the correlation of the tank pressure and the share of seconds both files agree on being under load
  # (chance agreement from the two files' load shares is given beside it)
  y2 <- setNames(d2[["TP3"]], d2[["s"]]); c2 <- setNames(d2[["Motor_current"]] >= 5, d2[["s"]])
  sh <- rbindlist(lapply(seq(-10800L, 10800L, by = 10L), function(L) { k <- as.character(d1[["s"]] + L); v <- y2[k]; w <- c2[k]; ok <- !is.na(v)
    data.table(shift_s = L, tp3_correlation = suppressWarnings(stats::cor(v[ok], d1[["TP3"]][ok])), load_agreement = mean(w[ok] == (d1[["Motor_current"]][ok] >= 5))) }))
  best <- sh[which.max(tp3_correlation)]
  p1 <- mean(d1[["Motor_current"]] >= 5); p2 <- mean(d2[["Motor_current"]] >= 5)
  fwrite(cbind(ov, data.table(day = day, rows_jan_jun = nrow(d1), rows_apr_jul = nrow(d2), seconds_matched = nrow(m)), as.data.table(as.list(setNames(same, paste0("identical_", names(same))))),
               data.table(best_shift_s = best[["shift_s"]], tp3_correlation_at_best = round(best[["tp3_correlation"]], 3), load_agreement_at_best = round(best[["load_agreement"]], 3),
                          tp3_correlation_at_0 = round(sh[shift_s == 0L, tp3_correlation], 3), load_agreement_by_chance = round(p1 * p2 + (1 - p1) * (1 - p2), 3))),
         "out/hold-back-overlap.csv")
})
