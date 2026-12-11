# Made up for the tests of ea: ea steps reads the packages named here; nothing runs it.
library(data.table)
x <- stats::median(c(1, 2))
requireNamespace("ggplot2", quietly = TRUE)
somepkg::made_up()
# library(notused)
