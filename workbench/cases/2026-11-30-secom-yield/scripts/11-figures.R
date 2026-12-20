# Figures for the checkpoint (known entities only):
#   a. the known entities by week: how many were tested, and the share that failed;
#   b. the rehearsal's areas under the curve: each method on each stand-in, and the supervised score
#      validated three ways, with chance (0.5) marked.
suppressPackageStartupMessages({library(ggplot2); library(gghanji)})
local({
  lc <- Sys.getlocale("LC_TIME"); invisible(Sys.setlocale("LC_TIME", "C")); on.exit(invisible(Sys.setlocale("LC_TIME", lc)))
  theme_set(theme_hanji_light(base_size = 10) + theme(plot.title.position = "plot"))
  w <- fread("out/census-fails-by-week.csv")
  p <- ggplot(w, aes(week, fail_share)) + geom_col(fill = hanji_color("orange"), width = 0.7) + geom_text(aes(label = paste0(fails, "/", entities)), vjust = -0.4, size = 2.6) +
    scale_y_continuous(labels = function(v) paste0(round(100 * v), "%")) +
    labs(title = "a. The known entities by week: the share that failed line test", subtitle = "Each bar's label: fails / entities tested that week (19 July to 23 September 2008).", x = "ISO week", y = "Failed") +
    theme(axis.text.x = element_text(angle = 45, hjust = 1))
  ggsave("figures/a-fails-by-week.png", p, width = 9, height = 4, dpi = 150, bg = "transparent")
  s <- fread("out/rehearsal-summary.csv"); v <- fread("out/rehearsal-validation.csv")
  d <- rbind(s[, list(what = paste0("PCA monitor, stand-in ", stand_in), auc = auc_pca, lo = auc_pca_q025, hi = auc_pca_q975)],
             s[, list(what = paste0("supervised score, stand-in ", stand_in), auc = auc_sup, lo = auc_sup_q025, hi = auc_sup_q975)],
             s[, list(what = paste0("per-signal limit, stand-in ", stand_in), auc = auc_uni, lo = NA_real_, hi = NA_real_)],
             s[, list(what = paste0("knowing the period, stand-in ", stand_in), auc = auc_recent, lo = NA_real_, hi = NA_real_)],
             data.table(what = c("supervised score, random ten-fold (times mixed)", "supervised score, forward through time (blocks)"), auc = v[["auc"]][1:2], lo = NA_real_, hi = NA_real_))
  d[, what := factor(what, levels = rev(what))]
  q <- ggplot(d, aes(auc, what)) + geom_vline(xintercept = 0.5, colour = "grey50", linetype = "dashed") + geom_errorbar(aes(xmin = lo, xmax = hi), width = 0.2, orientation = "y", colour = "grey60", na.rm = TRUE) +
    geom_point(size = 2.2, colour = hanji_color("blue")) +
    labs(title = "b. The rehearsal: how well each score tells a later fail from a pass", subtitle = "Area under the curve (0.5: no better than chance); bars: 2.5% to 97.5% of 2,000 redraws of the judged entities.", x = "AUC", y = NULL)
  ggsave("figures/b-rehearsal.png", q, width = 9, height = 4.5, dpi = 150, bg = "transparent")
})
