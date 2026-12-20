# Described after the tests, at the independent review's request. Nothing here changes a rule or a
# verdict; every output is named after-review-*.
#   1. the PCA monitor's share of passes flagged with no drift at all: the known entities in ten random
#      folds, each judged by a model of the other nine folds' passing entities; and on its own training
#      passes (what H4's lines should have been set beside);
#   2. how close H1 sits to its line: the PCA monitor's AUC on the held at other shares of variance kept,
#      and the spread of AUCs a score with no signal gives with these 27 fails among 523 (2,000 random
#      orders);
#   3. knowing the period: its AUC on the held at windows of 20, 50, 100 and 200 entities; the AUC of
#      "earlier means fail" (time alone) on the held; and the paired redraws of the supervised score's AUC
#      minus knowing the period's;
#   4. why random cross-validation looks better on the known: the random ten-fold supervised score's rank
#      correlation with test time, the AUC of time alone on the known, and that score's AUC within weeks.
local({
  options(secom.open_held = TRUE)
  h <- sc_hold(); k <- h[side == "known"][order(order_in_time)]; hd <- h[side == "held"][order(order_in_time)]
  Xk <- sc_features(k[["row"]]); yk <- sc_labels(k[["row"]]); Xh <- sc_features(hd[["row"]]); yh <- sc_labels(hd[["row"]])
  # 1. no-drift share of passes flagged
  set.seed(SC_SEED); fo <- sample(rep(1:10, length.out = length(yk))); fl <- rep(NA, length(yk))
  for (i in 1:10) { te <- which(fo == i); tr <- which(fo != i); fl[te] <- sc_pca_scores(Xk[tr, , drop = FALSE], yk[tr], Xk[te, , drop = FALSE])[["score"]] > 1 }
  own <- sc_pca_scores(Xk, yk, Xk[yk == 0L, , drop = FALSE])[["score"]] > 1
  fwrite(data.table(what = c("known passes, random ten folds (no drift)", "known passes, scored by their own model", "held passes (H4)"),
                    passes = c(sum(yk == 0L), sum(yk == 0L), sum(yh == 0L)), flagged = c(sum(fl[yk == 0L]), sum(own), fread("out/test-summary.csv")[["passes_flagged_pca"]]))[, share := round(flagged / passes, 3)],
         "out/after-review-h4-baseline.csv")
  # 2. H1 near its line
  vk <- rbindlist(lapply(c(0.5, 0.6, 0.7, 0.8, 0.9), function(v) { old <- SC_VAR_KEPT; SC_VAR_KEPT <<- v; on.exit(SC_VAR_KEPT <<- old)
    data.table(var_kept = v, auc_pca = round(sc_auc(sc_pca_scores(Xk, yk, Xh)[["score"]], yh), 3)) }))
  set.seed(SC_SEED + 1L); nul <- vapply(1:2000, function(b) sc_auc(stats::runif(length(yh)), yh), 1)
  fwrite(rbind(vk[, list(what = paste0("PCA monitor, variance kept ", var_kept), value = auc_pca)],
               data.table(what = c("no signal, 2.5% of 2,000", "no signal, 97.5% of 2,000"), value = round(stats::quantile(nul, c(0.025, 0.975)), 3))), "out/after-review-h1.csv")
  # 3. knowing the period
  y_all <- c(yk, yh); idx <- length(yk) + seq_along(yh)
  win <- vapply(c(20L, 50L, 100L, 200L), function(wd) { old <- SC_RECENT; SC_RECENT <<- wd; on.exit(SC_RECENT <<- old); sc_auc(sc_recent_rate(y_all, idx), yh) }, 1)
  e <- fread("out/test-entities.csv")
  set.seed(SC_SEED + 2L); gap <- vapply(1:2000, function(b) { i <- sample(length(yh), replace = TRUE); sc_auc(e[["sup"]][i], yh[i]) - sc_auc(e[["recent"]][i], yh[i]) }, 1)
  fwrite(rbind(data.table(what = paste0("knowing the period, window ", c(20, 50, 100, 200)), value = round(win, 3)),
               data.table(what = c("time alone (earlier means fail), held", "supervised minus knowing the period, 2.5% of 2,000", "supervised minus knowing the period, 97.5% of 2,000"),
                          value = round(c(sc_auc(-seq_along(yh), yh), stats::quantile(gap, c(0.025, 0.975))), 3))), "out/after-review-period.csv")
  # 4. random cross-validation and time
  rc <- sc_sup_random_cv(Xk, yk, 10L, SC_SEED)
  wk <- format(as.POSIXct(k[["time"]], tz = "UTC"), "%Y-W%V")
  ww <- data.table(wk, rc, yk)[, if (sum(yk) > 0L && sum(yk == 0L) > 0L) list(auc = sc_auc(rc, yk), fails = sum(yk)), by = wk]
  fwrite(data.table(what = c("random ten-fold score: rank correlation with test time (known)", "time alone (earlier means fail), known", "random ten-fold score, AUC within weeks (fails-weighted)"),
                    value = round(c(stats::cor(rc, seq_along(rc), method = "spearman"), sc_auc(-seq_along(yk), yk), ww[, sum(auc * fails) / sum(fails)]), 3)), "out/after-review-random-cv.csv")
})
