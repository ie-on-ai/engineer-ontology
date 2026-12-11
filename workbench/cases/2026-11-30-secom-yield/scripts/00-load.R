# Load the SECOM set (McCann and Johnston 2008; record uci-secom), downloaded with curl from UCI. One zip:
# secom.data (one row per production entity, 591 features separated by spaces, NaN for missing),
# secom_labels.data (per row: the yield label, -1 pass and 1 fail, then a quoted time stamp
# "dd/mm/yyyy hh:mm:ss"), secom.names (the description). Rows of the two files correspond.
#
# Held back before the first look (2026-11-30): 01-hold-back.R reads only the time stamps, cut from the
# labels file so the label field never leaves the pipe. sc_features() and sc_labels() refuse a held-back
# entity unless option secom.open_held is TRUE, which only the test script will set.
suppressPackageStartupMessages(library(data.table))
SC_REC <- "uci-secom"
SC_HELD_SHARE <- 1 / 3
sc_zip <- function() ea_dataset(SC_REC)[["path"]]
sc_cache <- function() { d <- file.path(ea_cache_root(), "secom-v1"); dir.create(d, recursive = TRUE, showWarnings = FALSE); d }
# each row's time stamp, from the labels file with its first field (the label) cut away
sc_times <- function() {
  cmd <- sprintf("unzip -p %s secom_labels.data | cut -d' ' -f2-", shQuote(sc_zip()))
  x <- gsub('"', "", fread(cmd = cmd, header = FALSE, sep = "\n", colClasses = "character")[[1L]])
  t <- as.POSIXct(x, format = "%d/%m/%Y %H:%M:%S", tz = "UTC")
  if (anyNA(t)) stop("a time stamp does not parse")
  data.table(row = seq_along(t), time = t)
}
# the hold-back table (written once by 01-hold-back.R)
sc_hold <- function() fread("out/hold-back.csv")
# the feature matrix of some rows (held-back rows refused unless secom.open_held), cached once
sc_all_features <- function() {
  cf <- file.path(sc_cache(), "features.rds")
  if (file.exists(cf)) return(readRDS(cf))
  X <- as.matrix(fread(cmd = sprintf("unzip -p %s secom.data", shQuote(sc_zip())), header = FALSE, sep = " ", na.strings = "NaN"))
  colnames(X) <- sprintf("f%03d", seq_len(ncol(X)) - 1L)
  saveRDS(X, cf); X
}
sc_features <- function(rows) {
  h <- sc_hold()
  if (any(h[["side"]][rows] == "held") && !isTRUE(getOption("secom.open_held"))) stop("a held-back entity's features are not read before the rule is committed")
  sc_all_features()[rows, , drop = FALSE]
}
# the labels of some rows (1 = fail), held-back rows refused unless secom.open_held
sc_labels <- function(rows) {
  h <- sc_hold()
  if (any(h[["side"]][rows] == "held") && !isTRUE(getOption("secom.open_held"))) stop("a held-back entity's label is not read before the rule is committed")
  y <- fread(cmd = sprintf("unzip -p %s secom_labels.data | cut -d' ' -f1", shQuote(sc_zip())), header = FALSE)[[1L]]
  as.integer(y[rows] == 1L)
}
