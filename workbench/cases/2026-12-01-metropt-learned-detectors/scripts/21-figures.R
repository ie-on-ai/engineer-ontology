# Figures for the checkpoint (2020 only). Instances chosen by a rule, not by eye:
#   a. the unit: one usable hour, the first full hour from 10:00 on 2020-02-10 (the day the 2020 case drew its
#      load cycle): motor current and tank pressure, each reading coloured by its state, and the hour's
#      inputs with the state;
#   b. the rehearsal, split A: each hour's score from the isolation forest and the autoencoder with the state,
#      against its line, the four reported leaks shaded, and the hours the rule's watch was in a sustained
#      alert.
suppressPackageStartupMessages({library(ggplot2); library(gghanji)})
local({
  theme_set(theme_hanji_light(base_size = 10) + theme(plot.title.position = "plot"))
  x <- mpt_load(); H <- readRDS(file.path(mp_cache(), "hourly-2020.rds")); ev <- mp_events(2020L)
  h0 <- as.numeric(as.POSIXct("2020-02-10 10:00:00", tz = "UTC"))
  one <- x[t >= h0 & t < h0 + 3600, list(t, Motor_current, TP3)]
  one[, state := factor(fifelse(Motor_current >= 5, "under load", fifelse(Motor_current >= 1, "running without load", "off")), levels = c("off", "running without load", "under load"))]
  hr <- H[hour == h0 / 3600]
  fwrite(hr[, c("hour", "recorded_s", MP_INPUTS[["state"]]), with = FALSE][, lapply(.SD, function(v) if (is.numeric(v)) signif(v, 4) else v)], "out/figure-a-hour.csv")
  long <- melt(one, id.vars = c("t", "state"), measure.vars = c("Motor_current", "TP3"), variable.name = "signal")
  long[, signal := factor(signal, labels = c("motor current, A", "tank pressure TP3, bar"))]
  p <- ggplot(long, aes((t - h0) / 60, value, colour = state)) + geom_point(size = 0.9) + facet_wrap(~ signal, ncol = 1, scales = "free_y") +
    scale_colour_manual(values = c(hanji_color("blue"), hanji_color("green"), hanji_color("orange")), name = NULL) +
    labs(title = "a. The unit: one hour of the compressor, 2020-02-10 10:00 to 11:00",
         subtitle = sprintf("Inputs with the state for this hour: under load %.0f%% of the time, %d load start(s), tank pressure rising %.4f bar/s under load,\nmean tank pressure %.2f bar under load and %.2f bar at rest (out/figure-a-hour.csv).",
                            100 * hr[["share_load"]], hr[["load_starts"]], hr[["tp3_rise_rate"]], hr[["TP3_load"]], hr[["TP3_rest"]]),
         x = "minutes into the hour", y = NULL) + theme(legend.position = "bottom")
  ggsave("figures/a-unit.png", p, width = 9, height = 5.5, dpi = 150, bg = "transparent")

  cut <- as.numeric(as.POSIXct("2020-04-11", tz = "UTC")) / 3600
  fit <- mp_fit_hours(H, ev, before = cut); J <- H[hour >= cut]
  sc <- rbindlist(lapply(c("iforest", "autoencoder"), function(k) {
    d <- mp_detect(fit, list(J), "state", k)
    data.table(method = if (k == "iforest") "isolation forest, with the state" else "autoencoder, with the state", hour = J[["hour"]], usable = J[["usable"]],
               score = d[["scores"]][[1L]], line = mp_line(d[["val"]], 0.99))
  }))
  sc[, rel := score / line][, time := as.POSIXct(hour * 3600, origin = "1970-01-01", tz = "UTC")]
  rule <- mpt_watch_hourly(H[["hour"]], H[["share_load"]], H[["usable"]])[hour >= cut & in_sustained == TRUE]
  rule[, time := as.POSIXct(hour * 3600, origin = "1970-01-01", tz = "UTC")]
  p <- ggplot(sc[usable == TRUE], aes(time, rel)) +
    geom_rect(data = ev, aes(xmin = start, xmax = end, ymin = -Inf, ymax = Inf), inherit.aes = FALSE, fill = hanji_color("red"), alpha = 0.25) +
    geom_vline(xintercept = ev[["start"]], colour = hanji_color("red"), linewidth = 0.4) +
    geom_point(size = 0.4, colour = hanji_color("blue")) + geom_hline(yintercept = 1, linetype = "dashed", colour = "grey35") +
    geom_rug(data = unique(rule[, list(time)]), aes(x = time), inherit.aes = FALSE, sides = "b", colour = hanji_color("orange"), length = grid::unit(0.04, "npc")) +
    scale_y_log10() + facet_wrap(~ method, ncol = 1) +
    labs(title = "b. Rehearsal, split A: each hour's score over its line, fitted on 2020-02-01 to 2020-04-10",
         subtitle = "Dashed: the line (99th percentile of the scores on the last fifth of the fit hours). Red lines and bands: the four reported air leaks.\nOrange ticks: hours the rule's hourly watch was in a sustained alert.",
         x = NULL, y = "score / line (log scale)")
  ggsave("figures/b-rehearsal.png", p, width = 9, height = 6, dpi = 150, bg = "transparent")
})
