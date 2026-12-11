# Load the compressor (air production unit) of an operating metro train in Porto, two periods:
#   2020, February to September: MetroPT-3 (record metropt-3), the known part. Every row and all four reported
#     air leaks were read in the case 2026-11-23-metropt3-compressor; the reader and the leak list are its own.
#   2022, January to July: two files of the MetroPT project on Zenodo (records metropt-2022-jan-jun and
#     metropt-2022-apr-jul), held back whole. Only their header lines and time stamps are read before the test
#     (01-hold-back.R); the reader refuses any other column unless option metropt.open_held is TRUE, which
#     only the test sets.
# The detectors use the 15 signals the 2020 file has; the 2022 files add a flowmeter and GPS, not used.
suppressPackageStartupMessages(library(data.table))
MP_SIGNALS <- c("TP2", "TP3", "H1", "DV_pressure", "Reservoirs", "Oil_temperature", "Motor_current", "COMP", "DV_eletric",
                "Towers", "MPG", "LPS", "Pressure_switch", "Oil_level", "Caudal_impulses")
MP_HELD <- c(`jan-jun` = "metropt-2022-jan-jun", `apr-jul` = "metropt-2022-apr-jul")
mp_cache <- function() { d <- file.path(ea_cache_root(), "metropt-detectors-v1"); dir.create(d, recursive = TRUE, showWarnings = FALSE); d }

# ---- 2020 (known): the 2020 case's reader, unchanged, so its cache is shared ----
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
mp_events <- function(year) {
  e <- fread(sprintf("events-%d.csv", year))
  fmt <- if (year == 2020L) "%Y-%m-%d %H:%M" else "%Y-%m-%d %H:%M:%S"
  for (cn in intersect(c("start", "end", "maintenance_as_read"), names(e))) {
    v <- as.character(e[[cn]]); v[!nzchar(v) | is.na(v)] <- NA_character_
    set(e, j = cn, value = as.POSIXct(v, format = if (cn == "maintenance_as_read") "%Y-%m-%d %H:%M" else fmt, tz = "UTC"))
  }
  e[]
}

# ---- 2022 (held back) ----
mp_held_path <- function(which) { ea_dataset_verify(MP_HELD[[which]]); ea_dataset(MP_HELD[[which]])[["path"]] }
mp_held_header <- function(which) names(fread(mp_held_path(which), nrows = 0L))
# time stamps only: shape, allowed before the test
mp_held_times <- function(which) {
  x <- fread(mp_held_path(which), select = "timestamp", colClasses = list(character = "timestamp"), showProgress = FALSE)
  as.POSIXct(substr(x[["timestamp"]], 1L, 19L), format = "%Y-%m-%d %H:%M:%S", tz = "UTC")
}
mp_load_held <- function(which) {
  if (!isTRUE(getOption("metropt.open_held"))) stop("held-back 2022 data refused before the test: ", which)
  key <- file.path(mp_cache(), sprintf("held-%s-v1.rds", which))
  if (file.exists(key)) return(readRDS(key))
  x <- fread(mp_held_path(which), select = c("timestamp", MP_SIGNALS), colClasses = list(character = "timestamp"), showProgress = FALSE)
  x[, t := as.numeric(as.POSIXct(substr(timestamp, 1L, 19L), format = "%Y-%m-%d %H:%M:%S", tz = "UTC"))]
  saveRDS(x, key); x
}
