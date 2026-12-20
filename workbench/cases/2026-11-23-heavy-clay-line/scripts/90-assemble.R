# Verdict files -> case.json. Runs last.
CLAY_TESTS <- data.table::data.table(hypothesis = paste0("H", 1:4), script = "scripts/20-tests.R", output = c("out/h1-agreement.csv", "out/h2-biggest-loss.csv", "out/h3-leading-reasons.csv", "out/h4-oee-before-and-after.csv"))
ea_assemble_write("case.json", "out", CLAY_TESTS)
