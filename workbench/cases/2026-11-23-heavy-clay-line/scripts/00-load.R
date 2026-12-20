# Load the heavy clay line files. Two periods: before and after a Lean Six Sigma programme.
# Split before the first look: the "before" files are the known part; the "after" files are held
# back and are read only by clay_stops("after") / clay_oee("after"), which no script calls before a
# rule is committed. Only their shape (rows, dates, columns) is read in the census.
suppressPackageStartupMessages(library(data.table))
.clay_file <- function(what, part) { n <- paste0("heavy-clay-", what, if (part == "after") "-after" else ""); ea_dataset_verify(n); ea_dataset(n)[["path"]] }
clay_stops <- function(part = c("before", "after")) {
  part <- match.arg(part)
  x <- fread(.clay_file("stops", part), encoding = "UTF-8", select = 1:10, colClasses = "character", showProgress = FALSE)
  setnames(x, c("date", "product", "group", "stop", "type", "location", "text", "start", "end", "minutes"))
  x <- x[nzchar(date)]
  x[, minutes := as.numeric(minutes)]
  for (cn in c("start", "end")) set(x, j = cn, value = as.numeric(as.POSIXct(x[[cn]], format = "%Y-%m-%d %H:%M", tz = "UTC")))
  x[, day := as.IDate(date, format = "%m/%d/%y")]
  x[]
}
clay_oee <- function(part = c("before", "after")) {
  part <- match.arg(part)
  x <- fread(.clay_file("oee", part), encoding = "UTF-8", select = 1:13, showProgress = FALSE)
  setnames(x, c("date", "oee", "availability", "performance", "quality", "good_time_s", "slow_time_s", "planned_time_s", "ideal_qty", "planned_stops_s", "unplanned_stops_s", "good_qty", "total_qty"))
  x[, day := as.IDate(date, format = "%m/%d/%y")]
  x[]
}
clay_shape <- function() rbindlist(lapply(c("stops", "oee"), function(w) { f <- .clay_file(w, "after"); x <- fread(f, encoding = "UTF-8", select = 1L, colClasses = "character", showProgress = FALSE); x <- x[nzchar(x[[1L]])]
  d <- as.IDate(x[[1L]], format = "%m/%d/%y"); data.table(file = basename(f), rows = nrow(x), first_day = format(min(d, na.rm = TRUE)), last_day = format(max(d, na.rm = TRUE)), days = uniqueN(d),
                                                         columns_in_header = length(strsplit(readLines(f, n = 1L, encoding = "UTF-8"), ",")[[1L]])) }))
