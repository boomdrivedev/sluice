# Verify

## Failures outside this change

`moon run root:changes`, task 5.1's check, was run under `sluice exec
bolt/sluice-builds-its-linux-archives-with-zig` on 2026-12-17 at
27828e6ae. It passes this change, which validates `--strict` and
archives cleanly. It fails on three other open changes. The base holds
them as main does at cfd0e10e9, and this branch does not touch them:

| Open change | Why `openspec archive` refuses it |
|---|---|
| `a-places-scratch-fits-a-socket` | its `place-scratch` RENAMED finds no source requirement "A checkout from an older sluice is released where it was made" |
| `sluice-host-makes-each-change` | its `resident-reads` MODIFIED of "sluice host answers each read from the state that it keeps" drops the scenario "Outcomes after a position" |
| `the-git-hook-asks-sluice-host` | its `branch-protection` MODIFIED of "The hook runs the sluice that installed it" drops the scenario "A read leaves the hook as it stands" |

These refusals belong to those three changes, and do not block this
change's archive
(`a-known-failure-outside-a-change-does-not-block-its-archive@0ed5d1e615cf`,
as boomdrive-planner answered this change's apply stage on 2026-12-17).
This change writes nothing in them.
