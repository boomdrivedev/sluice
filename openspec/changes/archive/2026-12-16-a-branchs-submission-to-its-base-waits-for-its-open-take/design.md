## Context

See proposal.md for why. The rule is
`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`.
A take is what
`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`
made: a submission by name of the base a branch follows, written into
that branch's records.

What sluice has now:

- `Sluice::submit_group` (`crates/sluice-core/src/ops.rs`) is the one
  path every submission takes: `sluice submit` from a worktree, by name
  (`--head`) and for several worktrees, the host process's intake, and
  a pull request's intake. `submit` is a group of one. It reads each
  head's session, refuses what the heads and the branch refuse
  (`SubmitRefusal`), publishes each head, allocates the numbers, takes
  the branch's lock with `wait_lock`, and writes every submission in one
  `update` of the branch's records.
- A head's work is its session's `from.worktree`: the branch of the
  worktree, or the branch named, since a submission by name is the
  branch's own work (`a-submission-by-name-is-the-branchs-own-work@949e79f6569c`).
  A pull request's work is `pull/<n>`.
- `crates/sluice-core/src/takes.rs` holds the take's rules:
  `is_take_of(s, base)`, `Sluice::follows_by(branch, doc)`, and
  `Sluice::takes_wait(branch, base)`, which holds every take of a branch
  formed into nothing while a submission to the base whose
  `from.worktree` is the branch is not out of the base's queue.
- A landing on a base writes its takes into each following branch's
  records in the base's own round, under the base's lock
  (`write_owed_takes`, from `step_held` and `perform_landing`). A
  caller's take, `sluice submit <branch> --head <base>`, is written by
  that submit under the branch's lock.
- Every refusal at submit exits `2`, writes nothing, and with `--json`
  prints `{"error":{"kind":"refused","message","next"}}`
  (`crates/sluice/src/told.rs`). The words and the way on of each
  refusal are `refusal` and `refusal_next` in `crates/sluice/src/lib.rs`,
  and a pull request's are `refusal_word` in
  `crates/sluice/src/profiles/github/pulls.rs`.

## Goals / Non-Goals

**Goals:**

- No submission of a branch's own work to its base is written while a
  take of that base into the branch is open, from any caller, unless
  the take waits behind the branch's own submission already in the
  base's queue.
- The two halves of the rule read one definition of a branch's work, of
  a take and of the branch's own submission in its base's queue.

**Non-Goals:**

- A change to flume, or to the take's own half of the rule.
- A refusal of a forecast, or of a pull request's submission (see
  proposal.md).

## Decisions

### 1. The refusal is in `submit_group`, with the other refusals

`SubmitRefusal` gains `TakeOpen { branch, base, takes }`, where `takes`
is each open take's number and state, in the branch's order. For each
head, `submit_group` reads the head's work branch's records as the host
holds them. Where that branch follows the branch submitted to, and its
records hold a take of it that is not out (`!State::is_out()`: not
landed, withdrawn, failed or conflicting), the head is refused with
`TakeOpen`. A group refuses the act whole, as for any refused head.

- Not taken: a refusal in the command line alone. The host process's
  intake and a group act would pass it.
- Not taken: a refusal of every open submission by name of the base,
  whether or not the branch follows it. A branch that follows no base
  has no take, so no take waits behind its own submission either, and
  the two halves would disagree about what a take is.

### 2. One reading of the branch's work for both halves

`takes.rs` gains two functions that both halves call: the open takes of
`base` in a branch's records, and whether the base's records hold a
submission, not out of the queue, whose `from.worktree` is the branch.
`takes_wait` is rewritten on the second, and the refusal uses both. Both
cite `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`.

### 3. A resubmission the take waits behind is taken

Where the base's queue already holds the branch's own submission, the
refusal does not apply. Every take of the base on the branch waits
behind that submission, formed into nothing, and the resubmission's one
write withdraws the earlier submission and adds its own, so the take
never sees the branch's work out of the queue. The invariant names a
take that waits behind the branch's own submission as not breaking it.

- Not taken: refusing the resubmission too. An agent would have to
  withdraw its queued submission and wait for a take that runs nothing
  to be decided before it could replace its own head.

### 4. Checked again under the base's lock

The check runs twice: once with the other refusals, before any head is
published or numbered, and again after `wait_lock` of the base and
before the `update`, reading the branch's records and the base's records
afresh. sluice's own take is written only by a round of the base, which
holds the base's lock, so no landing on the base can write a take into
the branch between the second check and the write. A head refused at the
second check leaves its head published and its numbers unused.

- Not taken: the check under the lock alone. Every refused head would be
  published first.
- Not taken: the check before publishing alone. A landing on the base
  during the publish's push would leave a take open beside the written
  submission.
- Not taken: taking the base's lock before publishing, with one check.
  Every submit would hold the base's lock through a push to the remote,
  and the base's rounds would pass over the base as busy for that long.

### 5. A caller's take written meanwhile is not locked out

A caller's take is written under the branch's lock, not the base's. One
written, and formed by a round of the branch, between the second check
and the base's write, runs beside the branch's submission. The window is
one write of the base's records, and flume, the caller that asks takes,
asks none while its base place's own submission is open.

- Not taken: holding the branch's lock too, nested under the base's.
  No write of sluice holds two branches' locks now, and a branch made
  again from the branch made from it would deadlock the two.

### 6. The words

`refusal` says, for one open take:
`refused: bolt/x takes main in as #5, queued: a submission of bolt/x to main is taken once #5 is decided`,
and for two:
`refused: bolt/x takes main in as #5, testing, and #6, waiting: a submission of bolt/x to main is taken once each is decided`.
The states are the words `sluice status` gives (`State::word`).
`refusal_next` gives `sluice wait <id> --branch <branch>` for the newest
open take, which is decided last and which a wait follows through any
newer take that replaces it, then `sluice status <branch>`.
`refusal_word` says `its branch takes <base> in as #5, queued`. No pull
request's work is a branch's, so a pull request never meets it, and the
arm keeps the match whole.

### 7. sluice owns the refusal

With this change, sluice refuses for every caller, and flume's refusal
of a base place's retry while its take is open answers the same
question (`a-rule-two-tools-apply-has-one-owner@9141538ac2c2`). sluice
owns it: its records hold the take and the submission, and it is the
only tool that writes either. The change proposes to Boom a new version
of `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once`
that says sluice refuses the branch's submission for every caller and
flume relays that refusal for a base place, keeping no check of its own.
That decision guides flume's work, so it goes to Boom. Every other
decision here is what this change builds, and stays in it
(`boom-holds-an-invariant-or-a-decision-only-where-it-guides-other-work@4dcc6e3ee1d4`).

## Risks / Trade-offs

- [Existing tests that submit a following branch to its base after a
  landing on the base now meet the refusal] → the apply stage lands or
  withdraws the take first where the test is about something else, or
  makes the branch with `follow_base = false`.
- [Across hosts, the check reads the branch's records as this host holds
  them, and a take another host wrote since is unseen] → the take's own
  half reads the base's records the same way. A take formed so is
  withdrawn `by` `landing` once the base lands the branch's work, as
  now.
- [A refusal at the second check leaves its head published on the
  remote, where only a submission's finishing deletes it, and its
  numbers unused] → it happens only where a landing on the base wrote a
  take during the submit's own publish. The ref is the one a later
  submit of that head publishes again, whose finishing deletes it, and a
  number left unused is never given again.

## Migration Plan

Nothing to migrate. A host that runs this sluice refuses from then on.
A submission written before it stays as it is, and the take's half of
the rule holds the take behind it. Rollback is the previous sluice,
which takes the submission.
