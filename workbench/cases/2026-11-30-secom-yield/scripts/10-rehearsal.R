# Rehearsal on the known entities only, with the functions the test will use. The test fits on the 1,044
# known entities and judges the 523 held; its stand-ins here, in time order within the known:
#   A. fit on entities 1 to 348, judge 349 to 696;
#   B. fit on entities 1 to 696, judge 697 to 1,044 (the test's proportions).
# For each: the area under the curve (fails against passes) of the PCA score, of the per-signal score, of
# the supervised score (the published kind) and of knowing the period (the fail share among the 50
# entities before); the shares of fails and of passes flagged at the PCA's 1% limits and at the
# per-signal limit; how the AUCs move when the judged entities are drawn again (2,000 times); the PCA's
# AUC at other shares of variance kept (0.5 to 0.9) and with each window centred on its own median.
# Also the supervised score validated three ways over all known entities: random ten-fold
# cross-validation (times mixed, as published; and over 20 seeds), ten consecutive blocks each judged by a fit on the blocks
# before it, and the two stand-ins.
SC_SEED <- 20261130L
local({
  h <- sc_hold(); k <- h[side == "known"][order(order_in_time)]
  X <- sc_features(k[["row"]]); y <- sc_labels(k[["row"]])
  stand <- list(A = list(fit = 1:348, judge = 349:696), B = list(fit = 1:696, judge = 697:1044))
  out <- list(); per <- list()
  for (nm in names(stand)) {
    f <- stand[[nm]][["fit"]]; j <- stand[[nm]][["judge"]]
    ps <- sc_pca_scores(X[f, , drop = FALSE], y[f], X[j, , drop = FALSE]); us <- sc_uni_scores(X[f, , drop = FALSE], y[f], X[j, , drop = FALSE]); rr <- sc_recent_rate(y, j)
    ss <- sc_sup_scores(X[f, , drop = FALSE], y[f], X[j, , drop = FALSE])
    yj <- y[j]
    per[[nm]] <- data.table(stand_in = nm, position = j, fail = yj, pca = ps[["score"]], t2 = ps[["t2"]], q = ps[["q"]], uni = us, sup = ss, recent = rr)
    set.seed(SC_SEED)
    bt <- t(vapply(1:2000, function(b) { i <- sample(length(yj), replace = TRUE); if (length(unique(yj[i])) < 2L) return(c(NA, NA, NA, NA)); c(sc_auc(ps[["score"]][i], yj[i]), sc_auc(us[i], yj[i]), sc_auc(rr[i], yj[i]), sc_auc(ss[i], yj[i])) }, c(0, 0, 0, 0)))
    out[[nm]] <- data.table(stand_in = nm, fit = paste(range(f), collapse = "-"), judged = paste(range(j), collapse = "-"), fails = sum(yj), passes = sum(yj == 0L),
                            components = ps[["components"]][[1L]], signals = ps[["signals"]][[1L]],
                            auc_pca = round(sc_auc(ps[["score"]], yj), 3), auc_pca_q025 = round(quantile(bt[, 1], 0.025, na.rm = TRUE), 3), auc_pca_q975 = round(quantile(bt[, 1], 0.975, na.rm = TRUE), 3),
                            auc_uni = round(sc_auc(us, yj), 3), auc_recent = round(sc_auc(rr, yj), 3),
                            auc_sup = round(sc_auc(ss, yj), 3), auc_sup_q025 = round(quantile(bt[, 4], 0.025, na.rm = TRUE), 3), auc_sup_q975 = round(quantile(bt[, 4], 0.975, na.rm = TRUE), 3),
                            pca_minus_recent = round(sc_auc(ps[["score"]], yj) - sc_auc(rr, yj), 3), pca_minus_recent_q025 = round(quantile(bt[, 1] - bt[, 3], 0.025, na.rm = TRUE), 3), pca_minus_recent_q975 = round(quantile(bt[, 1] - bt[, 3], 0.975, na.rm = TRUE), 3),
                            fails_flagged_pca = sum(ps[["score"]] > 1 & yj == 1L), passes_flagged_pca = sum(ps[["score"]] > 1 & yj == 0L),
                            fails_flagged_uni = sum(us > 1 & yj == 1L), passes_flagged_uni = sum(us > 1 & yj == 0L))
  }
  fwrite(rbindlist(out), "out/rehearsal-summary.csv")
  fwrite(rbindlist(per)[, lapply(.SD, function(v) if (is.numeric(v)) round(v, 4) else v)], "out/rehearsal-entities.csv")
  # the supervised score validated three ways
  rc <- sc_sup_random_cv(X, y, 10L, SC_SEED)
  bl <- cut(seq_along(y), 10, labels = FALSE); fw <- rep(NA_real_, length(y))
  for (b in 2:10) { te <- which(bl == b); tr <- which(bl < b); fw[te] <- sc_sup_scores(X[tr, , drop = FALSE], y[tr], X[te, , drop = FALSE]) }
  so <- rbindlist(out)
  fwrite(data.table(validation = c("random ten-fold over all 1,044 known (times mixed)", "forward: blocks 2 to 10, each fitted on the blocks before", "stand-in A (fit 1-348, judge 349-696)", "stand-in B (fit 1-696, judge 697-1,044)"),
                    judged_fails = c(sum(y), sum(y[bl > 1]), so[stand_in == "A", fails], so[stand_in == "B", fails]),
                    auc = round(c(sc_auc(rc, y), sc_auc(fw[bl > 1], y[bl > 1]), so[stand_in == "A", auc_sup], so[stand_in == "B", auc_sup]), 3)), "out/rehearsal-validation.csv")
  # H3's number on each stand-in: the random cross-validation's AUC minus the stand-in's
  fwrite(data.table(stand_in = so[["stand_in"]], random_cv_auc = round(sc_auc(rc, y), 3), stand_in_auc = so[["auc_sup"]])[, h3_number := round(random_cv_auc - stand_in_auc, 3)], "out/rehearsal-h3.csv")
  # how much the random cross-validation moves with its random split: 20 seeds
  rs <- vapply(SC_SEED + 0:19, function(sd) sc_auc(sc_sup_random_cv(X, y, 10L, sd), y), 1)
  fwrite(data.table(seeds = length(rs), auc_min = round(min(rs), 3), auc_median = round(stats::median(rs), 3), auc_max = round(max(rs), 3)), "out/rehearsal-random-cv-seeds.csv")
  # the PCA with each window centred on its own median
  fwrite(rbindlist(lapply(names(stand), function(nm) { f <- stand[[nm]][["fit"]]; j <- stand[[nm]][["judge"]]
    pr <- sc_prepare(X[f, , drop = FALSE], y[f]); Af <- sc_apply(pr, X[f, , drop = FALSE]); Aj <- sc_apply(pr, X[j, , drop = FALSE])
    Af <- sweep(Af, 2, apply(Af, 2, stats::median)); Aj <- sweep(Aj, 2, apply(Aj, 2, stats::median))
    lim <- ea_pca_limits(Af[y[f] == 0L, , drop = FALSE], SC_VAR_KEPT, SC_ALPHA, folds = SC_FOLDS); sc <- ea_pca_score(lim[["model"]], Aj); s2 <- pmax(sc[["t2"]] / lim[["t2"]], sc[["q"]] / lim[["q"]])
    data.table(stand_in = nm, auc_pca_centred = round(sc_auc(s2, y[j]), 3), passes_flagged = sum(s2 > 1 & y[j] == 0L), passes = sum(y[j] == 0L), fails_flagged = sum(s2 > 1 & y[j] == 1L), fails = sum(y[j] == 1L)) })),
         "out/rehearsal-pca-centred.csv")
  fwrite(rbindlist(lapply(c(0.5, 0.6, 0.7, 0.8, 0.9), function(v) rbindlist(lapply(names(stand), function(nm) { f <- stand[[nm]][["fit"]]; j <- stand[[nm]][["judge"]]
    old <- SC_VAR_KEPT; SC_VAR_KEPT <<- v; on.exit(SC_VAR_KEPT <<- old); ps <- sc_pca_scores(X[f, , drop = FALSE], y[f], X[j, , drop = FALSE])
    data.table(var_kept = v, stand_in = nm, components = ps[["components"]][[1L]], auc_pca = round(sc_auc(ps[["score"]], y[j]), 3)) })))), "out/rehearsal-components.csv")
})
