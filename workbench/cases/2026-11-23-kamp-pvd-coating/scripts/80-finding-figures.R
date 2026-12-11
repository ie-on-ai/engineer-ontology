# One figure per tested pattern, showing the measure its rule used with the deciding line drawn.
suppressPackageStartupMessages({library(data.table); library(ggplot2); library(gghanji)})
# Hanji light theme: dark ink on a transparent background, so a chart takes the page colour.
theme_set(theme_hanji_light(base_size = 11) + theme(plot.title.position = "plot"))
blue <- hanji_color("blue"); red <- hanji_color("red")

h1 <- fread("out/h1-per-run.csv")[eligible == TRUE][order(change)]
h1[, k := seq_len(.N)]
ggsave("figures/h1-current-change-along-run.png", width = 9, height = 4, dpi = 110, plot =
  ggplot(h1, aes(k, change)) + geom_hline(yintercept = 0, colour = red) + geom_point(colour = blue, size = 1.4) +
  labs(title = "H1: change in current from counter 900-1,100 to 3,900-4,100, runs with an unchanged set value",
       subtitle = sprintf("%d eligible runs, sorted. Below the red line = current fell along the run.", nrow(h1)),
       x = "run (sorted by change)", y = "current at 3,900-4,100 minus current at 900-1,100"))

dt <- pvd_load(); g <- pvd_gaps(pvd_blocks(dt)[block == 1L], pvd_runs(dt))   # out/h5-gaps.csv holds no readings
fwrite(data.table(gaps = nrow(g), gap_minutes_total = sum(g[["minutes"]]), median_minutes = median(g[["minutes"]]),
                  at_counter_100_or_less = sum(g[["counter_before"]] <= 100), at_counter_4000_or_more = sum(g[["counter_before"]] >= 4000),
                  between = sum(g[["counter_before"]] > 100 & g[["counter_before"]] < 4000),
                  advancing_minutes_all_runs = fread("out/runs-time-share.csv")[["advancing_minutes"]],
                  share_of_advancing_span_in_gaps = round(sum(g[["minutes"]]) / fread("out/runs-time-share.csv")[["advancing_minutes"]], 4)),
       "out/h5-gap-totals.csv")
ggsave("figures/h5-h8-gaps-along-run.png", width = 9, height = 4, dpi = 110, plot =
  ggplot(g, aes(counter_before, minutes)) + geom_vline(xintercept = 100, colour = red, linetype = 2) +
  geom_point(aes(colour = counter_change <= 7), size = 1.4) + scale_y_log10() +
  scale_colour_manual(values = c(`TRUE` = blue, `FALSE` = red), labels = c(`TRUE` = "at most one step", `FALSE` = "more than one step")) +
  labs(title = "H5, H8: where the gaps of 10+ minutes sit along a run, and whether the counter moved across them",
       subtitle = sprintf("%d gaps. Dashed line: counter 100 (H8's line).", nrow(g)),
       x = "counter value when the gap begins", y = "gap length, minutes (log scale)", colour = "counter change across the gap"))

h4 <- fread("out/h4-per-run.csv"); h4[, day := as.POSIXct(t_coat_start, tz = "Asia/Seoul")]
ggsave("figures/h3-h4-current-by-run.png", width = 10, height = 4.5, dpi = 110, plot =
  ggplot(h4, aes(day, cur, colour = factor(plateau))) + geom_line(aes(group = factor(plateau)), linewidth = 0.3, alpha = 0.6) +
  geom_point(size = 1.6) + geom_point(data = h4[jump == TRUE], shape = 1, size = 4, colour = red) +
  scale_colour_manual(values = unname(hanji_pal()[-4])) + scale_x_datetime(date_labels = "%Y-%m") +  # palette without red: red marks the jumps
  labs(title = "H3, H4: current at counter 900-1,100 for each run, by the run's plateau set value",
       subtitle = "One point per run. Red rings: upward jumps by H4's rule (more than 3 MAD of run-to-run change).",
       x = "start of the run (time as written)", y = "current at counter 900-1,100", colour = "plateau set value"))

h7 <- fread("out/h7-per-day.csv")[usable == TRUE]; h7[, d := as.Date(day)]
sc <- mad(h7[["temp_idle"]], constant = 1)
ggsave("figures/h7-temperature-powered-vs-idle.png", width = 9, height = 4, dpi = 110, plot =
  ggplot(h7, aes(d, diff_day)) + geom_hline(yintercept = 0, colour = red) + geom_hline(yintercept = sc, colour = red, linetype = 2) +
  geom_point(colour = blue, size = 1.6) + scale_x_date(date_labels = "%Y-%m-%d") +
  labs(title = "H7: temperature in powered minutes minus idle minutes, per day",
       subtitle = sprintf("%d usable days. Dashed line: scatter of the idle medians between days (%.0f). Units as recorded (tenths of a degree).", nrow(h7), sc),
       x = "day", y = "median powered minus median idle"))
