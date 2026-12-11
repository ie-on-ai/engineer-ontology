# Figures for the checkpoint, from the BEFORE period only.
suppressPackageStartupMessages({library(data.table); library(ggplot2); library(gghanji)})
theme_set(theme_hanji_light(base_size = 11) + theme(plot.title.position = "plot"))
s <- clay_stops("before"); o <- clay_oee("before"); days <- clay_days(o, s)
# a: what a shift date is. One real day: the 20th shift date with a planned time of 12 hours or less, every stop on a time line
d0 <- days[in_both == TRUE & planned_time_s <= 12 * 3600][order(day)][20L, day]; x <- s[day == d0]; x[, `:=`(h0 = (start %% 86400) / 3600, h1 = (start %% 86400) / 3600 + minutes / 60)]
fwrite(cbind(x[, list(day = format(day), product, stop, type, location, start_hour = round(h0, 2), minutes)], days[day == d0, list(oee, availability, performance, quality, planned_hours = round(planned_time_s / 3600, 2), running_hours = round(run_s / 3600, 2))]),
       "out/checkpoint-example-day.csv")
ggsave("figures/a-what-a-shift-date-is.png", width = 9, height = 3, dpi = 110, plot =
  ggplot(x) + geom_rect(aes(xmin = h0, xmax = h1, ymin = 0, ymax = 1, fill = type)) + geom_text(aes(x = (h0 + h1) / 2, y = 1.15, label = location), angle = 30, hjust = 0, size = 2.4) +
  scale_fill_manual(values = c(Unplanned = hanji_color("red"), `Planned - Included in OEE` = hanji_color("blue"), `Planned - Not included in OEE` = "grey70")) +
  scale_x_continuous(breaks = 6:17) + coord_cartesian(ylim = c(0, 2.2)) +
  labs(title = sprintf("One shift date: %s, every stop in the list (clock time as written in the file)", format(d0)),
       subtitle = sprintf("The plant's figures for this date: OEE %.2f = availability %.2f x performance %.2f x quality %.2f.\nLabels: where the stop was. Stops under about 3 minutes are not in the list.",
                          days[day == d0, oee], days[day == d0, availability], days[day == d0, performance], days[day == d0, quality]), x = "hour of the day", y = NULL, fill = NULL) +
  theme(axis.text.y = element_blank(), panel.grid.major.y = element_blank(), legend.position = "bottom"))
# b: where the planned time goes, day by day
x <- days[in_both == TRUE]; x[, unexplained := pmax(0, planned_time_s - run_s - unplanned_stops_s - list_planned_in_s)]
l <- melt(x[, list(day, running = as.numeric(run_s), `unplanned stops` = as.numeric(unplanned_stops_s), `planned stops (in OEE)` = list_planned_in_s, `neither running nor a listed stop` = unexplained)], id.vars = "day")
l[, variable := factor(variable, c("neither running nor a listed stop", "planned stops (in OEE)", "unplanned stops", "running"))]
ggsave("figures/b-where-the-planned-time-goes.png", width = 9, height = 4.4, dpi = 110, plot =
  ggplot(l, aes(as.Date(day), value / 3600, fill = variable)) + geom_col(width = 0.9) + scale_x_date(date_labels = "%Y-%m-%d") +
  scale_fill_manual(values = c(running = hanji_color("blue"), `unplanned stops` = hanji_color("red"), `planned stops (in OEE)` = unname(hanji_pal()[["orange2"]]), `neither running nor a listed stop` = "grey75")) +
  labs(title = "A first look (untested): where each shift date's planned time goes, before the programme",
       subtitle = "Running time and unplanned stops from the plant's OEE file; planned stops from its stop list.\nGrey: planned time that is neither running nor a listed stop.", x = NULL, y = "hours", fill = NULL) + theme(legend.position = "bottom"))
