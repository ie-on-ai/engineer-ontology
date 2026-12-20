# H1 to H4: the tests. The rules are in checkpoint.md and were committed (5fef500) before this script
# existed; the after period had been read only for its shape. This is where it is opened.
# H1  per shift date in both files: unplanned stop time from the stop list against the OEE file's, agreeing
#     within 2% or one minute. supported if >= 90% of dates agree and no date is in one file only;
#     rejected if < 70%; otherwise cannot_tell.
# H2  availability is the largest of the three losses. supported if on >= 90% of dates; rejected if < 70%.
# H3  share of unplanned minutes after, held by the three reasons with the most unplanned minutes before.
#     supported if >= 0.50; rejected if < 0.30; otherwise cannot_tell.
# H4  median OEE per shift date, after minus before, on dates with planned time of 12 h or less.
#     supported if >= +0.10 and rank-sum p < 0.05; rejected if <= 0; otherwise cannot_tell.
suppressPackageStartupMessages(library(data.table))
sb <- clay_stops("before"); ob <- clay_oee("before"); B <- clay_days(ob, sb)
sa <- clay_stops("after"); oa <- clay_oee("after"); A <- clay_days(oa, sa)
fwrite(data.table(after_stop_rows = nrow(sa), after_oee_rows_with_a_date = sum(!is.na(oa[["day"]])), after_dates_in_stop_list = uniqueN(sa[["day"]]), after_dates_in_both = sum(A[["in_both"]]),
                  after_dates_in_stop_list_only = sum(is.na(A[["oee"]])), after_dates_in_oee_file_only = sum(is.na(A[["stops"]])), stops_with_missing_minutes = sum(is.na(sa[["minutes"]])),
                  stop_types_not_seen_before = sum(!(unique(sa[["type"]]) %in% unique(sb[["type"]])))), "out/test-after.csv")
h1 <- judge_h1(A); fwrite(h1, "out/h1-agreement.csv")
fwrite(A[in_both == TRUE & unplanned_agrees == FALSE, list(day = format(day), oee_file_unplanned_s = unplanned_stops_s, stop_list_unplanned_s = round(list_unplanned_s))], "out/h1-dates-that-disagree.csv")
ea_write_verdict("H1", if (h1[["share"]] >= 0.9 && h1[["days_in_one_file_only"]] == 0L) "supported" else if (h1[["share"]] < 0.7) "rejected" else "cannot_tell", h1[["share"]], sprintf(
  "after the programme the stop list and the OEE file agree on unplanned stop time on %d of %d shift dates that are in both files (%.1f%%); %d dates are in one file only",
  h1[["days_where_unplanned_time_agrees"]], h1[["days_in_both"]], 100 * h1[["share"]], h1[["days_in_one_file_only"]]))
h2 <- judge_h2(A); fwrite(h2, "out/h2-biggest-loss.csv")
ea_write_verdict("H2", if (h2[["share"]] >= 0.9) "supported" else if (h2[["share"]] < 0.7) "rejected" else "cannot_tell", h2[["share"]], sprintf(
  "after the programme availability is the largest of the three OEE losses on %d of %d shift dates (%.1f%%); medians: availability %.3f, performance %.3f, quality %.3f",
  h2[["availability_is_biggest_loss"]], h2[["days"]], 100 * h2[["share"]], h2[["median_availability"]], h2[["median_performance"]], h2[["median_quality"]]))
h3 <- judge_h3(sb, sa); fwrite(h3, "out/h3-leading-reasons.csv")
ea_write_verdict("H3", if (h3[["share_of_later_unplanned_minutes"]] >= 0.5) "supported" else if (h3[["share_of_later_unplanned_minutes"]] < 0.3) "rejected" else "cannot_tell", h3[["share_of_later_unplanned_minutes"]], sprintf(
  "the three reasons with the most unplanned minutes before the programme (%s) hold %.1f%% of the %d unplanned minutes after it", h3[["earlier_top3"]], 100 * h3[["share_of_later_unplanned_minutes"]], h3[["later_unplanned_minutes"]]))
lim <- 12 * 3600
h4 <- rbind(cbind(days_used = "planned time of 12 h or less", judge_h4(B[!is.na(oee) & planned_time_s <= lim], A[!is.na(oee) & planned_time_s <= lim])), cbind(days_used = "all days", judge_h4(B, A)))
fwrite(h4, "out/h4-oee-before-and-after.csv")
r <- h4[1L]
ea_write_verdict("H4", if (r[["difference"]] >= 0.10 && r[["rank_sum_p"]] < 0.05) "supported" else if (r[["difference"]] <= 0) "rejected" else "cannot_tell", r[["difference"]], sprintf(
  "on shift dates with 12 planned hours or less the median OEE is %.3f before (%d dates) and %.3f after (%d dates), a difference of %+.3f (rank-sum p %.3g; needs +0.10 and p under 0.05); on all dates %.3f and %.3f",
  r[["median_oee_before"]], r[["days_before"]], r[["median_oee_after"]], r[["days_after"]], r[["difference"]], r[["rank_sum_p"]], h4[2L][["median_oee_before"]], h4[2L][["median_oee_after"]]))
