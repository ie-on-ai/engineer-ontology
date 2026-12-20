# Pictures for the checkpoint. The failure windows are deliberately NOT drawn or summarised here:
# the hypotheses are written before anyone looks at them.
suppressPackageStartupMessages({library(data.table); library(ggplot2); library(gghanji)})
# Hanji light theme: dark ink on a transparent background, so a chart takes the page colour.
theme_set(theme_hanji_light(base_size = 11) + theme(plot.title.position = "plot"))
d <- mpt_load(); e <- mpt_events()
# (a) one real instance of the unit: 45 minutes on a day far from any reported failure (2020-02-10, by a fixed rule: the 10th day of the record, from 10:00)
t0 <- as.numeric(as.POSIXct("2020-02-10 10:00:00", tz = "UTC")); w <- d[t >= t0 & t < t0 + 2700]
x <- melt(w[, list(minutes = (t - t0) / 60, `motor current, A` = Motor_current, `panel pressure TP3, bar` = TP3, `compressor pressure TP2, bar` = TP2,
                   `oil temperature, C` = Oil_temperature)], id.vars = "minutes")
on <- w[["Motor_current"]] >= 5; edges <- (w[["t"]][which(diff(on) != 0) + 1L] - t0) / 60
fwrite(data.table(window_start = "2020-02-10 10:00:00", minutes = 45, rows = nrow(w), load_starts = sum(diff(on) == 1)), "out/checkpoint-example-window.csv")
ggsave("figures/a-load-cycle.png", width = 10, height = 7, dpi = 110, plot =
  ggplot(x, aes(minutes, value)) + geom_vline(xintercept = edges, colour = hanji_color("red"), linewidth = 0.3) + geom_line(colour = hanji_color("blue"), linewidth = 0.4) +
  facet_wrap(~variable, ncol = 1, scales = "free_y") +
  labs(title = "45 minutes of the compressor on 2020-02-10: the load cycle",
       subtitle = "Red lines: the motor current crosses 5 A. Under load the compressor pumps the panel pressure up; at rest the pressure falls until the next start.",
       x = "minutes from 10:00", y = NULL))
# (b) the record day by day: how much was recorded, and the share of that time under load. Reported windows are NOT marked.
day <- fread("out/days.csv")
ggsave("figures/b-days-recorded.png", width = 10, height = 3.2, dpi = 110, plot =
  ggplot(day, aes(day, hours_recorded)) + geom_col(fill = hanji_color("blue")) + geom_hline(yintercept = 12, linetype = 2, colour = hanji_color("red")) +
  labs(title = "Hours of record per day", subtitle = "Dashed line: 12 hours, the proposed minimum for a day to be used.", x = NULL, y = "hours recorded"))
