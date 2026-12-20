# Figures for the tested patterns. The failure windows are drawn here for the first time, after the tests.
suppressPackageStartupMessages({library(data.table); library(ggplot2); library(gghanji)})
# Hanji light theme: dark ink on a transparent background, so a chart takes the page colour.
theme_set(theme_hanji_light(base_size = 11) + theme(plot.title.position = "plot"))
w <- fread("out/h3-watch-by-day.csv"); w[, day := as.IDate(day)]; e <- mpt_events()
ev <- e[, list(xmin = as.IDate(start) - 0.5, xmax = as.IDate(end) + 0.5, maint = as.IDate(maintenance_as_read))]
ggsave("figures/h1-h3-under-load-share-by-day.png", width = 11, height = 4.5, dpi = 110, plot =
  ggplot(w[usable == TRUE], aes(day, under_load_share)) +
  geom_rect(data = ev, aes(xmin = xmin, xmax = xmax, ymin = -Inf, ymax = Inf), inherit.aes = FALSE, fill = hanji_color("red"), alpha = 0.25) +
  geom_vline(data = ev[!is.na(maint)], aes(xintercept = maint), linetype = 3, colour = "grey30") +
  geom_step(aes(y = threshold), colour = "grey50", linewidth = 0.3, direction = "mid") +
  geom_point(aes(colour = alert %in% TRUE), size = 1.4) + scale_colour_manual(values = c(`TRUE` = hanji_color("red"), `FALSE` = hanji_color("blue")), labels = c(`TRUE` = "watch fires", `FALSE` = "no alert, or not judged")) +
  labs(title = "Share of recorded time under load, per usable day, with the four reported air leaks",
       subtitle = "Red bands: reported failure windows. Dotted lines: maintenance dates. Grey line: the watch's threshold (median + 3 MAD of the previous 14 usable days).",
       x = NULL, y = "share of recorded time under load", colour = NULL) + scale_x_date(date_labels = "%Y-%m-%d"))
cy <- fread("out/cycles.csv"); cy[, day := as.IDate(substr(start, 1, 10))]
dr <- cy[!is.na(rest_s), list(rest_median = median(rest_s)), keyby = day]
ggsave("figures/h2-rest-time-by-day.png", width = 11, height = 4, dpi = 110, plot =
  ggplot(dr, aes(day, rest_median)) + geom_rect(data = ev, aes(xmin = xmin, xmax = xmax, ymin = 10, ymax = Inf), inherit.aes = FALSE, fill = hanji_color("red"), alpha = 0.25) +
  geom_point(colour = hanji_color("blue"), size = 1.2) + scale_y_log10() +
  labs(title = "Median rest between loads, per day, with the four reported air leaks", subtitle = "Log scale. A shorter rest means pressure falls back to the start level sooner.",
       x = NULL, y = "median rest before the next load, s") + scale_x_date(date_labels = "%Y-%m-%d"))
# what the quiet-day alerts look like: by month, and how far above the threshold
qa <- w[quiet == TRUE & !is.na(alert)]
fwrite(qa[, list(quiet_days_judged = .N, alerts = sum(alert), share = round(mean(alert), 3)), keyby = list(month = format(day, "%Y-%m"))], "out/h3-quiet-alerts-by-month.csv")
# descriptions around each failure: the under-load share on each of the 5 days before, the window days, and 3 after
ar <- rbindlist(lapply(seq_len(nrow(e)), function(i) { f <- as.IDate(e[["start"]][[i]]); l <- as.IDate(e[["end"]][[i]])
  w[day >= f - 5L & day <= l + 3L, list(failure = e[["failure"]][[i]], day = format(day), days_from_first = as.integer(day - f), in_window = day >= f & day <= l,
                                         usable, under_load_share, threshold, alert)] }))
fwrite(ar, "out/h3-days-around-failures.csv")

# days that look like the reported leaks but are not in any reported window (a description, read after the tests)
inw <- as.IDate(unlist(lapply(seq_len(nrow(e)), function(i) seq(as.IDate(e[["start"]][[i]]), as.IDate(e[["end"]][[i]]), by = 1L))))
hi <- w[usable == TRUE & under_load_share >= 0.4]
hi[, reported := day %in% inw]
fwrite(hi[, list(day = format(day), under_load_share, reported_window = reported, quiet, alert)], "out/days-under-load-40pct-or-more.csv")
fwrite(hi[, list(days = .N, share_min = min(under_load_share), share_max = max(under_load_share)), keyby = list(in_a_reported_window = reported)],
       "out/days-under-load-40pct-or-more-summary.csv")

# Added after review (descriptions, read after the tests): the same measure INSIDE each reported
# window, where a short window is not diluted by the rest of its day; and how many rests sit at the
# sampling floor of one reading.
d <- mpt_load()
inside <- rbindlist(lapply(seq_len(nrow(e)), function(i) {
  x <- d[timestamp >= e[["start"]][[i]] & timestamp <= e[["end"]][[i]]]; dtt <- c(pmin(diff(x[["t"]]), 60), 10)
  data.table(failure = e[["failure"]][[i]], window_hours = round(as.numeric(difftime(e[["end"]][[i]], e[["start"]][[i]], units = "hours")), 1),
             hours_recorded_in_window = round(sum(dtt) / 3600, 1), under_load_share_in_window = round(sum(dtt[x[["Motor_current"]] >= 5]) / sum(dtt), 3)) }))
fwrite(inside, "out/under-load-inside-windows.csv")
fwrite(cy[!is.na(rest_s), list(cycles_with_a_rest = .N, rest_of_one_reading_10s_or_less = sum(rest_s <= 10), share = round(mean(rest_s <= 10), 3))], "out/rest-at-sampling-floor.csv")
