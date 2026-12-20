# Helpers. Functions only.
suppressPackageStartupMessages(library(data.table))
CLAY_TYPES <- c(unplanned = "Unplanned", planned_in = "Planned - Included in OEE", planned_out = "Planned - Not included in OEE")

# Stop seconds per shift date from the stop list, by stop type.
clay_stops_by_day <- function(s) s[, list(stops = .N, list_unplanned_s = 60 * sum(minutes[type == CLAY_TYPES[["unplanned"]]]), list_planned_in_s = 60 * sum(minutes[type == CLAY_TYPES[["planned_in"]]]),
                                          list_planned_out_s = 60 * sum(minutes[type == CLAY_TYPES[["planned_out"]]])), keyby = day]

# One row per shift date: the plant's OEE figures beside its own stop list. Days in only one file are kept and flagged.
clay_days <- function(o, s) {
  m <- merge(o[!is.na(day)], clay_stops_by_day(s), by = "day", all = TRUE)
  m[, in_both := !is.na(oee) & !is.na(stops)]
  m[, run_s := good_time_s + slow_time_s]
  m[, unplanned_agrees := abs(list_unplanned_s - unplanned_stops_s) <= pmax(60, 0.02 * unplanned_stops_s)]      # within 2%, or one minute
  m[, biggest_loss := c("availability", "performance", "quality")[max.col(cbind(1 - availability, 1 - performance, 1 - quality), ties.method = "first")]]
  m[]
}

# Share of unplanned stop minutes held by given stop reasons.
clay_share_of <- function(s, reasons) { u <- s[type == CLAY_TYPES[["unplanned"]]]; sum(u[stop %in% reasons, minutes]) / sum(u[["minutes"]]) }
clay_top_reasons <- function(s, n = 3L) s[type == CLAY_TYPES[["unplanned"]], list(minutes = sum(minutes), stops = .N), by = stop][order(-minutes)][seq_len(n)]
