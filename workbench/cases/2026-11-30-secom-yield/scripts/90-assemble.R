# Verdict files -> case.json. Runs last.
SC_TESTS <- data.table::data.table(hypothesis = paste0("H", 1:4), script = "scripts/20-tests.R", output = c("out/test-auc.csv", "out/test-auc.csv", "out/test-auc.csv", "out/test-summary.csv"))
ea_assemble_write("case.json", "out", SC_TESTS)
