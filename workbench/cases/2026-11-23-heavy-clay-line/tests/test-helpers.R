suppressPackageStartupMessages(library(data.table))
for (f in list.files("R", full.names = TRUE)) source(f)
source("cases/2026-11-23-heavy-clay-line/scripts/01-helpers.R")
d1 <- as.IDate("2025-01-01"); d2 <- as.IDate("2025-01-02"); d3 <- as.IDate("2025-01-03")
s <- data.table(day = c(d1, d1, d1, d2), type = c("Unplanned", "Unplanned", "Planned - Included in OEE", "Unplanned"), stop = c("A", "B", "C", "A"), minutes = c(10, 5, 20, 30))
o <- data.table(day = c(d1, d2, d3), oee = c(.5, .6, .7), availability = c(.6, .9, .8), performance = c(.9, .7, .9), quality = c(.99, .99, .5),
                good_time_s = 100, slow_time_s = 10, unplanned_stops_s = c(900, 1700, 0), planned_stops_s = 0)
b <- clay_stops_by_day(s); stopifnot(identical(b[["list_unplanned_s"]], c(900, 1800)), identical(b[["list_planned_in_s"]], c(1200, 0)))
m <- clay_days(o, s)
#  day 1: list 900 s against 900 -> agrees. day 2: 1800 against 1700, 100 s off, more than 2% (34 s) and more than a minute -> does not agree.
#  day 3: in the OEE file only -> not in both. Biggest loss: availability, performance, quality.
stopifnot(identical(m[["in_both"]], c(TRUE, TRUE, FALSE)), identical(m[["unplanned_agrees"]][1:2], c(TRUE, FALSE)), identical(m[["biggest_loss"]], c("availability", "performance", "quality")),
          identical(m[["run_s"]], c(110, 110, 110)))
stopifnot(isTRUE(all.equal(clay_share_of(s, "A"), 40 / 45)), identical(clay_top_reasons(s, 1L)[["stop"]], "A"))
