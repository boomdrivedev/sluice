## Why

On 2026-12-12 four independent reviews read the code that landed on
sluice's main under
`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`. A
round asked its remote while it only waited on this host's own runs. A
refused fetch failed each round of the branch before the round showed
its sign of life or kept its lead. The wait after a refused fetch
counted from the fetch's start. A look pushed a held landing, and a
read's reading ran a pass, whose rounds pushed and fetched.

The accepted claims
`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
`a-host-fetches-only-for-an-act-even-under-load@19964faff924`,
`a-read-of-sluice-changes-nothing@0da3064ddbf7`,
`rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`
and
`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life@d68023230433`
name the acts that fetch, and nothing else may fetch.

## What Changes

- **A round fetches only for the acts that the decision names.** A
  round fetches before it writes a combination that the records do not
  hold, and before it writes or pushes a landing. Where the fetch brings
  a revision or records other than the ones the round decided on, the
  round decides again on what the fetch brought. A round that waits on
  a verdict of another host or system fetches one time in each minute
  at most. A round that waits on a claim of another host fetches one
  time when the claim's bound passes, and lapses the claim only where
  that fetch shows no newer sign of life. A round whose combinations
  wait on this host's own runs, on a hold or behind another combination
  makes no fetch. `sluice step`'s round and a submit still fetch first.
  The round no longer predicts at its start whether it acts.
- **A held landing is pushed by a round, once a minute at most.** The
  round measures the minute from this host's own last push of the
  landing, which the host keeps in its own state, so a branch with
  other work in play pushes the landing no more often. No look pushes
  a held landing. A held landing has the worker take a pass at the
  minute's backstop.
- **A refused fetch stops only acts.** While a refusal of the remote
  stands, a round that does not act reads its copy, writes its sign of
  life, keeps its lead and does what it does while the remote answers.
  A round whose act's fetch the remote refuses forms and lands nothing.
  It still keeps its lead where that is due, and fails saying the read
  failed.
- **The wait after a refused fetch counts from the fetch's end.** The
  floor of an answered fetch still counts from its start, so an ask
  within the floor joins it.
- **A look, a watch and the end of a wait fetch nothing and push
  nothing.** The reading that a one-shot read, a wait's step, the end
  of a wait or a watch's opening makes is a look, which runs no round.
  The worker's passes at its own tick go on as before. Where sluice
  host passes only when asked, as the suite's recorded clock has it, a
  follower's ask is still a pass.
- **The spec of a held landing says what the claim says.** A round
  pushes a held landing again, and no command does: `sluice push` is no
  command of sluice (`push_and_set_aside_are_no_commands`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `reader-tick`: a round fetches only to form a combination, to land, or
  while it waits on another host's or system's verdict or claim; the
  wait after a refused fetch counts from its end; a look, a watch and
  the end of a wait fetch and push nothing.
- `remote-branch`: a round fetches before it writes a combination or a
  landing, and decides again where the fetch moved what it read; a round
  that waits on its own runs, a hold or another combination fetches
  nothing.
- `remote-records`: while a refusal stands, a round that does not act
  reads its copy, writes its sign of life and keeps its lead.
- `refused-landing`: a round pushes a held landing again once a minute at
  most, and no look or command pushes it.

## Out of scope

- Events that end a round's wait sooner, and the run that another host
  opens to this host: change
  `sluice-host-learns-what-a-round-waits-on-from-events`. Until it
  lands, a round that waits on another host or system fetches one time
  in each minute, as this change has it.
- The hold of every repository of a remote host after a refusal of its
  sign-in or its rate, the bound of 4 fetches at one time, and the floor
  and wait taken from the saved record after a restart: change
  `sluice-host-bounds-its-fetches-across-the-whole-host`. This change
  counts the wait from the end of a refused fetch, and that change keeps
  this rule.
- `sluice exec` and an equip, which read the branch and its gate from
  the copy: change `sluice-exec-and-equip-read-the-branch-from-the-copy`.
- The head ask on the socket, and a command that asks a refresh: change
  `sluice-host-answers-the-head-of-a-branch-as-the-remote-holds-it-now`.
- The refresh of the copies and the early check for conflicts: change
  `sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on`.
- The count that drives sluice's own pass, look, wait and intake under
  the whole load, and the fence of the modules that run git's remote
  calls: changes
  `sluices-count-runs-the-real-pass-and-its-fetch-code-holds-no-dead-path`
  and `sluices-gate-fences-its-git-remote-calls`. This change adds its
  own tests to the count's filter.
- Pushes of the host's own writes, its sign of life among them, which
  the decision leaves as they are.

## Impact

- `crates/sluice-core/src/step.rs`: `Sluice::acts` gives way to the
  round's two points of fetching (a combination or a landing written)
  and its waits on another host or system. A round with a refusal
  standing reads its copy. A held landing's push is paced by the
  round.
- `crates/sluice-seams/src/lib.rs`: the branch seam asks for a wait,
  within an age of the copy, and the records seam keeps when this host
  last pushed a held landing.
- `crates/sluice/src/profiles/fetches.rs`: the wait after a refusal
  counts from the end of the refused call, and an ask may name the
  age of copy that it takes.
- `crates/sluice/src/profiles/branches.rs`, `pushed_refs.rs`,
  `remote_refs.rs`, `records.rs`: the seams above.
- `crates/sluice-fakes/src/lib.rs`: the fakes keep the age of their
  copy and the last push of a held landing.
- `crates/sluice/src/host_process/tasks.rs`, `index.rs`, `pass.rs`,
  `reads.rs`: a read's reading is a look, and a look pushes nothing. A
  held landing has the worker pass at the minute's backstop.
- `crates/sluice/moon.yml`: the count's filter takes this change's
  tests.
- The site's pages that say when a round fetches, how a refusal holds
  a round back, and who pushes a held landing.
