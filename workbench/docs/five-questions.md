# The five questions asked of equipment

These hold at any plant. Every case answers one of them.

| # | Question | What it covers | Data it needs |
|---|---|---|---|
| 1 | **Is it running?** | States and utilization (SEMI E10) | State or event log with timestamps; planned schedule |
| 2 | **Is it running right?** | Signals against limits, drift, alarms (FDC) | Sensor readings over time; run, recipe or step context; limits and their kind |
| 3 | **Is it running the same as its peers?** | Chamber against chamber, tool against tool | The same signals from several units under the same conditions |
| 4 | **Does it show in the product?** | Equipment data against yield and quality | Product or lot identity on both the equipment data and the quality data |
| 5 | **How do we keep it running as usual?** | Wear and consumables, spare parts, the right time to replace or replenish, the advice or action that follows | Run-to-failure or wear history; maintenance and part-change records |

## The principle under all five

The work starts from the machine, not from the data file.

Before any statistics, a case says what the equipment does, how its data was collected, and what that collection misses. An analysis is only as good as the chain under it: the equipment connection, the recipe, the collection, and only then the numbers.
