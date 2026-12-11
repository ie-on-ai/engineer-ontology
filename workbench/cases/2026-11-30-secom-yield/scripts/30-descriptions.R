# Described after the tests. Nothing here changes a rule or a verdict; every output is named after-*.
# Looked at once the verdicts of scripts/20-tests.R were written (H1 rejected at 0.546; H2 cannot tell at
# 0.600; H3 cannot tell at 0.042; H4 cannot tell at 0.115; knowing the period reached 0.621):
#   1. the held entities by week: how many, how many failed;
#   2. whether the supervised score and knowing the period rank the same entities: their rank
#      correlation on the held, and the supervised score's AUC within each held week with a fail;
#   3. how stable the supervised score's 40 signals are: the overlap between those chosen on all known
#      entities and those chosen on stand-in A's and B's fit windows.
local({
  options(secom.open_held = TRUE)
  h <- sc_hold(); hd <- h[side == "held"][order(order_in_time)]
  e <- fread("out/test-entities.csv")
  e[, week := format(as.POSIXct(hd[["time"]], tz = "UTC"), "%Y-W%V")]
  fwrite(e[, list(entities = .N, fails = sum(fail), fail_share = round(mean(fail), 4)), keyby = week], "out/after-held-by-week.csv")
  wk <- e[, list(fails = sum(fail), passes = sum(fail == 0L), auc_sup = if (sum(fail) > 0L && sum(fail == 0L) > 0L) round(sc_auc(sup, fail), 3) else NA_real_), keyby = week]
  fwrite(rbind(data.table(what = "rank correlation, supervised score and knowing the period (held)", value = round(stats::cor(e[["sup"]], e[["recent"]], method = "spearman"), 3)),
               data.table(what = "supervised AUC within weeks, fails-weighted mean", value = round(wk[!is.na(auc_sup), sum(auc_sup * fails) / sum(fails)], 3))), "out/after-sup-and-period.csv")
  fwrite(wk, "out/after-sup-by-week.csv")
  k <- h[side == "known"][order(order_in_time)]; Xk <- sc_features(k[["row"]]); yk <- sc_labels(k[["row"]])
  top <- function(Xf, yf) { pr <- sc_prepare(Xf, yf); A <- sc_apply(pr, Xf); s <- apply(A, 2, stats::sd); A <- A[, s > 0, drop = FALSE]
    tt <- apply(A, 2, function(v) { a <- v[yf == 1L]; b <- v[yf == 0L]; (mean(a) - mean(b)) / sqrt(stats::var(a) / length(a) + stats::var(b) / length(b)) })
    tt[!is.finite(tt)] <- 0; names(tt)[order(-abs(tt))[seq_len(SC_TOP)]] }
  t_all <- top(Xk, yk); t_a <- top(Xk[1:348, , drop = FALSE], yk[1:348]); t_b <- top(Xk[1:696, , drop = FALSE], yk[1:696])
  fwrite(data.table(pair = c("all known and stand-in A's fit window", "all known and stand-in B's fit window", "stand-in A's and B's fit windows"),
                    shared_of_40 = c(length(intersect(t_all, t_a)), length(intersect(t_all, t_b)), length(intersect(t_a, t_b)))), "out/after-sup-signal-overlap.csv")
})
