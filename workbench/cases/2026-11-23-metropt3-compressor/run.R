#!/usr/bin/env Rscript
# Rebuilds everything in this case from the raw file: runs scripts/*.R in name order.
# Run from anywhere: Rscript cases/<id>/run.R
args <- commandArgs(trailingOnly = FALSE)
here <- dirname(normalizePath(sub("^--file=", "", args[grep("^--file=", args)][[1]])))
setwd(here)
invisible(Sys.setlocale("LC_TIME", "C"))  # dates in English on every machine (month names in figures)
root <- here
while (!file.exists(file.path(root, "R", "paths.R"))) {
  if (identical(dirname(root), root)) stop("repo root not found above ", here)
  root <- dirname(root)
}
for (f in list.files(file.path(root, "R"), pattern = "[.]R$", full.names = TRUE)) source(f)
dir.create("out", showWarnings = FALSE); dir.create("figures", showWarnings = FALSE)
for (s in sort(list.files("scripts", pattern = "[.]R$", full.names = TRUE))) {
  message("== ", s)
  source(s, local = FALSE)
}
writeLines(capture.output(sessionInfo()), "out/session-info.txt")
