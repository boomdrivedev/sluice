## Context

`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
item 2, makes `sluice exec` and an equip reads: each reads the branch
and its gate from this host's copy and gives the copy's age. Item 9
has no read call a remote. The two changes already on this bolt built
what this change reads:

- `Branch::held` reads a branch on a remote at its tracking ref as the
  last ask fetched it, with no fetch. `Branch::read` asks the remote
  first, and is what a submit and a round that acts read with.
- `Host::copies` reads, for each remote, when this host's last answered
  fetch began and ended and the words of a refusal that stands. It
  reads `<common>/sluice-fetched/<remote>.json` with no process. The
  overview gives them as `copies` and says each on a line with
  `copy_line`.

Four reads on exec's and equip's paths still ask the remote:

| Read | Where | Serves |
| --- | --- | --- |
| `Branch::read` | `Sluice::session_plan` | `sluice exec`: the run's base, policy and gate |
| `State::fetch_heads`, `State::fetch_candidates` | `Sluice::forecast_onto`, where this host lacks work | exec's forecast |
| `Branch::read` | `Sluice::release_policy` | `sluice exec --release`, `sluice release` |
| `Branch::read` | `Sluice::equip` with no `at` | `sluice equip` |

The state's own reads, `State::read` and `State::read_held`, fetch
nothing for records a remote keeps. The writes on exec's path push: the
place it adopts, the `released` events, and the signed results. Each
write keeps the fetch of its lease, which the decision leaves as it is.

`a-branchs-gate-is-read-from-its-current-revision@69972742d595` still
holds. For a read, the branch's current revision is the one this host
last fetched, and never a place's or a candidate's.

## Goals / Non-Goals

**Goals:**

- No path of `sluice exec`, `sluice exec --release`, `sluice release`
  or `sluice equip` asks a remote.
- Each of exec and equip says, for a branch on a remote, which revision
  it read and how old this host's copy is, in the overview's words.

**Non-Goals:**

- A head ask or a refresh before exec. Those are acts, and their
  command is another change's.
- Holding a session run's results to the remote's newer gate. The round
  that lands the work reads the gate after its own fetch.

## Decisions

### D1. The plan, the equip and the release read the branch held

`Sluice::session_plan`, `Sluice::equip` with no `at`, and
`Sluice::release_policy` read the branch with `Branch::held` in place
of `Branch::read`. A branch in the host's own refs reads the same either
way. `session_plan_at`, which a hand-over's run is held to, reads no
branch, and is left as it is.

Alternative: run exec and equip under `Sluice::holding()`, as a one-shot
read does. Not taken. `holding` binds the state seam to the host
process's last reading for the whole process, and a round refuses to run
under it. Exec writes under the same `Sluice`: it adopts a place, logs a
release and records results. Those writes are no part of this change.
Reading held only where the branch is read keeps them as they are.

Alternative: a head ask before exec, so the gate is the remote's
newest. Not taken. The decision names exec a read and the head ask an
act's (item 2, item 7), and the round that lands the work reads the gate
after its own fetch (the decision's Consequences).

`release_policy` serves `sluice release` as well as
`sluice exec --release`. The decision lists no release among the acts
that fetch, so a release reads the copy too. A held worktree whose
branch the copy lacks then runs the release command saved with its last
run and says so, and an unheld one fails naming the branch, as each does
today for a branch it cannot read.

### D2. The forecast asks only where its caller lets it

`Sluice::forecast_onto` takes whether it may fetch what this host lacks.
`forecast_head`, the forecast of a submit, passes `!self.held`, as it
does today. `session_forecast` passes `false`. Where the forecast may not
fetch and this host lacks a submission's head or a combination, it
fails with `Unheld::Work`, as a forecast read held does. exec already
passes over a forecast it cannot form: it says nothing of it, and
`forecast` is `null`.

### D3. The copy's age, from the branch's remote

exec and equip find the branch's remote with `Pushers::pusher`, the
route `no_branch` reads, and take that remote's entry of
`Host::copies`. A branch with no pusher is in the host's own refs, so
neither says a copy and `copy` is `null`. `equip --at` reads nothing of
the branch, so its `copy` is `null` too.

The words are the overview's, said by one function. `copy_line` becomes
`CopyAge::words` in `profiles/fetches.rs`. The overview parses each entry
of `copies` into a `CopyAge` and says its words, so the overview, exec
and equip say a copy alike:

```text
read main at c41e8f2 from this host's copy: origin as fetched at 2026-12-12T09:58:02Z
read main at c41e8f2 from this host's copy: origin never fetched on this host
read main at c41e8f2 from this host's copy: origin as fetched at 2026-12-12T09:58:02Z · its last fetch was refused: remote: Repository not found.
```

exec says the line with `say` first, once it does not refuse the run,
before the releases of gone places, the forecast and the opening. Under
`--json` the line goes to stderr, as exec's other lines do, and the
document's `copy` is the entry, serialized as the overview's `copies`
gives it. `Carried` keeps the entry as `copy`, `#[serde(default)]`, so a
run followed on after a hand-over gives the `copy` it started under. A
run passed on by an older image carries none and gives `null`.

equip prints the line after its `equipping` line, and its document
gains `copy`, between `revision` and `steps`.

### D4. A branch the copy lacks is refused as such

Where `session_plan` or `equip` finds no branch held, and the branch has
a pusher, exec and equip refuse with `refused: this host's copy of
<remote> holds no <branch>: <the copy's words>`, next `sluice overview`,
and exit 2. A branch with no pusher keeps `refused: no branch <branch>`.
`no_branch`'s words, `<branch> is not on <remote>; make it with sluice
branch create`, stay a submit's, which fetched before it read. A read
that did not fetch cannot tell that the remote lacks the branch.

### D5. The tests count the calls over the fakes

The fakes' branch counts each asking read and each ask in
`world.fetches()`, and reads a branch on a remote held at what this host
last fetched. `on_remote` starts this host there, and a later commit
moves only the remote. So each test puts the branch on a remote, moves
the remote on, runs the command, and asserts that the revision read is
the one last fetched and that `world.fetches()` did not move. The fakes
do not count a fetch of the submitted heads or the combinations yet, so
they gain `world.state_fetches()` for those. It is a counter of its own
because other tests hold the counts of `world.fetches()`. `world.lack`
makes this host lack a head, as another host's submission would be
lacked. The test host gains copies a test sets. The tests pass a
`Pushers` that names `origin` for the branch.

These tests run in the tiers, `cli:test` and `core:test`. They are not
in `cli:count`. The count drives sluice host's own pass, look, wait and
intake against real git (the decision, item 13), and its filter is the
chore
`sluices-count-runs-the-real-pass-and-its-fetch-code-holds-no-dead-path`'s.
The held read these commands make is in the count already, in
`reads_call_no_remote`.

## Risks / Trade-offs

- [The gate exec runs can lag the remote's] → The line names the
  revision read and the copy's age. The round that lands the work reads
  the gate after its own fetch, so nothing lands on a gate exec read
  stale.
- [A branch another host made is refused until this host fetches it] →
  The refusal says the copy lacks it and how old the copy is. flume's
  head ask fetches the base when it cuts a place, and so does a submit.
  sluice's own command to refresh a repository is the next step this
  refusal will name, once change
  `sluice-host-answers-the-head-of-a-branch-as-the-remote-holds-it-now`
  makes it.
- [A forecast exec could form today with a fetch is now `null`] → exec
  runs and exits as before. A submit's own forecast still fetches what
  it lacks.
- [A release runs the release command the copy names, which a push this
  host has not fetched may have changed] → The next act's fetch brings
  the new one. The release command a held worktree's last run saved is
  still the fallback.
