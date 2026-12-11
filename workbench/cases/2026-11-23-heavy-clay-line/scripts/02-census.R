# Census of the BEFORE period. Of the AFTER files only the shape is read (rows, dates, columns).
suppressPackageStartupMessages(library(data.table))
s <- clay_stops("before"); o <- clay_oee("before"); days <- clay_days(o, s)
fwrite(clay_shape(), "out/census-held-back-shape.csv")
fwrite(data.table(stop_rows = nrow(s), oee_rows = nrow(o), oee_rows_without_a_date = sum(is.na(o[["day"]])), shift_dates_in_stop_list = uniqueN(s[["day"]]), shift_dates_in_oee_file = uniqueN(o[!is.na(day), day]),
                  dates_in_both = sum(days[["in_both"]]), first_day = format(min(s[["day"]])), last_day = format(max(s[["day"]])), products = uniqueN(s[["product"]]), locations = uniqueN(s[["location"]]),
                  stop_reasons = uniqueN(s[["stop"]]), stops_with_an_operator_note = sum(nzchar(s[["text"]]) & s[["text"]] != "-"),
                  duration_matches_start_and_end = round(mean(abs((s[["end"]] - s[["start"]]) / 60 - s[["minutes"]]) < 1.01), 3), shortest_stop_minutes = min(s[["minutes"]]), longest_stop_minutes = max(s[["minutes"]])), "out/census-file.csv")
fwrite(s[, list(stops = .N, hours = round(sum(minutes) / 60, 1), median_minutes = median(minutes)), keyby = type], "out/census-stop-types.csv")
u <- s[type == CLAY_TYPES[["unplanned"]]]
fwrite(u[, list(stops = .N, hours = round(sum(minutes) / 60, 1), median_minutes = median(minutes), over_30_min = sum(minutes > 30)), keyby = group][, share_of_unplanned_hours := round(hours / sum(hours), 3)][], "out/census-unplanned-by-group.csv")
fwrite(u[, list(stops = .N, hours = round(sum(minutes) / 60, 1)), by = stop][order(-hours)][, share_of_unplanned_hours := round(hours / sum(hours), 3)][], "out/census-unplanned-by-reason.csv")
fwrite(u[, list(stops = .N, hours = round(sum(minutes) / 60, 1)), by = location][order(-hours)][, share_of_unplanned_hours := round(hours / sum(hours), 3)][], "out/census-unplanned-by-location.csv")
fwrite(u[, list(stops = .N, share_of_stops_over_30_min = round(mean(minutes > 30), 3), share_of_hours_in_stops_over_30_min = round(sum(minutes[minutes > 30]) / sum(minutes), 3))], "out/census-stop-lengths.csv")
# the plant's OEE figures: do they follow from the columns given?
x <- days[in_both == TRUE]
fwrite(x[, list(days = .N, oee_is_a_times_p_times_q = round(max(abs(oee - availability * performance * quality)), 4), availability_is_run_over_planned = round(max(abs(availability - run_s / planned_time_s)), 4),
                performance_is_total_over_ideal_qty = round(max(abs(performance - total_qty / ideal_qty)), 4), quality_is_good_over_total_qty = round(max(abs(quality - good_qty / total_qty)), 4))], "out/census-oee-identities.csv")
fwrite(x[, list(median_oee = median(oee), median_availability = median(availability), median_performance = median(performance), median_quality = median(quality), lowest_oee = min(oee), highest_oee = max(oee))], "out/census-oee.csv")
# the time balance: does planned time = running + stops?
x[, left_over_s := planned_time_s - run_s - unplanned_stops_s]
fwrite(x[, list(planned_hours = round(sum(planned_time_s) / 3600, 1), running_hours = round(sum(run_s) / 3600, 1), unplanned_stop_hours = round(sum(unplanned_stops_s) / 3600, 1),
                planned_stop_hours_in_oee_file = round(sum(planned_stops_s) / 3600, 1), planned_minus_running_minus_unplanned_hours = round(sum(left_over_s) / 3600, 1),
                listed_planned_included_hours = round(sum(list_planned_in_s) / 3600, 1), listed_planned_not_included_hours = round(sum(list_planned_out_s) / 3600, 1))], "out/census-time-balance.csv")
x[, unexplained_s := left_over_s - list_planned_in_s]
fwrite(x[, list(days = .N, days_balancing_within_5_min = sum(abs(unexplained_s) <= 300), days_with_over_1h_unexplained = sum(unexplained_s > 3600), days_with_over_1h_too_much = sum(unexplained_s < -3600),
                largest_unexplained_hours = round(max(unexplained_s) / 3600, 1), largest_excess_hours = round(-min(unexplained_s) / 3600, 1))], "out/census-time-balance-days.csv")
fwrite(x[order(-abs(unexplained_s))][1:8, list(day = format(day), planned_h = round(planned_time_s / 3600, 2), running_h = round(run_s / 3600, 2), unplanned_h = round(unplanned_stops_s / 3600, 2),
                                               listed_planned_included_h = round(list_planned_in_s / 3600, 2), unexplained_h = round(unexplained_s / 3600, 2), availability)], "out/census-time-balance-worst-days.csv")
fwrite(x[, list(days = .N), keyby = list(planned_hours = round(planned_time_s / 3600))], "out/census-planned-hours.csv")
