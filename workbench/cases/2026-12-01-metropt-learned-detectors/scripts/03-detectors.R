# The detectors, the rival and the judging (functions only; nothing is read when this file is sourced).
#
# Detectors, each fitted on normal hours only and scoring every hour: an isolation forest (isotree; a point
# that random cuts isolate in few steps is unusual) and an autoencoder (PyTorch, py/autoencoder.py; a small
# network trained to reproduce normal hours through a narrow middle layer; an hour it reproduces badly is
# unusual). Both get the same matrix: the inputs, missing values (a state absent in the hour) set to the
# training median, then centred on the training median and divided by the training interquartile range (the
# standard deviation where that is zero, 1 where both are).
# Training hours in time order: the first 80% fit the detector, the last 20% set its alert line, the q-th
# quantile of their scores (q fixed in the rehearsal, before the test).
# Rival: the 2020 case's hourly watch on the share of time under load (H4), copied unchanged.
# Alerts and judging as the 2020 case's H4: a sustained alert is two usable hours in a row both alerting,
# dated at its first hour.
mp_matrix <- function(H, cols, ref) {
  X <- as.matrix(H[, cols, with = FALSE]); R <- as.matrix(ref[, cols, with = FALSE])
  med <- apply(R, 2L, stats::median, na.rm = TRUE)
  sc <- apply(R, 2L, function(v) { i <- stats::IQR(v, na.rm = TRUE); if (i > 0) i else { s <- stats::sd(v, na.rm = TRUE); if (is.finite(s) && s > 0) s else 1 } })
  for (j in seq_along(cols)) { v <- X[, j]; v[is.na(v)] <- med[[j]]; X[, j] <- (v - med[[j]]) / sc[[j]] }
  X
}
MP_SEED <- 20261201L
mp_iforest <- function(Xfit, Xs) {
  m <- isotree::isolation.forest(Xfit, ntrees = 500L, nthreads = 1L, seed = MP_SEED)
  lapply(Xs, function(X) as.numeric(stats::predict(m, X, type = "score")))
}
MP_PY <- normalizePath("py", mustWork = FALSE)
mp_autoencoder <- function(Xfit, Xs) {
  d <- tempfile("ae-", tmpdir = mp_cache()); dir.create(d)
  on.exit(unlink(d, recursive = TRUE), add = TRUE)
  wr <- function(X, nm) { writeBin(as.vector(t(X)), file.path(d, paste0(nm, ".f32")), size = 4L, endian = "little"); c(nm, nrow(X), ncol(X)) }
  sh <- rbind(wr(Xfit, "fit"), do.call(rbind, lapply(seq_along(Xs), function(i) wr(Xs[[i]], paste0("x", i)))))
  fwrite(data.table(name = sh[, 1L], rows = as.integer(sh[, 2L]), cols = as.integer(sh[, 3L])), file.path(d, "shapes.csv"))
  venv <- file.path(mp_cache(), "venv")
  args <- c("run", "--quiet", "--frozen", "--project", shQuote(MP_PY), "python", "-I", shQuote(file.path(MP_PY, "autoencoder.py")), shQuote(d), as.character(MP_SEED))
  st <- system2("uv", args, env = paste0("UV_PROJECT_ENVIRONMENT=", shQuote(venv)))
  if (!identical(st, 0L)) stop("autoencoder.py failed with status ", st)
  lapply(seq_along(Xs), function(i) readBin(file.path(d, paste0("x", i, ".score.f32")), "numeric", n = nrow(Xs[[i]]), size = 4L, endian = "little"))
}
# fit on the training hours (time order: first 80% fit, last 20% set the line) and score the given tables;
# returns the validation scores (for the line) and each target's scores
mp_detect <- function(train, targets, inputs, kind) {
  cols <- MP_INPUTS[[inputs]]; train <- train[order(hour)]
  n_fit <- floor(0.8 * nrow(train)); fit <- train[seq_len(n_fit)]; val <- train[-seq_len(n_fit)]
  Xs <- c(list(mp_matrix(val, cols, fit)), lapply(targets, mp_matrix, cols = cols, ref = fit))
  Xfit <- mp_matrix(fit, cols, fit)
  sc <- if (kind == "iforest") mp_iforest(Xfit, Xs) else mp_autoencoder(Xfit, Xs)
  list(val = sc[[1L]], scores = sc[-1L])
}
mp_line <- function(val, q) as.numeric(stats::quantile(val, q, type = 7))
mp_sustain <- function(hour, alert, usable) {
  o <- order(hour); hour <- hour[o]; alert <- alert[o]; usable <- usable[o]; n <- length(hour)
  start <- in_s <- rep(FALSE, n)
  for (i in seq_len(n)[-1L]) if (usable[[i]] && usable[[i - 1L]] && isTRUE(alert[[i]]) && isTRUE(alert[[i - 1L]]) && hour[[i - 1L]] == hour[[i]] - 1L) {
    if (!in_s[[i - 1L]]) start[[i - 1L]] <- TRUE
    in_s[c(i - 1L, i)] <- TRUE
  }
  data.table(hour = hour, alert = alert, usable = usable, sustained_start = start, in_sustained = in_s)
}
mpt_watch_hourly <- function(hour, value, usable, lookback = 168L, min_n = 72L, mad_floor = 0.01) {
  o <- order(hour); hour <- hour[o]; value <- value[o]; usable <- usable[o]; n <- length(hour)
  alert <- rep(NA, n); th <- rep(NA_real_, n); nb <- rep(NA_integer_, n); in_sust <- rep(FALSE, n); start <- rep(FALSE, n)
  for (i in seq_len(n)) {
    if (!usable[[i]]) next
    j <- which(hour < hour[[i]] & hour >= hour[[i]] - lookback & usable & !in_sust)
    nb[[i]] <- length(j)
    if (length(j) < min_n) next
    th[[i]] <- median(value[j]) + 3 * max(mad(value[j]), mad_floor)
    alert[[i]] <- value[[i]] > th[[i]]
    if (isTRUE(alert[[i]]) && i > 1L && hour[[i - 1L]] == hour[[i]] - 1L && isTRUE(alert[[i - 1L]])) {
      if (!in_sust[[i - 1L]]) start[[i - 1L]] <- TRUE
      in_sust[c(i - 1L, i)] <- TRUE
    }
  }
  data.table(hour = hour, value = value, usable = usable, baseline_hours = nb, threshold = th, alert = alert, sustained_start = start, in_sustained = in_sust)
}
# hours too near a reported failure: from 7 days before its start to 7 days after its end or its maintenance
mp_near <- function(hour, ev) {
  tt <- hour * 3600
  Reduce(`|`, lapply(seq_len(nrow(ev)), function(i) {
    b <- if ("maintenance_as_read" %in% names(ev) && !is.na(ev[["maintenance_as_read"]][[i]])) max(ev[["end"]][[i]], ev[["maintenance_as_read"]][[i]]) else ev[["end"]][[i]]
    tt >= as.numeric(ev[["start"]][[i]]) - 7 * 86400 & tt <= as.numeric(b) + 7 * 86400
  }), FALSE)
}
# a day's share of recorded time under load; high days (40% or more, the 2020 case's line) are left out of
# every fit, reported or not
mp_day <- function(hour) as.IDate(as.POSIXct(hour * 3600, origin = "1970-01-01", tz = "UTC"))
mp_high_days <- function(H) H[, list(share = sum(share_load * recorded_s) / sum(recorded_s)), by = list(day = mp_day(hour))][share >= 0.40]
# the hours a detector is fitted on: usable, not near a reported failure, not on a high day, before a cut
mp_fit_hours <- function(H, ev, before = Inf) H[usable == TRUE & hour < before & !mp_near(hour, ev) & !(mp_day(hour) %in% mp_high_days(H)[["day"]])]
# quiet days: usable days more than 7 days from any reported window (and maintenance date, where given)
mp_quiet_days <- function(H, ev) {
  d <- H[, list(judged = sum(!is.na(alert))), keyby = list(day = as.IDate(as.POSIXct(hour * 3600, origin = "1970-01-01", tz = "UTC")))]
  near <- unique(unlist(lapply(seq_len(nrow(ev)), function(i) {
    a <- as.IDate(ev[["start"]][[i]]) - 7L; b <- as.IDate(if ("maintenance_as_read" %in% names(ev) && !is.na(ev[["maintenance_as_read"]][[i]])) max(ev[["end"]][[i]], ev[["maintenance_as_read"]][[i]]) else ev[["end"]][[i]]) + 7L
    as.integer(seq(a, b, by = 1L))
  })))
  d[!(as.integer(day) %in% near) & judged >= 12L]
}
# judge one method's hourly alerts (columns hour, usable, alert, sustained_start, in_sustained) against events
mp_judge <- function(W, ev) {
  ss <- W[sustained_start == TRUE]; s0 <- as.numeric(ev[["start"]]); s1 <- as.numeric(ev[["end"]])
  by_f <- rbindlist(lapply(seq_len(nrow(ev)), function(i) {
    pre <- ss[hour * 3600 >= s0[[i]] - 24 * 3600 & (hour + 2L) * 3600 <= s0[[i]]]
    pre2 <- ss[hour * 3600 >= s0[[i]] - 24 * 3600 & (hour + 2L) * 3600 <= s0[[i]] - 2 * 3600]
    inw <- W[in_sustained == TRUE & (hour + 1L) * 3600 > s0[[i]] & hour * 3600 <= s1[[i]]]
    jud <- W[hour * 3600 >= s0[[i]] - 24 * 3600 & (hour + 1L) * 3600 <= s0[[i]]]
    data.table(failure = i, judged_hours_before = sum(!is.na(jud[["alert"]])), warned_24h = nrow(pre) > 0L, warned_2h_ahead = nrow(pre2) > 0L,
               earliest_hours_before = if (nrow(pre)) round((s0[[i]] - min(pre[["hour"]]) * 3600) / 3600, 1) else NA_real_, detected_in_window = nrow(inw) > 0L)
  }))
  q <- mp_quiet_days(W, ev); W[, day := as.IDate(as.POSIXct(hour * 3600, origin = "1970-01-01", tz = "UTC"))]
  fa <- W[sustained_start == TRUE & day %in% q[["day"]], uniqueN(day)]
  list(by_failure = by_f, quiet_days = nrow(q), false_alert_days = fa, false_alert_share = fa / nrow(q))
}
