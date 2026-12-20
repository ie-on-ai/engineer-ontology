# The site card's picture of one run (2026-12-11): the term "run" drawn on one real instance, with H1's two current
# windows and their medians on the same run. The run is picked by the rule of figure b2: among closed runs ordered by
# coating time, the middle one (run 80). Drawn twice: card-one-run.png for light pages, card-one-run-dark.png for dark
# pages. Every value is computed here from the data; the medians are those H1 uses (pvd_at, scripts/04-helpers.R).
# Saved through cairo: R's default PNG device on this Mac (quartz) adds an Apple colour profile (iCCP) and an eXIf
# chunk, which the site's image scan refuses (rule charts-in-hanji).
suppressPackageStartupMessages({library(data.table); library(ggplot2); library(gghanji)})
dt <- pvd_load(); b1 <- pvd_blocks(dt)[block == 1L]; runs <- pvd_runs(dt)
pick <- runs[closed == TRUE][order(coat_minutes)]
r <- runs[run_id == pick[["run_id"]][[ceiling(nrow(pick) / 2)]]]
x <- b1[row >= r[["row_start"]] & row <= r[["row_end"]]]
panels <- c("coated length (counter)", "set value", "ion-source current")
long <- melt(x[, list(t, a = item_length_ionsrc, b = setup_volt_ionsrc, c = curr_ionsrc)], id.vars = "t")
long[, panel := factor(panels[match(variable, c("a", "b", "c"))], levels = panels)]

# H1's two windows on this run: the minutes while the counter is within 900-1,100 and 3,900-4,100
win <- rbindlist(lapply(list(c(900, 1100), c(3900, 4100)), function(w) {
  y <- x[item_length_ionsrc >= w[[1L]] & item_length_ionsrc <= w[[2L]]]
  data.table(from = min(y[["t"]]), to = max(y[["t"]]), label = sprintf("counter %s-%s", format(w[[1L]], big.mark = ","), format(w[[2L]], big.mark = ",")),
             median = pvd_at(x, w[[1L]], w[[2L]]))
}))
med <- win[, list(t = from + (to - from) / 2, value = median, panel = factor(panels[[3L]], levels = panels),
                  text = sprintf("median %.1f", median))]
winc <- copy(win)[, panel := factor(panels[[3L]], levels = panels)]
winl <- win[, list(t = from + (to - from) / 2, label, panel = factor(panels[[1L]], levels = panels))]
span <- data.table(from = r[["t_start"]], to = r[["t_end"]], panel = factor(panels[[1L]], levels = panels),
                   y = max(x[["item_length_ionsrc"]]) * 1.12)

THEMES <- list(light = theme_hanji_light, dark = theme_hanji_dark)
GREY <- list(light = "grey45", dark = "#9A9A9A")
for (th in names(THEMES)) {
  BL <- hanji_color("blue", th); RD <- hanji_color("red", th); GR <- hanji_color("green", th); OR <- hanji_color("orange", th)
  p <- ggplot(long, aes(t, value)) +
    geom_rect(data = win, aes(xmin = from, xmax = to, ymin = -Inf, ymax = Inf), inherit.aes = FALSE, fill = OR, alpha = 0.18) +
    geom_point(size = 0.3, colour = BL) +
    geom_vline(xintercept = c(r[["t_start"]], r[["t_end"]]), colour = RD) +
    geom_vline(xintercept = r[["t_coat_start"]], colour = GR, linetype = 2) +
    geom_segment(data = span, aes(x = from, xend = to, y = y, yend = y), inherit.aes = FALSE, colour = GREY[[th]],
                 arrow = arrow(ends = "both", length = unit(2, "mm"))) +
    geom_text(data = span, aes(x = from + (to - from) / 2, y = y, label = "one run: from a counter reset to the next"),
              inherit.aes = FALSE, size = 3.4, vjust = -0.6, colour = GREY[[th]]) +
    geom_segment(data = winc, aes(x = from, xend = to, y = median, yend = median), inherit.aes = FALSE, colour = OR, linewidth = 0.9) +
    geom_text(data = med, aes(t, value, label = text), vjust = -0.9, size = 3.2, colour = OR) +
    geom_text(data = winl, aes(t, 0, label = label), inherit.aes = FALSE, vjust = 1.4, size = 3, colour = OR) +
    facet_wrap(~panel, ncol = 1, scales = "free_y") +
    scale_y_continuous(expand = expansion(mult = c(0.12, 0.22))) +
    scale_x_datetime(date_labels = "%H:%M") +
    labs(title = sprintf("One run, the one nearest the median span (run %d, %s)", r[["run_id"]], format(r[["t_start"]], "%Y-%m-%d")),
         subtitle = sprintf("Red: counter resets. Green dashed: the counter's first advance. Shaded: H1's two windows. One point per row; the counter reached %s.",
                            format(r[["len_max"]], big.mark = ",")),
         x = "time as written in the file", y = NULL)
  ggsave(sprintf("figures/card-one-run%s.png", if (th == "dark") "-dark" else ""), p + THEMES[[th]](base_size = 11) +
           theme(plot.title.position = "plot"), width = 10, height = 6.5, dpi = 110, type = "cairo")
}
