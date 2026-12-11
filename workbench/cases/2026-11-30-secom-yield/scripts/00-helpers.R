# Functions shared by the rehearsal and the test (no entity is read when this file is sourced). The PCA
# model, its limits and the per-signal rival are in R/pca.R.

# ---- preparing the signals ----
# from the fit window: keep the signals that vary among its passing entities and are missing in at most
# SC_MAX_MISSING of its entities; fill a missing value with the passing entities' median
SC_MAX_MISSING <- 0.5
sc_prepare <- function(Xfit, yfit) {
  p <- Xfit[yfit == 0L, , drop = FALSE]
  keep <- colMeans(is.na(Xfit)) <= SC_MAX_MISSING & apply(p, 2, function(v) length(unique(v[!is.na(v)])) > 1L)
  med <- apply(p[, keep, drop = FALSE], 2, stats::median, na.rm = TRUE)
  list(keep = keep, med = med)
}
sc_apply <- function(pr, X) {
  Z <- X[, pr[["keep"]], drop = FALSE]
  for (j in seq_len(ncol(Z))) { w <- is.na(Z[, j]); if (any(w)) Z[w, j] <- pr[["med"]][[j]] }
  Z
}

# ---- scores ----
# PCA of the fit window's passing entities (components to SC_VAR_KEPT of the variance, Q's limit from 10
# folds); an entity's score is how far it sits beyond the nearer of its limits: the larger of T2 over its
# limit and Q over its limit; flagged when that passes 1
SC_VAR_KEPT <- 0.70; SC_ALPHA <- 0.01; SC_FOLDS <- 10L; SC_RECENT <- 50L
sc_pca_scores <- function(Xfit, yfit, Xnew) {
  pr <- sc_prepare(Xfit, yfit); A <- sc_apply(pr, Xfit[yfit == 0L, , drop = FALSE]); B <- sc_apply(pr, Xnew)
  lim <- ea_pca_limits(A, SC_VAR_KEPT, SC_ALPHA, folds = SC_FOLDS); sc <- ea_pca_score(lim[["model"]], B)
  data.frame(t2 = sc[["t2"]], q = sc[["q"]], score = pmax(sc[["t2"]] / lim[["t2"]], sc[["q"]] / lim[["q"]]), components = lim[["model"]][["a"]], signals = sum(pr[["keep"]]))
}
# the per-signal rival: the largest standardised distance, its limit calibrated from 10 folds of the fit
# window's passing entities; score = distance over limit
sc_uni_scores <- function(Xfit, yfit, Xnew) {
  pr <- sc_prepare(Xfit, yfit); A <- sc_apply(pr, Xfit[yfit == 0L, , drop = FALSE]); B <- sc_apply(pr, Xnew)
  u <- ea_uni_limit_cv(A, SC_ALPHA, folds = SC_FOLDS)
  ea_uni_score(u, B) / u[["limit"]]
}
# knowing the period: each entity's score is the fail share among the SC_RECENT entities tested just
# before it (labels of earlier entities only)
sc_recent_rate <- function(y_all, idx) vapply(idx, function(i) mean(y_all[max(1L, i - SC_RECENT):(i - 1L)]), 1)
# area under the curve: the chance a fail scores above a pass (ties count half)
sc_auc <- function(score, y) { r <- rank(score); n1 <- sum(y == 1L); n0 <- sum(y == 0L); (sum(r[y == 1L]) - n1 * (n1 + 1) / 2) / (n1 * n0) }

# ---- the supervised score (the published kind) ----
# on the fit window: each kept signal's Welch t between fails and passes; the SC_TOP signals with the
# largest |t|; an entity's score is the sum over them of t times its standardised value (a signal-to-noise
# weighting, close to the published baselines' t-test and signal-to-noise selection with a simple
# classifier)
SC_TOP <- 40L
sc_sup_scores <- function(Xfit, yfit, Xnew, top = SC_TOP) {
  pr <- sc_prepare(Xfit, yfit); A <- sc_apply(pr, Xfit); B <- sc_apply(pr, Xnew)
  mu <- colMeans(A); s <- apply(A, 2, stats::sd); ok <- is.finite(s) & s > 0
  A <- A[, ok, drop = FALSE]; B <- B[, ok, drop = FALSE]; mu <- mu[ok]; s <- s[ok]
  tt <- apply(A, 2, function(v) { a <- v[yfit == 1L]; b <- v[yfit == 0L]; (mean(a) - mean(b)) / sqrt(stats::var(a) / length(a) + stats::var(b) / length(b)) })
  tt[!is.finite(tt)] <- 0; j <- order(-abs(tt))[seq_len(min(top, length(tt)))]
  as.vector(sweep(sweep(B[, j, drop = FALSE], 2, mu[j]), 2, s[j], "/") %*% tt[j])
}
# random k-fold cross-validation of the supervised score over some entities (times mixed), seeded
sc_sup_random_cv <- function(X, y, k = 10L, seed = 1L) {
  set.seed(seed); fo <- sample(rep(seq_len(k), length.out = length(y))); sc <- numeric(length(y))
  for (i in seq_len(k)) { te <- which(fo == i); sc[te] <- sc_sup_scores(X[-te, , drop = FALSE], y[-te], X[te, , drop = FALSE]) }
  sc
}
