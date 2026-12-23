sluice's policy names checks in several tables, such as `[costs]` and `[runs_on]`. A key names a check as a run holds it: a task, a pattern of tasks or a tag. sluice reads costs and places before a run's checkout exists, so it cannot ask the task runner which tasks a tag holds. So every table that names checks matches its keys to checks by one matcher. No key names a task that a run reaches only through a tag.

Breaks it:
- a second matcher for a new table, so one key's text names different checks in `[costs]` and in `[runs_on]`
- a cost or a place that reaches a task through its tag
- a run that waits for a query of the task runner before its room is held or its places are read

Does not break it:
- `sluice costs`, which shows a tag's tasks beside its cost and decides nothing
- a gate that requires a heavy task by name beside its tag
- each table's own reading of its matches, such as the largest cost or the places that every key allows, which sluice's specs hold

Source: this version replaces a-costs-key-names-a-check-as-the-run-holds-it@9c389198a576, whose first version came from the change that gave each host its room. The mistake it prevents: two tables that read one key's words as two sets of checks, so a check's cost and its place disagree.
