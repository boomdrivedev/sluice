## Why

On 2026-12-11 on deneb, sluice host 0.125.0 started 554 of the host's
1,228 git processes in 74 seconds: it fetched boomdrive-cloud's
`refs/sluice/state/<branch>` about every 2.6 seconds, each fetch with a
call to the credential helper. On the Willdan host, sluice host made
most of 297 git processes in 20 seconds. Both hosts' daemons are
stopped until this lands.

sluice host called the remote of a repository from many paths that no
act needed:

- each pass with work in play, at its tick of one second under a watch
  and three seconds otherwise, fetched the remote's records in the
  tick's ask; a branch that could not be read kept its repository in
  play, so it asked at every tick for as long as the branch stood;
- each round fetched the branch's state again after that ask, and
  fetched `refs/heads/<branch>` two to four times;
- each round of the lead fetched the submitted heads and the
  combinations, and each round of another host the combinations;
- each check of a claim fetched the hosts' signs of life;
- each read of a branch that takes pull requests on a signed remote
  fetched its state, through the read of its lead: every pass, every
  look, every follower's document and every status;
- a watch's opening, each wait's opening, each command's change and
  each worker's binding had the next reading ask at once;
- `sluice step`'s round asked at once, and `sluice inbox` and
  `sluice outcomes` fetched each branch's state.

The accepted decision
`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7` has
sluice host fetch a repository only when an act needs the remote's
state, and the invariants
`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`,
`one-forge-read-per-repository-per-interval@738e331214af` and
`a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2` give it a
floor, a backoff and a count that the gate runs.

## What Changes

- **One fetcher for each repository and remote.** Every ask goes to the
  repository's fetcher, which makes one call for every branch, the
  records, the submitted heads, the combinations, the signed runs and
  the hosts' signs of life. An ask while a call is under way, or within
  the floor of 10 seconds after a call began, gets that call's answer.
- **A refused call backs off.** After a refused call the remote goes
  unasked for one floor, doubled at each further refusal in a row, to a
  minute at most. An answered call sets the wait back to the floor. An
  act within the wait gets the refusal, and every branch on the remote
  reads as last fetched with the remote's words.
- **Only an act asks.** These ask: a submit, `sluice step`'s round, a
  round that forms a combination, lands one, reads a verdict that ended
  or waits on a run that another host or system holds, a landing pushed
  again after the forge refused it, and a round that lacks a submitted
  head or a combination it forms or claims. No tick, no minute's
  backstop, no wait, no watch, no look, no read and no forecast asks:
  the forecast a settle runs for a bolt's work answers from the copy.
- **The remote's HEAD where the host has none.** A fetch with refspecs
  of its own sets no `refs/remotes/<remote>/HEAD`, so where it is unset
  an ask reads the remote's HEAD with `git ls-remote --symref`, one time
  in each hour at most, and sets it, so flume reads the default branch
  with no call.
- **A round reads the refs of the last call.** A round reads the branch,
  its records, the runs and the signs of life as the last call left
  them. A write that the remote refuses for its lease fetches that ref
  again, as a part of the write.
- **The gate runs the count.** The count's tests run in every branch's
  gate, tagged `check-static`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `reader-tick`: a tick asks no remote; only an act asks, within the
  floor and the backoff, in one call.
- `remote-branch`: a round that acts asks the remote before it forms or
  lands; a round that only waits reads the branch as last fetched.
- `remote-records`: a round whose remote's refusal stands advances
  nothing, and a refused write fetches its ref again.

## Out of scope

- The age of the copy in the overview and on the socket: change
  `sluice-host-gives-the-age-of-its-copy-of-each-repository`, which
  needs this one.
- The head ask on the socket, and a command that asks a refresh: change
  `sluice-host-answers-the-head-of-a-branch-as-the-remote-holds-it-now`.
- Events in place of a round's fetch while it waits on another host or
  system: change `sluice-host-learns-what-a-round-waits-on-from-events`.
  Until it lands, such a round asks one time in each floor at most, and
  a host with nothing in play learns of another host's submission at
  its next act.
- The refresh of the copies, the clone root and the floor as host
  settings: change
  `sluice-host-refreshes-the-copies-where-the-host-turns-it-on`. The
  floor is 10 seconds here.
- Pushes of the host's own writes, its sign of life among them, which
  the decision leaves as they are.

## Impact

- `crates/sluice/src/profiles/fetches.rs`: the fetcher, its floor and
  its backoff.
- `crates/sluice/src/profiles/pushed_refs.rs`, `remote_refs.rs`,
  `records.rs`, `branches.rs`: asks through the fetcher, every other
  read from the copy.
- `crates/sluice-seams/src/lib.rs`: `Branch::ask`.
- `crates/sluice-core/src/step.rs`, `ops.rs`, `lib.rs`: the round that
  acts asks, every other round reads as held; a submit asks.
- `crates/sluice/src/host_process/`: no reading asks.
- `crates/sluice-fakes/src/lib.rs`: an ask counted as a fetch.
- `crates/sluice/moon.yml`: the count's task in `check-static`.
- The site's pages that say a round or a pass fetches.
