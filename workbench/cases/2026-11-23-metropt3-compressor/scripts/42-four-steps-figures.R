# Figures for the four steps. DESCRIBED AFTER THE TESTS. Reader-facing: plain words, no file names or codes in the images.
suppressPackageStartupMessages({library(data.table); library(ggplot2); library(gghanji)})
theme_set(theme_hanji_light(base_size = 11) + theme(plot.title.position = "plot", strip.text = element_text(hjust = 0, face = "bold")))
CACHE <- file.path(ea_cache_root(), "2026-11-23-metropt3-compressor")   # raw figure series live in the cache, not out/
ex <- fread(file.path(CACHE, "four-steps-context-excerpt.csv")); os <- fread(file.path(CACHE, "four-steps-one-day-stretches.csv")); sr <- fread("out/four-steps-switch-ramp.csv")
ins <- fread(file.path(CACHE, "four-steps-instance.csv")); rd <- fread("out/four-steps-rise-rate-by-day.csv"); rf <- fread("out/four-steps-rise-rate-by-failure.csv")
# Lay several ggplots out in a grid with a title, subtitle and footnote, on a transparent background (grid called by name, not attached, so the saved session info stays as it was).
stack_png <- function(plots, ncol, title, subtitle, caption, file, width, height, ink = NULL, sub = "grey35") {
  if (is.null(ink)) ink <- theme_get()[["text"]][["colour"]]; if (is.null(ink)) ink <- "black"
  gl <- lapply(plots, ggplotGrob); nr <- ceiling(length(gl) / ncol)
  png(file, width = width, height = height, units = "in", res = 110, bg = "transparent", type = "cairo"); on.exit(dev.off())
  grid::grid.newpage()
  grid::pushViewport(grid::viewport(layout = grid::grid.layout(nr + 2L, ncol, heights = grid::unit(c(0.85, rep(1, nr), 0.5), c("in", rep("null", nr), "in")))))
  put <- function(g, r, cc) { grid::pushViewport(grid::viewport(layout.pos.row = r, layout.pos.col = cc)); grid::grid.draw(g); grid::popViewport() }
  put(grid::gList(grid::textGrob(title, x = 0.01, y = 0.72, hjust = 0, gp = grid::gpar(fontface = "bold", fontsize = 14, col = ink)),
            grid::textGrob(subtitle, x = 0.01, y = 0.3, hjust = 0, vjust = 0.5, gp = grid::gpar(fontsize = 9.5, col = sub, lineheight = 1.1))), 1L, 1:ncol)
  for (i in seq_along(gl)) put(gl[[i]], 1L + (i - 1L) %/% ncol + 1L, (i - 1L) %% ncol + 1L)
  put(grid::textGrob(caption, x = 0.01, hjust = 0, gp = grid::gpar(fontsize = 8, col = sub)), nr + 2L, 1:ncol)
  invisible(file)
}

ST <- c(off = "off", `running offloaded` = "running without load", `under load` = "under load")
ex[, state := factor(ST[state], levels = ST)]
med <- os[, list(tp3 = median(tp3), n = .N), keyby = list(seconds_since_first_kept = round(seconds_since_first_kept, -1))][n >= 10][, !"n"]
a <- sr[after == "going under load"]
ins[, which := fifelse(which == "an ordinary day", "an ordinary day", "inside a reported leak")]
rd[, day := as.Date(day)]
rl <- melt(rf[, list(failure, `reported window` = window_rate, `median of the baseline days` = baseline_median_rate)], id.vars = "failure")
bt <- theme(legend.position = "bottom", legend.key.size = unit(0.4, "cm"))
# Drawn twice: <name>.png for light pages, <name>-dark.png for dark pages (the site shows the one for its theme). Every
# data line or point is at least 3:1 against its page (light #F3EDDF, dark #1E1C1A).
THEMES <- list(light = theme_hanji_light, dark = theme_hanji_dark)
INK <- list(light = NULL, dark = "#DCD8D4")
fig <- function(stem, th) sprintf("figures/%s%s.png", stem, if (th == "dark") "-dark" else "")
GREYS <- list(light = c(stretch = "grey52", minute = "grey50", sub = "grey35"), dark = c(stretch = "#6E6E6E", minute = "#8C8C8C", sub = "#8A9199"))
for (th in names(THEMES)) {
  theme_set(THEMES[[th]](base_size = 10) + theme(plot.title.position = "plot", plot.title = element_text(face = "bold", size = 10)))
  BL <- hanji_color("blue", th); OR <- hanji_color("orange", th); GR <- hanji_color("green", th); RD <- hanji_color("red", th); G <- GREYS[[th]]
  p1 <- ggplot(ex, aes(seconds / 60, motor_current, colour = state)) + geom_point(size = 1) +
    scale_colour_manual(values = c(off = BL, `running without load` = GR, `under load` = OR)) + guides(colour = guide_legend(override.aes = list(size = 2.5))) +
    labs(title = "1. Context: the unit's state, read from the motor current", x = "minutes (one ordinary day, 90 minutes)", y = "motor current, A", colour = NULL) + bt
  p2 <- ggplot(os, aes(seconds_since_first_kept, tp3, group = stretch)) + geom_line(colour = G[["stretch"]], linewidth = 0.25) +
    geom_line(data = med, aes(group = NULL), colour = BL, linewidth = 0.9) +
    annotate("text", x = 40, y = 8.15, label = "grey: each load stretch of the day\nblue: the middle of them", hjust = 0, size = 3, colour = G[["sub"]]) +
    labs(title = "2. Steady part: no flat level, but a steady rise while under load", x = "seconds into the load stretch", y = "tank pressure, bar")
  p3 <- ggplot(a, aes(reading, current)) + geom_line(colour = G[["minute"]]) + geom_point(colour = BL, size = 2) +
    geom_point(data = a[reading == 1], colour = RD, size = 3.5, shape = 1, stroke = 1.1) +
    annotate("text", x = 1.25, y = a[reading == 1, current] + 0.03, label = "first reading: left out", hjust = 0, size = 3.2, colour = RD) +
    scale_x_continuous(breaks = 1:8) +
    labs(title = "3. Switching on: the first reading is set apart", x = "reading after going under load (one per 10 s)", y = "motor current, A")
  p4 <- ggplot(ins, aes(hours, tp3, colour = which)) + geom_line(linewidth = 0.4) + scale_colour_manual(values = c(`an ordinary day` = BL, `inside a reported leak` = OR)) +
    labs(title = "4a. Only then the anomaly: three hours of pressure", x = "hours", y = "tank pressure, bar", colour = NULL) + bt
  p5 <- ggplot(rd[!is.na(rise_rate)], aes(as.numeric(day - as.Date("2020-02-01")), rise_rate, colour = in_reported_window)) + geom_point(size = 1.2) +
    scale_colour_manual(values = c(`FALSE` = BL, `TRUE` = OR), labels = c(`FALSE` = "other days", `TRUE` = "days of a reported leak")) +
    labs(title = "4b. How fast pressure rises while under load, each day", x = "days since 1 February 2020", y = "rise rate, bar per second", colour = NULL) + bt
  p6 <- ggplot(rl, aes(factor(failure), value, colour = variable)) + geom_point(size = 3) +
    scale_colour_manual(values = c(`reported window` = OR, `median of the baseline days` = BL)) +
    labs(title = "4c. The four reported windows against their baseline days", x = "reported leak (1 to 4)", y = "rise rate, bar per second", colour = NULL) + bt
  stack_png(list(p1, p2, p3, p4, p5, p6), 2L, "Reading one parameter in its context: the pressure in the air tank of a train compressor",
            "Each panel is one step. The tank pressure is read inside the unit's state, not across it.",
            "Panels 1 and 2: 10 February 2020. 4a: three hours of that day and three hours inside the third reported leak. 4b and 4c: pressure gained per second while under load.",
            fig("four-steps", th), 11, 10.5, ink = INK[[th]], sub = G[["sub"]])
}
# The cuts-moved figure below stays light only (it is not on the site).
theme_set(theme_hanji_light(base_size = 10) + theme(plot.title.position = "plot", plot.title = element_text(face = "bold", size = 10)))

# the cuts moved one at a time
r <- fread("out/four-steps-sensitivity.csv")
grp <- c("under-load threshold, A" = "Under-load threshold (amperes)", "first readings left out" = "First readings left out of each stretch",
         "readings a stretch needs for a line" = "Readings a stretch needs for its own line", "neighbours counted when within, seconds" = "Neighbours counted when within (seconds)")
base <- r[moved == "none (as used)"]; bval <- c(5, 1, 8, 15)
rows <- rbindlist(lapply(seq_along(grp), function(i) { b <- copy(base); b[, value := bval[[i]]]; x <- rbind(b, r[moved == names(grp)[[i]]]); x[, group := grp[[i]]]; x }))
long <- rbind(rows[, list(group, value, measure = "Largest of the four window rates, as a share of the ordinary daily rate", y = largest_window_over_ordinary)],
              rows[, list(group, value, measure = "Median rise rate of the per-stretch lines, bar per second", y = median_slope)])
long[, group := factor(group, levels = grp)]; long[, measure := factor(measure, levels = unique(measure))]
asis <- data.table(group = factor(grp, levels = grp), x = bval)
g2 <- ggplot(long, aes(value, y)) + geom_vline(data = asis, aes(xintercept = x), inherit.aes = FALSE, colour = "grey60", linetype = "dotted") +
  geom_line(colour = hanji_color("blue"), linewidth = 0.4) + geom_point(colour = hanji_color("blue"), size = 1.8) +
  geom_blank(data = data.table(group = factor(grp[[1L]], levels = grp), value = 5, y = c(0, 0.1), measure = factor(levels(long[["measure"]])[1L], levels = levels(long[["measure"]])))) +
  geom_blank(data = data.table(group = factor(grp[[1L]], levels = grp), value = 5, y = c(0, 0.02), measure = factor(levels(long[["measure"]])[2L], levels = levels(long[["measure"]])))) +
  facet_grid(measure ~ group, scales = "free", labeller = labeller(group = label_wrap_gen(22), measure = label_wrap_gen(26))) +
  labs(title = "The cuts do not decide the answer", subtitle = "One cut moved at a time. Dotted line: the value used. A share near zero means the pressure hardly rises during the reported leaks.", x = "value of the cut (units in the heading above)", y = "share of the ordinary rate (top row); bar per second (bottom row)")
ggsave("figures/four-steps-cuts-moved.png", g2, width = 11, height = 5.8, dpi = 110)
