# Tests of H1 to H4. Written and run after the rules were committed (45507f5, completed in c4d6257). This
# is the first script that reads a held entity's signals or label.
#
# Rules, as committed in checkpoint.md and case.json. Every score fitted on the 1,044 known entities and
# judging the 523 held (scripts/00-helpers.R, R/pca.R).
#   H1. AUC of the PCA monitor's score on the held. Supported at 0.62 or more; rejected at 0.55 or less.
#   H2. AUC of the supervised score on the held. Supported at 0.62 or more; rejected at 0.55 or less.
#   H3. 0.642 (the supervised score's random ten-fold AUC over the known) minus H2's AUC. Supported at
#       0.07 or more; rejected at 0 or less.
#   H4. Share of held passing entities the PCA monitor flags. Supported at 0.20 or more; rejected at 0.05
#       or less.
#   Also reported, not deciding: the per-signal limit's and knowing the period's AUCs, each AUC redrawn
#   (2,000 times), the share of fails flagged.
# Stand-in B (the test's proportions) is scored again first and must give the rehearsal's numbers exactly.
SC_RANDOM_CV_AUC <- 0.642
local({
  h <- sc_hold(); k <- h[side == "known"][order(order_in_time)]
  Xk <- sc_features(k[["row"]]); yk <- sc_labels(k[["row"]])
  f <- 1:696; j <- 697:1044
  ps <- sc_pca_scores(Xk[f, , drop = FALSE], yk[f], Xk[j, , drop = FALSE]); ss <- sc_sup_scores(Xk[f, , drop = FALSE], yk[f], Xk[j, , drop = FALSE])
  ref <- fread("out/rehearsal-summary.csv")[stand_in == "B"]
  ok <- isTRUE(all.equal(c(round(sc_auc(ps[["score"]], yk[j]), 3), round(sc_auc(ss, yk[j]), 3), sum(ps[["score"]] > 1 & yk[j] == 0L)), c(ref[["auc_pca"]], ref[["auc_sup"]], ref[["passes_flagged_pca"]])))
  fwrite(data.table(check = "stand-in B: PCA AUC, supervised AUC, passes flagged", matches = ok), "out/test-matches-rehearsal.csv")
  if (!ok) stop("stand-in B does not give the rehearsal's numbers")

  # ---- held back: read from here on ----
  options(secom.open_held = TRUE)
  hd <- h[side == "held"][order(order_in_time)]
  Xh <- sc_features(hd[["row"]]); yh <- sc_labels(hd[["row"]])
  fwrite(data.table(held = length(yh), fails = sum(yh), passes = sum(yh == 0L), first = hd[["time"]][[1L]], last = hd[["time"]][[nrow(hd)]]), "out/test-held.csv")
  ps <- sc_pca_scores(Xk, yk, Xh); ss <- sc_sup_scores(Xk, yk, Xh); us <- sc_uni_scores(Xk, yk, Xh)
  y_all <- c(yk, yh); rr <- sc_recent_rate(y_all, length(yk) + seq_along(yh))
  sc <- data.table(order_in_time = hd[["order_in_time"]], fail = yh, pca = ps[["score"]], t2 = ps[["t2"]], q = ps[["q"]], sup = ss, uni = us, recent = rr)
  fwrite(sc[, lapply(.SD, function(v) if (is.numeric(v)) round(v, 4) else v)], "out/test-entities.csv")
  set.seed(SC_SEED)
  bt <- t(vapply(1:2000, function(b) { i <- sample(length(yh), replace = TRUE); c(sc_auc(sc[["pca"]][i], yh[i]), sc_auc(sc[["sup"]][i], yh[i]), sc_auc(sc[["uni"]][i], yh[i]), sc_auc(sc[["recent"]][i], yh[i])) }, c(0, 0, 0, 0)))
  aucs <- c(pca = sc_auc(sc[["pca"]], yh), sup = sc_auc(sc[["sup"]], yh), uni = sc_auc(sc[["uni"]], yh), recent = sc_auc(sc[["recent"]], yh))
  fwrite(data.table(score = c("PCA monitor", "supervised score", "per-signal limit", "knowing the period"), auc = round(aucs, 3),
                    q025 = round(apply(bt, 2, stats::quantile, 0.025), 3), q975 = round(apply(bt, 2, stats::quantile, 0.975), 3)), "out/test-auc.csv")
  fwrite(data.table(components = ps[["components"]][[1L]], signals = ps[["signals"]][[1L]], fails = sum(yh), fails_flagged_pca = sum(sc[["pca"]] > 1 & yh == 1L), passes = sum(yh == 0L),
                    passes_flagged_pca = sum(sc[["pca"]] > 1 & yh == 0L), fails_flagged_uni = sum(sc[["uni"]] > 1 & yh == 1L), passes_flagged_uni = sum(sc[["uni"]] > 1 & yh == 0L)), "out/test-summary.csv")
  h1 <- round(aucs[["pca"]], 3); h2 <- round(aucs[["sup"]], 3); h3 <- round(SC_RANDOM_CV_AUC - aucs[["sup"]], 3); h4 <- round(mean(sc[["pca"]][yh == 0L] > 1), 3)
  up <- function(v, hi, lo) if (v >= hi) "supported" else if (v <= lo) "rejected" else "cannot_tell"
  v1 <- up(h1, 0.62, 0.55); v2 <- up(h2, 0.62, 0.55); v3 <- up(h3, 0.07, 0); v4 <- up(h4, 0.20, 0.05)
  ea_write_verdict("H1", v1, h1, sprintf("AUC %.3f of the PCA monitor on %d held entities (%d fails; redraws %.3f to %.3f; supported at 0.62 or more, rejected at 0.55 or less)", h1, length(yh), sum(yh), quantile(bt[, 1], 0.025), quantile(bt[, 1], 0.975)))
  ea_write_verdict("H2", v2, h2, sprintf("AUC %.3f of the supervised score on the held entities (redraws %.3f to %.3f; supported at 0.62 or more, rejected at 0.55 or less)", h2, quantile(bt[, 2], 0.025), quantile(bt[, 2], 0.975)))
  ea_write_verdict("H3", v3, h3, sprintf("0.642 (random ten-fold over the known) minus %.3f (held) = %.3f (supported at 0.07 or more, rejected at 0 or less)", aucs[["sup"]], h3))
  ea_write_verdict("H4", v4, h4, sprintf("%d of %d held passing entities flagged by the PCA monitor, %.3f (supported at 0.20 or more, rejected at 0.05 or less)", sum(sc[["pca"]][yh == 0L] > 1), sum(yh == 0L), h4))
  fwrite(data.table(hypothesis = paste0("H", 1:4), number = c(h1, h2, h3, h4), verdict = c(v1, v2, v3, v4)), "out/test-numbers.csv")
})
