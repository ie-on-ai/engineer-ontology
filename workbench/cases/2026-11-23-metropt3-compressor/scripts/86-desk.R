# The chart of the case's desk (desk.json): each usable day's share of time under load, and what is known
# of the day. Reads out/days.csv and events.csv alone, so it runs without the raw file. Changes no verdict.
# "similar" is the eight days of finding F3: 0.4 or more, outside every reported window. The 0.4 was drawn
# after seeing the data.
suppressPackageStartupMessages(library(data.table))
desk_days <- fread("out/days.csv")[usable == TRUE]
desk_days[, day := as.character(day)]
desk_leaks <- fread("events.csv", colClasses = "character")
desk_leak <- unique(unlist(Map(function(a, b) as.character(seq(as.Date(a), as.Date(b), by = "day")), substr(desk_leaks[["start"]], 1, 10), substr(desk_leaks[["end"]], 1, 10))))
desk_days[, kind := fifelse(day %in% desk_leak, "leak", fifelse(under_load_share >= 0.4, "similar", "other"))]
fwrite(desk_days[, .(day, under_load_share, kind, hours_recorded)], "out/desk-days.csv")
