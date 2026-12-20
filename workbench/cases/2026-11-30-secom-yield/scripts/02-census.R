# Census of the known entities (the first 1,044 by test time), before any statistics (rule census-the-data):
#   1. each signal: the share missing, the number of distinct values, whether it varies at all;
#   2. each entity: how many of its signals are missing;
#   3. the fails: how many, by week, and how they follow one another in time order (runs of fails, and
#      the fail rate among the 20 entities before a fail against before a pass);
#   4. entities per day.
local({
  h <- sc_hold(); k <- h[side == "known"][order(order_in_time)]
  X <- sc_features(k[["row"]]); y <- sc_labels(k[["row"]])
  miss <- colMeans(is.na(X)); dv <- apply(X, 2, function(v) length(unique(v[!is.na(v)])))
  sg <- data.table(signal = colnames(X), missing_share = round(miss, 4), distinct = dv)
  fwrite(sg, "out/census-signals.csv")
  fwrite(data.table(signals = ncol(X), constant = sum(dv <= 1L), two_values = sum(dv == 2L), missing_over_half = sum(miss > 0.5), missing_none = sum(miss == 0),
                    missing_some = sum(miss > 0 & miss <= 0.5)), "out/census-signals-summary.csv")
  rm_ <- rowSums(is.na(X))
  fwrite(data.table(entities = nrow(X), missing_median = as.numeric(median(rm_)), missing_max = max(rm_), missing_min = min(rm_)), "out/census-entities.csv")
  k[, `:=`(fail = y, time = as.POSIXct(time, tz = "UTC"))]
  fwrite(k[, list(entities = .N, fails = sum(fail), fail_share = round(mean(fail), 4)), keyby = list(week = format(time, "%Y-W%V"))], "out/census-fails-by-week.csv")
  r <- rle(k[["fail"]])
  prev <- vapply(seq_len(nrow(k)), function(i) if (i <= 20L) NA_real_ else mean(k[["fail"]][(i - 20L):(i - 1L)]), 1)
  fwrite(data.table(entities = nrow(k), fails = sum(k[["fail"]]), fail_share = round(mean(k[["fail"]]), 4), longest_run_of_fails = max(r[["lengths"]][r[["values"]] == 1L]),
                    fails_right_after_a_fail = sum(k[["fail"]][-1L] == 1L & k[["fail"]][-nrow(k)] == 1L),
                    fail_rate_in_20_before_a_fail = round(mean(prev[k[["fail"]] == 1L], na.rm = TRUE), 4), fail_rate_in_20_before_a_pass = round(mean(prev[k[["fail"]] == 0L], na.rm = TRUE), 4)),
         "out/census-fails.csv")
  fwrite(k[, list(entities = .N), keyby = list(day = as.IDate(time))][, list(days = .N, per_day_median = as.numeric(median(entities)), per_day_max = max(entities))], "out/census-per-day.csv")
})
