# Stage 4: pictures for the checkpoint. One message per figure. Times as written in the file.
suppressPackageStartupMessages({library(data.table); library(ggplot2); library(gghanji)})
dt <- pvd_load(); b1 <- pvd_blocks(dt)[block == 1L]
runs <- pvd_runs(dt); st <- pvd_stretches(dt)
# Hanji light theme: dark ink on a transparent background, so a chart takes the page colour.
theme_set(theme_hanji_light(base_size = 11) + theme(plot.title.position = "plot"))
long <- function(x) melt(x[, list(row, t, `coated length (counter)` = item_length_ionsrc, `set value` = setup_volt_ionsrc,
                                  `output voltage` = voltage_ionsrc, `output current` = curr_ionsrc,
                                  `actual power` = power_ionsrc)], id.vars = c("row", "t"))

# (a) the whole period: the length counter is a sawtooth, one tooth per coil
pa <- ggplot(b1, aes(t, item_length_ionsrc)) + geom_line(linewidth = 0.25, colour = hanji_color("blue")) +
  geom_hline(yintercept = PVD_MIN_LENGTH, linetype = 2, colour = hanji_color("red")) +
  scale_x_datetime(date_breaks = "2 weeks", date_labels = "%m-%d") +
  labs(title = "The coated-length counter over the whole period: a sawtooth",
       subtitle = sprintf("Ion-source rows only (block 1). Dashed line: proposed run threshold, counter >= %d. %d runs.", PVD_MIN_LENGTH, nrow(runs)),
       x = "time as written in the file, 2023-09-12 to 2024-02-06", y = "coated length (counter units)")
ggsave("figures/a-whole-period-length-counter.png", pa, width = 11, height = 3.6, dpi = 110)

# (b) three real runs in full: shortest, median and longest coating time
pick <- runs[closed == TRUE][order(coat_minutes)]
ids <- pick[["run_id"]][c(1L, ceiling(nrow(pick) / 2), nrow(pick))]
fwrite(runs[run_id %in% ids, list(run_id, t_start = format(t_start), t_coat_start = format(t_coat_start),
                                  t_end = format(t_end), coat_minutes, advance_minutes, len_max)], "out/checkpoint-example-runs.csv")
for (k in seq_along(ids)) {
  r <- runs[run_id == ids[[k]]]
  x <- long(b1[row >= r[["row_start"]] & row <= r[["row_end"]]])
  p <- ggplot(x, aes(t, value)) + geom_point(size = 0.25, colour = hanji_color("blue")) +
    geom_vline(xintercept = r[["t_start"]], colour = hanji_color("red")) +
    geom_vline(xintercept = r[["t_coat_start"]], colour = hanji_color("green"), linetype = 2) +
    facet_wrap(~variable, ncol = 1, scales = "free_y") + scale_x_datetime(date_labels = "%m-%d %H:%M") +
    labs(title = sprintf("Run %d (%s): counter reset (red), first length advance (green dashed), to the next reset",
                         r[["run_id"]], c("shortest span", "median span", "longest span")[[k]]),
         subtitle = sprintf("First advance to next reset: %.0f minutes; counter reached %.0f. One point per row; rows are written when a value changes.",
                            r[["coat_minutes"]], r[["len_max"]]), x = "time as written in the file", y = NULL)
  ggsave(sprintf("figures/b%d-run-%03d.png", k, r[["run_id"]]), p, width = 11, height = 8, dpi = 110)
}

# (c) the stretch the independent check disagreed with most: powered for hours, counter not moving
chk <- fread("out/runs-check.csv")
odd <- chk[is_run == FALSE][order(-minutes_with_power)][1L]
s <- st[stretch == odd[["stretch"]]]
p <- ggplot(long(b1[row >= s[["row_start"]] & row <= s[["row_end"]]]), aes(t, value)) +
  geom_point(size = 0.25, colour = hanji_color("red")) + facet_wrap(~variable, ncol = 1, scales = "free_y") +
  scale_x_datetime(date_labels = "%m-%d %H:%M") +
  labs(title = sprintf("Not a run by the rule: %d minute stamps with power on, counter reached %.0f",
                       odd[["minutes_with_power"]], odd[["len_max"]]),
       subtitle = "The stretch where the independent check disagrees most with the length rule", x = "time as written in the file", y = NULL)
ggsave("figures/c-powered-but-no-length.png", p, width = 11, height = 8, dpi = 110)

# (d) all runs laid over each other against coated length: the start-up and the slow decline
x <- rbindlist(lapply(seq_len(nrow(runs)), function(i) {
  r <- runs[i]; b1[row >= r[["row_start"]] & row <= r[["row_end"]] & item_length_ionsrc > 0,
                   list(run_id = r[["run_id"]], month = format(r[["t_start"]], "%Y-%m"), len = item_length_ionsrc,
                        `set value` = setup_volt_ionsrc, `output current` = curr_ionsrc)] }))
x <- x[, lapply(.SD, median), by = list(run_id, month, len), .SDcols = c("set value", "output current")]
xm <- melt(x, id.vars = c("run_id", "month", "len"))
pd <- ggplot(xm, aes(len, value, group = run_id, colour = month)) + geom_line(linewidth = 0.25, alpha = 0.6) +
  facet_wrap(~variable, ncol = 1, scales = "free_y") + scale_colour_hanji() +
  labs(title = "Set value and output current against coated length, all runs laid over each other",
       subtitle = sprintf("%d runs, median per counter value. Colour: month the run started.", nrow(runs)),
       x = "coated length (counter units)", y = NULL, colour = NULL)
ggsave("figures/d-all-runs-against-length.png", pd, width = 11, height = 6.5, dpi = 110)

# numbers behind the hypotheses' wording
per <- x[, list(set_at_end = `set value`[which.max(len)], set_levels = uniqueN(round(`set value`)),
                cur_1000 = median(`output current`[len >= 900 & len <= 1100]),
                cur_4000 = median(`output current`[len >= 3900 & len <= 4100])), by = list(run_id, month)]
# KAMP's terms let derived numbers out, never the data: set_at_end is a reading, kept for the monthly median only
# (2026-12-11, before the case went public in full).
fwrite(per[, !"set_at_end"], "out/checkpoint-per-run.csv")
fwrite(per[, list(runs = .N, set_at_end_median = median(set_at_end), cur_1000_median = median(cur_1000, na.rm = TRUE),
                  cur_4000_median = median(cur_4000, na.rm = TRUE),
                  runs_current_lower_at_4000 = sum(cur_4000 < cur_1000, na.rm = TRUE),
                  runs_with_both = sum(!is.na(cur_4000) & !is.na(cur_1000))), keyby = month], "out/checkpoint-per-month.csv")
# hour of day of the rows, and status codes against power
fwrite(b1[, list(minutes = uniqueN(t)), keyby = list(hour = as.integer(format(t, "%H")))], "out/census-minutes-by-hour.csv")
fwrite(b1[, list(rows = .N, share_powered = round(mean(power_ionsrc > 0), 3), voltage_median = median(voltage_ionsrc)),
          keyby = list(status = sts_ionsrc)], "out/census-status-vs-power.csv")
tt <- pvd_blocks(dt)
fwrite(tt[, list(rows = .N, temp_distinct = uniqueN(temp_value), temp_median = median(temp_value),
                 humi_distinct = uniqueN(humi_value), humi_median = median(humi_value), temp_over_1000 = sum(temp_value >= 1000)),
          keyby = list(month = format(t, "%Y-%m"))], "out/census-temp-humi-by-month.csv")
