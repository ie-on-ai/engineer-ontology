# Hold back before the first look (rule pick-on-one-half-judge-on-the-other), from the time stamps only.
# No feature value and no label is read here.
#
# The question is whether a model built on earlier production tells failing entities from passing ones
# later on. The split is by time: the last third of the entities by their test time stamp is held back;
# the first two thirds are known. A verdict on the held third speaks to the same line a little later.
# Checked from the time stamps: whether the rows are in time order (rule one-series-check), the span of
# each side, and stamps shared by two rows.
local({
  t <- sc_times()
  setorder(t, time, row)
  t[, order_in_time := seq_len(.N)]
  cut_at <- floor(nrow(t) * (1 - SC_HELD_SHARE))
  t[, side := fifelse(order_in_time > cut_at, "held", "known")]
  setorder(t, row)
  fwrite(t[, list(row, time = format(time, "%Y-%m-%d %H:%M:%S"), order_in_time, side)], "out/hold-back.csv")
  fwrite(t[, list(entities = .N, first = format(min(time)), last = format(max(time)), days = round(as.numeric(difftime(max(time), min(time), units = "days")), 1)), keyby = side], "out/hold-back-summary.csv")
  fwrite(data.table(check = c("entities", "rows out of time order (time steps back along the rows)", "rows sharing a time stamp with another", "held entities whose time is before the last known one"),
                    count = c(nrow(t), sum(diff(as.numeric(t[["time"]])) < 0), sum(duplicated(t[["time"]]) | duplicated(t[["time"]], fromLast = TRUE)),
                              t[side == "held" & time < t[side == "known", max(time)], .N])), "out/hold-back-checks.csv")
})
