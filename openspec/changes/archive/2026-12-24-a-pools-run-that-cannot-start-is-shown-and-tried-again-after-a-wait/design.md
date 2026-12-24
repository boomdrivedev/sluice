# Design

## Context

See proposal.md for the motivation. What the code does today:

- `Sluice::not_started` (`crates/sluice-core/src/step.rs`) ends a host's
  run whose tests could not start, and notes the fault through
  `start_failures::note`, one entry per host. `write_running` ends it
  through `start_failures::end`.
- A pool's run is started by `sluice job run` on the pool's machine,
  which writes no state. It leaves a file `why`. `sluice job record`, or
  the leading host through `record_ended`, reads it (`job.rs`, `record`)
  and ends the run through `Sluice::end_read` as `Unsigned::Uncounted`.
  Nothing there notes a fault.
- The words of `why` are "could not start: " and the step's words. The
  step itself, `StartFailed::step`, is dropped in `Started::NotRun`.
- `launch_on_pools` picks the first pool that may take an open run, at
  every round. A round comes every one to three seconds while work is in
  play, so a run that waits needs no timer of its own.
- `claimable` says whether this host takes a run. `takeable`, which
  decides whether an open run is ended as untaken, reads `may_claim`.

Claims that bind this change:
`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`,
`runs-are-claimed-earliest-first@cb97d91bee10`,
`a-pools-job-start-is-its-claim-and-a-lost-job-lapses@2c6ae21c12a2`,
`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`
and `a-pool-names-the-setup-of-its-machines@6ba3a963658c`. The change
departs from none of them, and it proposes no claim: the first already
states the rule.

## Goals / Non-Goals

**Goals:**

- One list of faults and one rule for the wait, for hosts and pools.
- The records alone say who waits and until when, so a new lead and
  every reader see the same.

**Non-Goals:**

- A host's checkout that could not be made stays as it is: no outcome,
  no fault, tried at the next round. The brief changes what counts for a
  pool and keeps what counts for a host.
- A pull request's head run writes no state, so it keeps no fault.
- No stop after a number of failures, and no notice to a session. The
  claim tells no session, and a passing fault of the network must not
  hold the queue until a person comes.

## Decisions

### 1. The entry

`StartFailure` in `branch.json`'s `start_failures` gains fields, each
with a default, so an entry of an older sluice reads as one with no wait:

| Field | Holds |
|---|---|
| `host` | the host's name, or `pool/<pool>` |
| `system` | the run's system, left out where the policy names none |
| `asked` | `true` where an asked check's run failed, else left out |
| `wait` | the length of the wait, in seconds |
| `next_at` | the time of the next try |
| `first` | the revision of the first combination in the queue when the wait began, left out where the queue had none |

An entry's key is `host`, `system` and `asked`. `pool/` is the prefix a
claim already has, and no host's name begins so (`lapse` and the beats
rely on it), so a pool never reads as a host. The events `start-failed`
and `started-again` gain `system` the same way.

Not taken: a second list for pools. Each reader would read two lists for
one kind of fault.

### 2. What begins a fault for a pool

`JobRead` gains `start`, one of three: the run started, it could not
start with this `StartFailed`, or nothing says. `record` fills it:

| Handed over | `start` |
|---|---|
| a report, or a bundle | started |
| `why` says that the executor or the job stopped | started |
| any other `why` | could not start, at the step in `step`, else `start` |
| no report and no `why` | nothing says |

`end_read` notes or ends the fault in the write that ends the run, so
the two never disagree, and warns the operator where the fault begins,
as `not_started` does. The words are those of `why` without the leading
"could not start: ", through `capped`. A claim that no longer holds the
run writes nothing, as now.

A refused dispatch is a run that the pool could not start, so
`perform_dispatches` notes it too, with the step `dispatch`, in the write
that ends that run. The round still fails with the forge's words. A
dispatch whose answer was not read notes nothing, since the job may run.

A combination whose tree names a setup that sluice does not list, or no
such pool, gets no job (`Sluice::setup_unread`). It is a run that the
pool could not start too, noted by the same `note_unstarted` with the
step `setup`, so it has the run's system and the wait, and the tree is
read again at the next try. The round goes on.

### 3. The step crosses in a file of its own

`Started::NotRun` carries the `StartFailed`, `no_report` takes a step,
and `sluice job run` writes `step` beside `why`. A checkout that could
not be made is `checkout`, a machine with no room is `room`, and a tree
whose setup cannot be read is `setup`: on a pool nothing else would show
them, and each start costs a job. `why`
keeps its form, so an older host reads a newer job, and a newer host
reads an older job as `start`.

Not taken: one JSON file in place of `why`. An older host would read no
why, and count the run as a lapsed claim.

### 4. The setup's failure

sluice's action installs the setup before `sluice job run`, so only the
action can say why an install failed. The files `why` and `step` are the
whole contract: the action writes "could not start: " and its words to
`why`, and `setup` to `step`, in the directory that its post step keeps
already as the artifact `sluice-run`. sluice reads them as it reads those
of `sluice job run`, and knows nothing of who wrote them.

Not taken: a flag that has `sluice job setup` write the files. It would
cover the command's own failure and not the install's, so the action
would need the second path anyway.

### 5. What ends a fault

- A host's: a run of the branch that it starts, whatever the system, as
  the claim says and `write_running` does now.
- A pool's: `end_read` with `start` as started, for that pool and system,
  asked or not. The `running` that the lead writes from the job's own
  start does not end it, because the setup and the equipping follow. An
  asked run that starts ends the queue's fault at `setup` too, and the
  queue's next try begins that fault again, at one minute, with one more
  line to the operator. A run that ends with no job, since its
  combination changes nothing it reads, is no start: it writes no fault
  and ends none.

### 6. The wait

`start_failures::note` sets it. The first failure waits 60 seconds. A
further one waits twice the last `wait`, 1800 seconds at most. A run
claimed at or before the time the standing wait began (`next_at` less
`wait`) counts in `runs` and leaves the wait as it is, so four jobs sent
together count as one try. A run with no claim of its own, on a branch
whose records are the host's files, is read by the time of its failure:
before `next_at`, with `first` still the first combination, it leaves the
wait as it is. A run tried after `first` changed began a try of its own.

`start_failures::waits(standing, who, system, asked, first, now)` is the
one reader of the rule. It answers the time of the next try, or `None`
where:

- no entry has that `host` and `system`. For a combination's run, only an
  entry with no `asked` counts. For an asked run, either does, but for an
  entry with no `asked` whose step is `setup` now: each tree names its own
  setup, so the fault says nothing of the asked run's tree. A setup that
  could not be installed has the same step, so an asked run then costs one
  job before its own fault makes it wait.
- `now` has reached `next_at`, or `next_at` cannot be read.
- `first` differs from the revision of the queue's first combination now.

The first combination is the first of the branch's chain, by its
revision. A run tried again belongs to the same combination, so its
revision stands. A new base, a withdrawal or a landing changes it.

Not taken: a wait held in the memory of the lead or in `pool_waits`,
which each host keeps for itself. A new lead would start at once, and
`sluice status` on another host could not say the next try.

### 7. Who asks it

- `claimable` takes the line and asks for this host. `may_claim` does
  not, so `takeable` still reads a host that waits as one that may take
  the run, and no wait ends an open run as untaken. `note_declined` reads
  `may_claim` too, so a host that waits is not said to turn a run down.
- `claimable` is the one gate of `choose_starts`, of the claims of a host
  that does not lead, and of `claim_asked`, so each keeps the wait.
- `launch_on_pools` leaves out a pool that waits as it picks the first
  pool, and leaves out a live host that waits as it counts rooms. The
  next pool in the policy's order gets the run. Where this host waits,
  `could` is false for it, so the pool's usual start is not waited for on
  its account. Only for the pool then chosen does it read which checks
  the combination cannot change (`Sluice::spared`), so a run that waits
  costs no reading.
- The wait is by branch and system, so it holds each later combination of
  the branch on that system without a rule of its own.

### 8. What a reader sees

`Status::start_failures` and a new `BranchView::start_failures` give each
entry as a view: `host`, `system`, `asked`, `step`, `words`, `since`,
`runs`, and `next_at` only while the wait stands. `wait` and `first` stay in
`branch.json`. One function picks a submission's: of the entries with no
`asked`, each whose system has no run of the submission's combination
claimed, running or passed; all of them where no combination of it is
under test; none once it is decided. Checks that passed with nothing run
settle a system only where no other run of the combination is on it.

`words::start_failed` says all of them, with the next try:

```
could not start: 5 runs of main on pool/forge (linux-x64) since 2026-12-23T12:37:10Z, its equip failing, so nobody is blamed and its submissions wait to be tried again at 2026-12-23T13:20:00Z: proto install: could not be run: No such file or directory
```

With no wait it says "wait to be tried again", as now. `sluice status
<n>` and `sluice wait` print the line under the submission's own.
`sluice wait` prints it again only when the set of entries, a step, words
or `next_at` changes, held beside `said_hold`.

## Risks / Trade-offs

- [A fault cured in one minute still waits up to thirty] → A change of
  the first combination ends the wait, and the next try's time is shown.
  A branch whose pool is cured tries at that time with no command.
- [A withdrawal at the front makes one more try each time] → One job for
  each change of the front, not one each round.
- [Existing tests try a failed start again at the next round] → Their
  world's clock moves past the wait. Task 3.5 names each such test.
- [An open run that waits still reads "waiting for room since"] → The
  fault's line beside it says who waits and until when.
- [Until sluice-action writes the two files, a failed install reads as a
  lapsed claim and counts toward blame] → That is what happens today, and
  sluice needs no further change when the action has it.

## Migration Plan

Nothing to migrate. An older sluice that leads the branch passes over the
new fields and keeps no wait. An older pool's job hands over no `step`.
