# Design

## Context

`finish_run` in `crates/sluice-core/src/step.rs` reads a run's report. It
takes out each check whose key names a file the tree does not hold, the
lacking checks, and calls `hold_on_key` before it reads the run's
verdict. `judge` then reads a combination with a failed check as failed.
But `arrange` leaves each entry of `key_held.ids` out of the chain, drops
its candidate as obsolete, and looks for a culprit in the chain alone.
So the failure is recorded and nobody is blamed for it. That is the
fault of 2026-12-22.

A hold is kept once, in `branch.json`'s `key_held`: the check, the file,
the profile's words, the revision, the entries and since when. The log
says its start and its end. This change adds no second record of a hold.

A landing that the forge refused is the nearest thing sluice already
tells and that decides no outcome. Its notice goes through the round's
outbox, is one delivery of the submission's drive, is pushed once and is
collected by `sluice inbox`
(`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).

## Goals / Non-Goals

**Goals:**

- One place decides that a branch holds, after the failures are read.
- One place decides who is told, from the hold's own record.

**Non-Goals:**

- A new way to reach a session, or a new state of a submission. A held
  submission stays `waiting`, and `sluice/submission@1` keeps its ten
  states.

## Decisions

### D1. The hold is decided after the failures

`finish_run` no longer calls `hold_on_key`. It takes the lacking checks
out of the report where it does now, so nothing is recorded under their
keys, and returns the one the branch would hold on. Each of its two
callers, `poll` and the report of a host that does not lead, opens or
joins the hold once it has read the runs of the combination that ended.
It does so only where none of the combination's runs failed.

A run failed where a check of it is read failed on a key that the tree
bears out, or where its time limit ended it. A check refused under a
forged key (`Refused` with no `file`) is no such failure: its key is not
borne out. Beside a lacking check it holds, as it does today, and it is
blamed when its combination is formed again. Checks that the bound on
runs in a row reads failed carry no key, and are no such failure either.

The combination then reads failed with its entries in the chain, so
`arrange` blames as it does for every failure
(`a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`).
The rest are formed again without the culprit. If the check still lacks
its file, that run opens the hold.

A combination holds the entries ahead of it too. Where one ahead failed
and its entry is still to be blamed, as where later work mends what that
entry broke, a hold would take the entry out of the chain unblamed. The
later combination opens no hold then. The entry is blamed, the rest are
formed again without it, and their own run opens the hold.

A lacking check in a run that failed has no outcome, and its why is the
profile's words alone. `key_held_why`'s "so the branch holds" is said
only where it does.

- Not taken: keep the hold first, and have `arrange` look for a culprit
  among held entries. The branch would then both blame and hold for one
  run, which the claim rules out, and the entries behind the culprit
  would wait on a hold that their own run may not need.

### D2. Who a hold keeps waiting

The entries a hold keeps are those in `key_held.ids`, and each entry
that is `after` one of them, directly or through another. `arrange`
already reads both to leave them out of the chain. That reading becomes
one function of `Line`, which `arrange`, the telling and the inbox use.
An entry left out for another cause, a take that waits or a missing
approval, is not among them.

### D3. Told once, from the hold's record

`KeyHold` gains `told`, the entries told of it, left out of the file
where empty. In each round, after the chain is arranged, each kept entry
that is not in `told` gets one outbox item, and goes into `told` in the
same write. So a hold opened by another host's report, an entry that
joins, and an entry submitted later are told alike by the lead's next
round. A hold that stood before this version is told at its first round.

A submission by name has no session and is owed to no reader:
`push_outcome` already queues nothing for it.

- Not taken: queue the item where an entry enters `ids`. An entry queued
  after a held one never enters it, and two callers would tell.
- Not taken: read the drive's store each round for who was told. The
  store lets a done delivery go, so a hold that outlasts it would be told
  again.

### D4. The notice is a delivery, as a refused landing's is

`Decided` and `DecidedRecord` gain `Held { check, file }`, whose word is
`held`. It decides no outcome: `Submission::decided` never gives it. The
item's key is `<id>:held-<start>`, `<start>` the hold's `since` as
`20261222T101500Z`, which holds no `:`. A later hold starts later, so it
has its own key, and weir's `record` does not take it for the first.
`perform_outbox` records it, pushes it once and lets the item go, with no
change. The pane's line ends with `sluice confirm <key>`, as each does.

- Not taken: a push with no delivery. A session that is blocked, on
  another host or in no multiplexer would never be told.

### D5. The inbox gives it only while the hold stands

`owed_in` passes over a submission that is not decided. It now also takes
one whose key is of the standing hold, where the hold keeps it.
`decided_of` reads a `held-` key from its outbox item or from the
standing hold, and from nothing else. Today it falls back to the
submission's own outcome for any key, which would hand over `1:landed`'s
words under the hold's key.

A hold's notice that was never confirmed after the hold ended is handed
over by nothing. The confirmation of the submission's outcome passes it,
since the outcome lies later in the store
(`a-reader-keeps-its-own-position`). `sluice wait` does not end for a
hold.

### D6. The operator

sluice tells the operator of the queue's own fault with one line on the
host's log as it begins, and in `sluice status`
(`a-run-whose-gate-never-started-blames-no-one`). A hold is told the same
way: the round whose write first puts an entry in a hold's `told` says
one line through `Deliveries::say`, after that write stands. A write that
was refused says nothing, and the next round says it. `sluice status`
already shows the hold.

### D7. A pull request

Intake renders each request's `sluice` check from the branch's status,
which carries `key_held`. `queue_shown` says the hold for a submission it
keeps, with the status `Queued`, so each round shows the same. `notify`
renders the same words, posts no comment, and confirms on receipt as the
driver does for each post.

## Risks / Trade-offs

- A sluice of an earlier version on another host cannot read an outbox
  item of the kind `held`. → The item stands only from a round's write
  until that round's push, as `refused` did when it came. Hosts that
  share a branch take the version together.
- An earlier sluice that leads the branch drops `told` at its write, so a
  hold can be queued again. → Its key is the same, so weir's `record`
  adds nothing, and a notice already handed over is not pushed again.
- sluice stops between the write of `told` and the log's line. → The
  operator's line is lost. `sluice status` and the branch's log still
  say the hold.
- A hold's notice that its session never confirms stays listed under its
  reader in `sluice status` until a later confirmation, as each owed
  notice does.
- flume passes over a waiting submission's notice until its own change.
  → It names it in its status and takes every other outcome.
