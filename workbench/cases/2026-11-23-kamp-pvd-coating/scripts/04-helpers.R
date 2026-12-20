# Helpers shared by the hypothesis tests. Functions only; nothing is computed or written here.
suppressPackageStartupMessages(library(data.table))

# Rows of block 1 inside one run's advancing span (first advance to last advance).
pvd_run_rows <- function(b1, run) {
  b1[row >= run[["row_start"]] & row <= run[["row_end"]] & t >= run[["t_coat_start"]] & t <= run[["t_last_advance"]]]
}

# Gaps of more than 10 minutes inside each run's advancing span, with the counter on each side.
# H5 and H8 (scripts/10-h5-h8-gaps.R) and their figure (scripts/80-finding-figures.R) use it; the counter
# readings stay in memory: out/h5-gaps.csv carries only the change across each gap.
pvd_gaps <- function(b1, runs) {
  gaps <- rbindlist(lapply(seq_len(nrow(runs)), function(i) {
    x <- pvd_run_rows(b1, runs[i]); d <- diff(as.numeric(x[["t"]])) / 60; k <- which(d > 10)
    if (!length(k)) return(NULL)
    data.table(run_id = runs[["run_id"]][[i]], start = format(x[["t"]][k]), end = format(x[["t"]][k + 1L]), minutes = d[k],
               counter_before = x[["item_length_ionsrc"]][k], counter_after = x[["item_length_ionsrc"]][k + 1L])
  }))
  gaps[, counter_change := counter_after - counter_before]
  gaps[]
}

# The plateau: the set value (rounded to 0.1) held on the most minute stamps, among set values >= 100.
pvd_plateau <- function(x) {
  y <- x[setup_volt_ionsrc >= 100, list(stamps = uniqueN(t)), by = list(set = round(setup_volt_ionsrc, 1))]
  if (nrow(y) == 0L) return(NA_real_)
  y[order(-stamps, -set)][["set"]][[1L]]
}

# Median of a column over rows whose counter lies in [lo, hi]; NA when there is no such row.
pvd_at <- function(x, lo, hi, col = "curr_ionsrc") {
  v <- x[[col]][x[["item_length_ionsrc"]] >= lo & x[["item_length_ionsrc"]] <= hi]
  if (length(v) == 0L) return(NA_real_)
  median(v)
}

# Is the set value the same on every row with counter in [lo, hi]? FALSE when there is no such row.
pvd_set_constant <- function(x, lo, hi) {
  v <- round(x[["setup_volt_ionsrc"]][x[["item_length_ionsrc"]] >= lo & x[["item_length_ionsrc"]] <= hi], 1)
  length(v) > 0L && uniqueN(v) == 1L
}

# A share against two fixed lines: supported at or above hi, rejected at or below lo,
# cannot_tell between them, when the share is missing, or when there are too few to judge.
pvd_verdict <- function(share, n, hi, lo, n_min) {
  if (is.na(share) || n < n_min) return("cannot_tell")
  if (share >= hi) return("supported")
  if (share <= lo) return("rejected")
  "cannot_tell"
}

pvd_write_verdict <- function(id, verdict, number, text) {
  if (!(verdict %in% c("supported", "rejected", "cannot_tell"))) stop("verdict must be supported, rejected or cannot_tell, got: ", verdict)
  fwrite(data.table(hypothesis = id, verdict = verdict, deciding_number = number, deciding_text = text),
         file.path("out", paste0("verdict-", id, ".csv")))
}
