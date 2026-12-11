# Verdict files -> case.json. Runs last.
MP_TESTS <- data.table::data.table(hypothesis = paste0("H", 1:7), script = "scripts/30-test.R",
                                   output = c("out/test-summary.csv", "out/test-summary.csv", "out/test-summary.csv", "out/test-summary.csv", "out/test-by-failure.csv", "out/test-summary.csv", "out/test-by-failure.csv"))
ea_assemble_write("case.json", "out", MP_TESTS)
