# Figures c and d, described after the tests: (c) two of the four channels that read flat or zero in the
# January-to-June 2022 file (found in review), hour by hour, against 2020 and the other 2022 file; (d) what each method caught and how often it
# alerted on quiet days: fitted on 2020 (the test), fitted on 2020 without those two inputs, and refitted on
# each 2022 file's first weeks; the rule beside them.
suppressPackageStartupMessages({library(ggplot2); library(gghanji)})
options(metropt.open_held = TRUE)
local({
  theme_set(theme_hanji_light(base_size = 10) + theme(plot.title.position = "plot"))
  H20 <- readRDS(file.path(mp_cache(), "hourly-2020.rds"))[usable == TRUE][, period := "2020"]
  H22 <- rbindlist(lapply(names(MP_HELD), function(f) readRDS(file.path(mp_cache(), sprintf("hourly-2022-%s-v1.rds", f)))[usable == TRUE][, period := paste("2022,", f)]))
  d <- melt(rbind(H20, H22, fill = TRUE)[, list(period, Reservoirs_steady, Pressure_switch_on)], id.vars = "period", variable.name = "input")
  d[, input := factor(input, labels = c("reservoir pressure, steady under load (bar)", "pressure switch, share of the hour on"))]
  p <- ggplot(d[!is.na(value)], aes(period, value, colour = period)) + geom_point(position = position_jitter(width = 0.25, height = 0, seed = 20261201L), size = 0.3, alpha = 0.4) + facet_wrap(~ input, scales = "free_y") +
    scale_colour_manual(values = c(hanji_color("blue"), hanji_color("orange"), hanji_color("green")), guide = "none") +
    labs(title = "c. Described after the tests: channels that read flat or zero in the January-to-June 2022 file",
         subtitle = "Each point is a usable hour. Two of the four such channels;\nthe oil-level and flow-pulse switches read zero there too (out/after-review-channels.csv).", x = NULL, y = NULL)
  ggsave("figures/c-moved-inputs.png", p, width = 9, height = 4.5, dpi = 150, bg = "transparent")

  t1 <- fread("out/test-summary.csv")[, list(setting = "fitted on 2020 (the test)", method, detected, false_alert_share)]
  t2 <- fread("out/after-without-two-inputs.csv")[file == "both", list(setting = "fitted on 2020, without the two inputs", method = sub("_without_two", "", method), detected, false_alert_share)]
  t3 <- fread("out/after-refit-recent.csv")[file == "both", list(setting = "refitted on each 2022 file's first weeks", method, detected, false_alert_share)]
  t3r <- t3[method == "rule: hourly watch"]; t3 <- t3[method != "rule: hourly watch"]
  t1r <- t1[method == "rule: hourly watch"]; t1 <- t1[method != "rule: hourly watch"]
  x <- rbind(t1, t2, t3, t1r[, setting := "the rule, judged as in the test"], t3r[, setting := "the rule, on the refit's judged hours"])
  x[, setting := factor(setting, levels = c("fitted on 2020 (the test)", "fitted on 2020, without the two inputs", "refitted on each 2022 file's first weeks", "the rule, judged as in the test", "the rule, on the refit's judged hours"))]
  fwrite(x, "out/figure-d-points.csv")
  p <- ggplot(x, aes(false_alert_share, detected, colour = setting, shape = method)) + geom_point(size = 3) +
    scale_colour_manual(values = c(hanji_color("red"), hanji_color("orange"), hanji_color("green"), hanji_color("blue"), "grey45"), name = NULL) + scale_shape_discrete(name = NULL) +
    scale_x_continuous(labels = function(v) paste0(round(100 * v), "%")) +
    labs(title = "d. Described after the tests: failures detected against quiet days with a false alert, 2022",
         subtitle = "Five failures (three air leaks, two oil leaks) in two units' records, pooled. \"Without the two inputs\": the reservoir pressure and the pressure switch.",
         x = "quiet days with a false alert", y = "failures detected") + theme(legend.position = "right") +
    guides(colour = guide_legend(order = 1), shape = guide_legend(order = 2))
  ggsave("figures/d-settings.png", p, width = 9, height = 5, dpi = 150, bg = "transparent")
})
