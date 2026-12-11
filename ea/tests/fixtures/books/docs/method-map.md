# A made-up method map

## Three questions to ask a new dataset

<!-- ea:begin shape -->
1. **How many machines are there?** `one-unit` one machine; `several-units` several machines.
2. **What is known about the machine's state?** `normal-period` a period known to be normal; `set-states` states set by the operator.
3. **How fast does the damage grow?** `slow` slowly, over weeks or more.
<!-- ea:end shape -->

## The map

<!-- ea:begin methods -->
| If the data has… | the method is… | it answers question | used here |
|---|---|---|---|
| there is a period known to be normal, or states that are set | the machine against its own baseline | 2, 5 | Pump seal (against the first week) |
| the level moves slowly | change points in a level | 5 | Press drift |
| **several machines do the same work** | **the machine against its peers** | 3 | not yet |
<!-- ea:end methods -->

A remark written by hand, which no write may touch.
