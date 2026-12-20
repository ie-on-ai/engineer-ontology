# Load the PVD06 file once, unchanged in meaning: every column read as text, masked cells
# to NA, time parsed as Korean local time, the file's own row index kept as `row`.
suppressPackageStartupMessages(library(data.table))

PVD_SOURCES <- c("ionsrc", "powerA", "powerB", "bias")
PVD_MEASURES <- c("setup_volt", "voltage", "curr", "power", "arc", "item_length")
PVD_N_ROWS <- 927223L

pvd_read_raw <- function() {
  ea_dataset_verify("kamp-pvd72")
  d <- ea_dataset("kamp-pvd72")
  raw <- fread(d[["path"]], colClasses = "character", header = TRUE, encoding = "UTF-8",
               na.strings = NULL, showProgress = FALSE)
  if (nrow(raw) != PVD_N_ROWS) stop("short or long read: ", nrow(raw), " rows, expected ", PVD_N_ROWS)
  setnames(raw, 1L, "row")
  raw
}

PVD_LOAD_VERSION <- 2L   # raise when this file's parsing changes, so old caches are not reused

# Block number per row: the public file stacks several tables one after another, and time
# restarts at each join. A new block starts wherever time steps backward along the row index.
pvd_blocks <- function(dt) ea_blocks(dt, "t", "row")

pvd_load <- function() {
  ea_dataset_verify("kamp-pvd72")          # always: a cache never stands in for the file
  d <- ea_dataset("kamp-pvd72")
  cache <- file.path(ea_cache_root(), sprintf("kamp-pvd72-%s-v%d.rds", substr(d[["sha256"]], 1, 12), PVD_LOAD_VERSION))
  if (file.exists(cache)) return(readRDS(cache))
  dt <- pvd_read_raw()
  dt[, row := as.integer(row)]
  dt[, t := as.POSIXct(act_dt, format = "%Y-%m-%d %H:%M", tz = "Asia/Seoul")]
  if (anyNA(dt[["t"]])) stop("unparsed act_dt in ", sum(is.na(dt[["t"]])), " rows")
  num <- c(as.vector(outer(PVD_MEASURES, PVD_SOURCES, paste, sep = "_")), "temp_value", "humi_value")
  for (nm in num) set(dt, j = nm, value = ea_unmask(dt[[nm]]))
  saveRDS(dt, cache)
  dt
}
