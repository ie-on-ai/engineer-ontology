# Descriptions written AFTER the verdicts of H1 to H4. Nothing here is a test.
suppressPackageStartupMessages({library(data.table); library(ggplot2); library(gghanji)})
theme_set(theme_hanji_light(base_size = 11) + theme(plot.title.position = "plot"))
S <- rbind(cbind(period = "before", sb), cbind(period = "after", sa)); DY <- rbind(cbind(period = "before", B), cbind(period = "after", A))
U <- S[type == CLAY_TYPES[["unplanned"]]]
# (a) what stops the line, before and after: share of unplanned minutes and minutes per shift date, by reason
nd <- DY[!is.na(oee), list(dates = .N, planned_hours = sum(planned_time_s) / 3600, running_hours = sum(run_s) / 3600), by = period]
r <- U[, list(stops = .N, minutes = sum(minutes)), by = list(period, stop)]; r[, share := round(minutes / sum(minutes), 3), by = period]
r <- merge(r, nd, by = "period"); r[, minutes_per_100_running_hours := round(100 * minutes / running_hours, 1)]
w <- dcast(r, stop ~ period, value.var = c("stops", "share", "minutes_per_100_running_hours"), fill = 0)
fwrite(w[order(-share_after)], "out/after-reasons-before-and-after.csv")
l <- U[, list(minutes = sum(minutes)), by = list(period, location)]; l[, share := round(minutes / sum(minutes), 3), by = period]
fwrite(dcast(l, location ~ period, value.var = "share", fill = 0)[order(-after)][1:10], "out/after-locations-before-and-after.csv")
fwrite(merge(U[, list(unplanned_stops = .N, unplanned_hours = round(sum(minutes) / 60, 1), median_minutes = median(minutes), share_of_hours_in_stops_over_30_min = round(sum(minutes[minutes > 30]) / sum(minutes), 3)), by = period],
             nd[, list(period, dates, planned_hours = round(planned_hours, 1), running_hours = round(running_hours, 1))], by = "period")[, `:=`(unplanned_stops_per_running_hour = round(unplanned_stops / running_hours, 2),
                                                                                                                                              unplanned_minutes_per_running_hour = round(60 * unplanned_hours / running_hours, 1))][order(-period)],
       "out/after-stops-per-running-hour.csv")
# (b) H1: how large are the disagreements, and are the after-period durations rounded?
x <- A[in_both == TRUE]
fwrite(x[, list(dates = .N, agree_exactly_within_one_minute = sum(abs(list_unplanned_s - unplanned_stops_s) <= 60), within_5_percent = sum(abs(list_unplanned_s - unplanned_stops_s) <= pmax(60, 0.05 * unplanned_stops_s)),
                largest_difference_s = max(abs(list_unplanned_s - unplanned_stops_s)), total_list_over_total_file = round(sum(list_unplanned_s) / sum(unplanned_stops_s), 4))], "out/after-h1-how-far-off.csv")
fwrite(S[, list(stops = .N, share_with_whole_minutes = round(mean(abs(minutes - round(minutes)) < 1e-9), 3), shortest_minutes = min(minutes)), by = period], "out/after-duration-rounding.csv")
fwrite(A[is.na(oee), list(day = format(day), stops, list_unplanned_minutes = round(list_unplanned_s / 60), list_planned_not_in_oee_minutes = round(list_planned_out_s / 60))], "out/after-dates-in-stop-list-only.csv")
# (c) the OEE parts, before and after, by planned time
fwrite(DY[!is.na(oee), list(dates = .N, median_oee = round(median(oee), 3), median_availability = round(median(availability), 3), median_performance = round(median(performance), 3), median_quality = round(median(quality), 3),
                            median_planned_hours = round(median(planned_time_s) / 3600, 1)), by = list(period, planned_time = fifelse(planned_time_s <= 12 * 3600, "12 h or less", "over 12 h"))][order(-period, planned_time)],
       "out/after-oee-parts.csv")
DY[, left_over_s := planned_time_s - run_s - unplanned_stops_s - list_planned_in_s]
fwrite(DY[in_both == TRUE, list(dates = .N, balance_within_5_min = sum(abs(left_over_s) <= 300), over_1h_neither_running_nor_listed = sum(left_over_s > 3600)), by = period], "out/after-time-balance.csv")
d <- DY[!is.na(oee)]; d[, period := factor(period, c("before", "after"))]
ggsave("figures/h4-oee-by-date.png", width = 9, height = 3.8, dpi = 110, plot =
  ggplot(d, aes(as.Date(day), oee, colour = planned_time_s > 12 * 3600)) + geom_point(size = 1.6) + facet_grid(~period, scales = "free_x", space = "free_x") + scale_x_date(date_labels = "%Y-%m-%d") +
  scale_colour_manual(values = c(`FALSE` = hanji_color("blue"), `TRUE` = hanji_color("orange")), labels = c(`FALSE` = "12 planned hours or less", `TRUE` = "over 12 planned hours")) +
  labs(title = "The plant's OEE per shift date, before and after the programme", x = NULL, y = "OEE", colour = NULL) + theme(legend.position = "bottom"))

# ---- Added after the independent review. Descriptions; no verdict changes.
hh <- function(t) round((t %% 86400) / 3600, 2)
# (d) H1: the five dates that miss, one by one, and the totals without the largest
x <- A[in_both == TRUE]; x[, diff_s := round(list_unplanned_s - unplanned_stops_s)]
sp <- sa[, list(first_stop_hour = hh(min(start)), last_stop_end_hour = hh(max(end))), by = day]
fwrite(merge(x[unplanned_agrees == FALSE, list(day, stops, oee_file_unplanned_s = unplanned_stops_s, stop_list_unplanned_s = round(list_unplanned_s), diff_s, planned_hours = round(planned_time_s / 3600, 2), performance)], sp, by = "day")[, day := format(day)][],
       "out/after-h1-the-five-dates.csv")
big <- x[which.max(abs(diff_s)), day]
fwrite(data.table(total_list_over_total_file = round(sum(x[["list_unplanned_s"]]) / sum(x[["unplanned_stops_s"]]), 4), same_without_the_largest_date = round(sum(x[day != big, list_unplanned_s]) / sum(x[day != big, unplanned_stops_s]), 4),
                  largest_date = format(big), its_share_of_the_net_difference = round(x[day == big, diff_s] / sum(x[["diff_s"]]), 2)), "out/after-h1-totals.csv")
# (e) the long dates before the programme: what the stop list and the quantities say about them
B[, gap_s := planned_time_s - run_s - unplanned_stops_s - list_planned_in_s]; B[, long := planned_time_s > 12 * 3600]
spb <- sb[, list(first_stop_hour = hh(min(start)), last_stop_end_hour = hh(max(end))), by = day]; Bx <- merge(B[in_both == TRUE], spb, by = "day")
fwrite(Bx[, list(dates = .N, earliest_stop_start_hour = min(first_stop_hour), latest_stop_end_hour = max(last_stop_end_hour), median_total_quantity = median(total_qty), median_running_hours = round(median(run_s) / 3600, 1),
                 median_listed_unplanned_hours = round(median(list_unplanned_s) / 3600, 2), smallest_gap_hours = round(min(gap_s) / 3600, 1), largest_gap_hours = round(max(gap_s) / 3600, 1),
                 planned_minus_gap_hours_from = round(min((planned_time_s - gap_s) / 3600), 1), planned_minus_gap_hours_to = round(max((planned_time_s - gap_s) / 3600), 1)), keyby = list(planned_time = fifelse(long, "over 12 h", "12 h or less"))],
       "out/after-long-dates.csv")
fwrite(B[in_both == TRUE & long == FALSE & gap_s > 3600, list(day = format(day), planned_hours = round(planned_time_s / 3600, 1), gap_hours = round(gap_s / 3600, 1), oee)], "out/after-other-dates-with-a-gap.csv")
bal <- function(d, planned_col) sum(abs(d[["planned_time_s"]] - d[["run_s"]] - d[["unplanned_stops_s"]] - d[[planned_col]]) <= 300)
fwrite(data.table(period = c("before", "after"), dates = c(sum(B[["in_both"]]), sum(A[["in_both"]])), balance_with_listed_planned_stops_counted_in_oee = c(bal(B[in_both == TRUE], "list_planned_in_s"), bal(A[in_both == TRUE], "list_planned_in_s")),
                  balance_with_the_oee_files_planned_stops_column = c(bal(B[in_both == TRUE], "planned_stops_s"), bal(A[in_both == TRUE], "planned_stops_s"))), "out/after-balance-two-formulas.csv")
# (f) the hacking station under every label that names it; reasons not used before
fwrite(U[, list(share_hacking_station_label = round(sum(minutes[location == "HACKING STATION"]) / sum(minutes), 3), share_all_labels_naming_it = round(sum(minutes[grepl("HACK", location)]) / sum(minutes), 3),
                labels_naming_it = paste(sort(unique(location[grepl("HACK", location)])), collapse = "; ")), by = period], "out/after-hacking-station.csv")
fwrite(data.table(reasons_before = uniqueN(U[period == "before", stop]), reasons_after = uniqueN(U[period == "after", stop]),
                  reasons_after_not_used_before = paste(sort(setdiff(U[period == "after", stop], U[period == "before", stop])), collapse = "; "),
                  count = length(setdiff(U[period == "after", stop], U[period == "before", stop]))), "out/after-new-reasons.csv")
# (g) are the two stop lists like for like? short stops in each
fwrite(S[, list(stops = .N, stops_of_3_min_or_less = sum(minutes <= 3), shortest_minutes = min(minutes)), by = period], "out/after-short-stops.csv")
# (h) H4 read other ways: means, and availability
lk <- DY[!is.na(oee) & planned_time_s <= 12 * 3600]
fwrite(lk[, list(dates = .N, mean_oee = round(mean(oee), 3), median_availability = round(median(availability), 3)), by = period][, availability_rank_sum_p := signif(suppressWarnings(wilcox.test(lk[period == "after", availability], lk[period == "before", availability])[["p.value"]]), 2)][],
       "out/after-h4-other-readings.csv")
