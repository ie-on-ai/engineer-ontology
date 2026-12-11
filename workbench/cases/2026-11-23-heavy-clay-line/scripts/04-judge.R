# The judged quantities, as functions, so the rehearsal and the test run the same code.
suppressPackageStartupMessages(library(data.table))
judge_h1 <- function(days) { x <- days[in_both == TRUE]; data.table(days_in_both = nrow(x), days_where_unplanned_time_agrees = sum(x[["unplanned_agrees"]]), share = round(mean(x[["unplanned_agrees"]]), 3),
                                                                      days_in_one_file_only = sum(!days[["in_both"]])) }
judge_h2 <- function(days) { x <- days[!is.na(oee)]; data.table(days = nrow(x), availability_is_biggest_loss = sum(x[["biggest_loss"]] == "availability"), share = round(mean(x[["biggest_loss"]] == "availability"), 3),
                                                                 median_availability = round(median(x[["availability"]]), 3), median_performance = round(median(x[["performance"]]), 3), median_quality = round(median(x[["quality"]]), 3)) }
judge_h3 <- function(earlier, later) { top <- clay_top_reasons(earlier, 3L)
  data.table(earlier_top3 = paste(top[["stop"]], collapse = "; "), share_of_later_unplanned_minutes = round(clay_share_of(later, top[["stop"]]), 3),
             later_unplanned_minutes = round(sum(later[type == CLAY_TYPES[["unplanned"]], minutes]))) }
judge_h4 <- function(before, after) { a <- before[!is.na(oee), oee]; b <- after[!is.na(oee), oee]
  data.table(days_before = length(a), days_after = length(b), median_oee_before = round(median(a), 4), median_oee_after = round(median(b), 4), difference = round(median(b) - median(a), 4),
             rank_sum_p = signif(suppressWarnings(wilcox.test(b, a)[["p.value"]]), 3)) }
