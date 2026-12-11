# Verdict files -> case.json. Runs last.
MPT_TESTS <- data.table::data.table(hypothesis = paste0("H", 1:3), script = "scripts/10-tests.R",
  output = c("out/h1-h2-by-failure.csv", "out/h1-h2-by-failure.csv", "out/h3-summary.csv"))
MPT_TESTS <- rbind(MPT_TESTS, data.table::data.table(hypothesis = "H4", script = "scripts/85-hourly.R", output = "out/h4-by-failure.csv"))
ea_assemble_write("case.json", "out", MPT_TESTS)
