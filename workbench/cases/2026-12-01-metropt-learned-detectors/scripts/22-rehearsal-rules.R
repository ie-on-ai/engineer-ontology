# The rehearsal read the way the test's rules read (scripts/30-test.R), split by split, at the line the test
# uses (the 99th percentile).
local({
  s <- fread("out/rehearsal-summary.csv")[is.na(q) | q == 0.99]
  rows <- lapply(unique(s[["split"]]), function(sp) {
    g <- function(m) s[split == sp & method == m]; rl <- g("rule: hourly watch")
    ratio <- function(m) round(g(m)[["false_alert_share"]] / rl[["false_alert_share"]], 3)
    cmp <- function(k) { a <- g(paste(k, "state")); b <- g(paste(k, "blind"))
      ge <- a[["detected"]] >= b[["detected"]] && a[["false_alert_days"]] <= b[["false_alert_days"]]; le <- a[["detected"]] <= b[["detected"]] && a[["false_alert_days"]] >= b[["false_alert_days"]]
      st <- a[["detected"]] != b[["detected"]] || a[["false_alert_days"]] != b[["false_alert_days"]]
      if (ge && st) "better" else if (le && st) "worse" else "mixed or equal" }
    det <- s[split == sp & !grepl("^rule", method)]
    data.table(split = sp, failures = rl[["failures"]],
               h1_iforest_state = sprintf("%d of %d, %.3f", g("iforest state")[["detected"]], rl[["failures"]], g("iforest state")[["false_alert_share"]]),
               h2_autoencoder_state = sprintf("%d of %d, %.3f", g("autoencoder state")[["detected"]], rl[["failures"]], g("autoencoder state")[["false_alert_share"]]),
               rule = sprintf("%d of %d, %.3f", rl[["detected"]], rl[["failures"]], rl[["false_alert_share"]]),
               h3_ratio_iforest = ratio("iforest state"), h4_ratio_autoencoder = ratio("autoencoder state"),
               h5_most_warned_2h_ahead = max(det[["warned_2h_ahead"]]), h6_iforest = cmp("iforest"), h6_autoencoder = cmp("autoencoder"))
  })
  fwrite(rbindlist(rows), "out/rehearsal-rules.csv")
})
