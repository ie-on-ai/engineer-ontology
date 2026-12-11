# Rehearsal inside the BEFORE period: its shift dates are cut in the middle; the first half plays
# "earlier", the second "later". The AFTER files are not read. Not a test.
suppressPackageStartupMessages(library(data.table))
s <- clay_stops("before"); o <- clay_oee("before"); days <- clay_days(o, s)
dd <- sort(unique(days[["day"]])); cut <- dd[length(dd) %/% 2L]
fwrite(data.table(earlier_days = sum(dd <= cut), later_days = sum(dd > cut), cut_after = format(cut)), "out/rehearsal-halves.csv")
fwrite(rbind(cbind(part = "earlier half", judge_h1(days[day <= cut])), cbind(part = "later half", judge_h1(days[day > cut]))), "out/rehearsal-h1.csv")
fwrite(rbind(cbind(part = "earlier half", judge_h2(days[day <= cut])), cbind(part = "later half", judge_h2(days[day > cut]))), "out/rehearsal-h2.csv")
fwrite(judge_h3(s[day <= cut], s[day > cut]), "out/rehearsal-h3.csv")
# H4 has no rehearsal: it compares before with after. What can be shown is how much the daily OEE moves inside the before period,
# for single-shift days (planned time of 12 hours or less) and for all days.
single <- days[!is.na(oee) & planned_time_s <= 12 * 3600]
fwrite(rbind(cbind(days_used = "planned time of 12 h or less", judge_h4(single[day <= cut], single[day > cut])), cbind(days_used = "all days", judge_h4(days[day <= cut], days[day > cut]))), "out/rehearsal-h4-inside-before.csv")
fwrite(days[!is.na(oee), list(days = .N, median_oee = round(median(oee), 4), median_availability = round(median(availability), 4)), keyby = list(planned_time = fifelse(planned_time_s <= 12 * 3600, "12 h or less", "over 12 h"))],
       "out/rehearsal-oee-by-planned-time.csv")
