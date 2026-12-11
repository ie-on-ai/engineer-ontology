# Load MetroPT-3: the compressor (air production unit) of an operating metro train.
# The zip is verified and unpacked into the cache; the CSV is read once and cached.
suppressPackageStartupMessages(library(data.table))
MPT_LOAD_VERSION <- 1L
mpt_load <- function() {
  ea_dataset_verify("metropt-3"); d <- ea_dataset("metropt-3")
  dir <- file.path(ea_cache_root(), paste0("metropt-3-", substr(d[["sha256"]], 1, 12)))
  csv <- file.path(dir, "MetroPT3(AirCompressor).csv")
  if (!file.exists(csv)) { dir.create(dir, recursive = TRUE, showWarnings = FALSE); unzip(d[["path"]], exdir = dir) }
  key <- file.path(ea_cache_root(), sprintf("metropt-3-%s-v%d.rds", substr(d[["sha256"]], 1, 12), MPT_LOAD_VERSION))
  if (file.exists(key)) return(readRDS(key))
  x <- fread(csv, showProgress = FALSE)
  if (nrow(x) != 1516948L) stop("MetroPT-3: ", nrow(x), " rows, expected 1516948")
  setnames(x, 1L, "idx")
  x[, t := as.numeric(timestamp)]       # the file gives no time zone; times are used as written
  saveRDS(x, key)
  x
}
# The operator's failure reports, transcribed from the UCI page into events.csv in this case folder.
mpt_events <- function() {
  e <- fread("events.csv")
  for (cn in c("start", "end", "maintenance_as_read")) {
    v <- as.character(e[[cn]]); v[!nzchar(v) | is.na(v)] <- NA_character_          # a missing maintenance note stays missing
    set(e, j = cn, value = as.POSIXct(v, format = "%Y-%m-%d %H:%M", tz = "UTC"))
  }
  e[]
}
