# Stage 2: census. What is in the file, column by column and along time.
raw <- pvd_read_raw()
cen <- ea_census(raw)
# KAMP's terms let derived numbers out, never the data: the column of cells copied from the file
# goes (2026-12-11, before the case went public in full).
cen[, example := NULL]
fwrite(cen, "out/census-columns.csv")

dt <- pvd_load()
ord <- ea_time_order(dt, "t", "row")
b1c <- pvd_blocks(dt)[block == 1L]          # the machine's own series; see out/blocks.csv
jsonlite::write_json(list(
  rows = nrow(dt), first = format(min(dt[["t"]])), last = format(max(dt[["t"]])),
  first_row_time = format(dt[["t"]][[1]]), last_row_time = format(dt[["t"]][[nrow(dt)]]),
  monotone = ord[["monotone"]], n_backward = ord[["n_backward"]],
  first_backward_rows = head(ord[["backward_rows"]][["i"]], 20),
  rows_per_stamp_block1 = ea_time_order(b1c, "t", "row")[["rows_per_stamp"]],
  distinct_minutes = uniqueN(dt[["t"]]),
  minutes_in_span = as.numeric(difftime(max(dt[["t"]]), min(dt[["t"]]), units = "mins")) + 1),
  "out/census-time-order.json", auto_unbox = TRUE, pretty = TRUE)
fwrite(ea_gaps(b1c[["t"]], min_gap_minutes = 10)[, list(start = format(start), end = format(end), gap_minutes)],
       "out/census-gaps-block1.csv")

# status codes per source, and how much of each source is masked
sts <- rbindlist(lapply(PVD_SOURCES, function(s) {
  x <- raw[[paste0("sts_", s)]]
  data.table(source = s, code = x)[, list(rows = .N), by = list(source, code)][, share := round(rows / sum(rows), 5)][order(-rows)]
}))
fwrite(sts, "out/census-status-codes.csv")
msk <- cen[, list(column, n, n_masked, share_masked = round(n_masked / n, 5), n_distinct)]
msk[, source := fifelse(grepl("_ionsrc$", column), "ionsrc", fifelse(grepl("_powerA$", column), "powerA",
               fifelse(grepl("_powerB$", column), "powerB", fifelse(grepl("_bias$", column), "bias", "other"))))]
fwrite(msk[, list(columns = .N, cells = sum(n), masked = sum(n_masked),
                  share_masked = round(sum(n_masked) / sum(n), 5)), by = source], "out/census-masked-by-source.csv")
# rows per day, for the picture of when the machine was recorded
fwrite(dt[, list(rows = .N, minutes = uniqueN(t)), keyby = list(day = format(t, "%Y-%m-%d"))], "out/census-rows-per-day.csv")
