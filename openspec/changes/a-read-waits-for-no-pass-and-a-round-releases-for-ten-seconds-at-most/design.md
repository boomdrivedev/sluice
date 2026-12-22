# Design

## Context

See proposal.md, Why. What the code does today:

- `Tasks::told` (`crates/sluice/src/host_process/tasks.rs`) stamps a
  change on the repository's `Marks` and starts nothing. `Tasks::kept`,
  which every one-shot read goes through, waits for `covers_told()`: a
  pass or a look that began after the stamp and ended. The scheduler has
  one reading in flight, so a change told of during a pass is covered
  only by the reading after that pass.
- After `kept`, a read opens a binding of its own and renders the records
  as the host holds them. It takes no lock that a round holds, but for
  `sluice inbox`, which takes the hold of each drive's deliveries.
- `Sluice::deliver_outcome` (`crates/sluice-core/src/step.rs`) keeps that
  hold while the driver's `notify` runs, which herdr has ten seconds to
  take, one notice after another.
- A round of the branch's lead releases in `perform_closes`, then again
  in `perform_releases`, and does both once in its recovery and once
  after its decision. An instance that does not lead releases in three
  places of `execute`. Each calls `try_releases` with a fresh
  `RELEASING_FOR` and makes a write of its own, and `release_ended` and
  the reopened run in `execute` release with no bound at all.
- The ten-second lines of a change are built: `answer_on` in
  `changes.rs`.

## Goals / Non-Goals

**Goals:**

- A one-shot read's wait depends on the host's own files alone.
- One release step, one time and one write for each round of a branch.

**Non-Goals:**

- A shorter pass, or a pass that does not hold the repository's changes.
- A change of what a watch or a subscription is sent, or when.

## Decisions

### 1. A change has a state read, in a lane of its own

`Tasks::told` stamps the change and sends the scheduler `Job::Told`. The
scheduler starts a **state read** at once on the pool for blocking work,
in a third lane beside the worker's (`flight`) and the look's
(`looking`). It waits for neither, for no settle, and runs too where
passes are taken only when asked and where no worker holds the
repository. One is in flight for a repository. A change told of
meanwhile sets one flag, and one more begins when the first ends
(`one-read-in-flight@46e5af6765be`).

The change's own act already calls `told` before it answers
(`changes.rs`, `commands.rs`) and `Request::Serve` does so for a command
that made its change itself, so every change has one.

- Not taken: a look that may run beside a pass. A look asks the forge
  for pull requests (`pulls.across`), writes what it found over the
  marks that ticks and passes read, and counts as the reading a pass
  follows.
- Not taken: no wait at all, since a read renders the live records. The
  invariant says the change has its own state read, and what the host
  says is current must rest on a read made after the change.
- Not taken: the read's ask starts the state read. The invariant names
  that as a breach.

### 2. What a state read reads

`index::state` opens the repository as the look does (`open_holding`)
and reads each branch's records, what is in play and what is held, with
`pass::in_play` and `pass::held`. It is given no `Pulls`, so it cannot
ask the forge, and the binding is one that holds, so it asks no remote.
It takes no branch's lock. `Tasks::new` takes it as a third closure
beside the binding and the look, and gives each test's fakes one that
records its calls and can be held shut.

### 3. Marks of its own

`Marks` gains the state read's `began` and `ended` stamps and whether it
failed. `covers_told()` is true where the last ended reading **or** the
last ended state read began after the change. `kept_current` and the
answer's `ended` take the later of the two. A state read changes no
other mark: not `began` and `ended` of readings, which `settled()`, the
tick and the backstop read, not `in_play`, and not the refusal or the
stale remotes, which the last pass or look found out by asking.

### 4. A read waits for the changes before its ask, and no later one

`kept` takes the stamp of the last change once, when it is asked, and
waits until a reading or a state read that began after **that** stamp
has ended. Changes that keep coming never hold a read that came before
them. Where the state read that would cover the stamp failed, `kept`
answers at once as not current, and the host's log names the repository
and the words; the next change, look or pass covers it.

The bound `read_for()` stays, as the backstop for a host whose own files
are not read in time.

### 5. The hold of a drive's deliveries is let go for the push

`deliver_outcome` works in three steps:

1. Under the hold: record the delivery, read the store, and decide
   whether the outcome has no hand-over and lies past its reader's
   position.
2. With no hold: `notify`.
3. Under the hold again: read the store afresh, and add what weir's
   `deliver` gives. A reader's position that passed the outcome
   meanwhile adds nothing (`AlreadyConfirmed`).

The branch's lock is held through all three, so no other round pushes
the item (`the-round-pushes-an-outcome-at-most-once@a0cf3c266a25`). An
inbox that runs during step 2 finds the outcome owed and hands it over,
as that claim lets it do each time it runs, and both hand-overs are
recorded.

- Not taken: an inbox that leaves out an outcome being pushed. It would
  miss a landing made before its ask, and a push the carrier refuses
  would have told nobody.
- Not taken: the hand-over recorded before the push. sluice records one
  only on its carrier's word
  (`a-hand-over-confirms-nothing-by-itself@88aae81f24e9`).

### 6. One release step for each round

A round carries a `Releases` in place of the bare `Vec<ReleaseOutcome>`:
the outcomes it reports, whether its release step has run, and whether a
checkout stands untried. One function, `release_round`, gathers

- the checkout of each of this host's ended runs,
- each checkout listed for release,
- each held one whose working copy has gone since, and
- each this host made that no claim of its own holds,

each once, ended runs first, since a landing waits for its runs to
close. It tries them with one `try_releases(…, RELEASING_FOR)` and
writes what became of them, with the runs closed, in one
`write_releases`. It runs once in a round. Asked again in the same
round, it tries nothing, and only says whether a checkout that no round
has tried stands. A step that found no checkout to try and no run to
close has used none of the round's time and made no write, so it has not
run: a start that fails later in that round releases its checkout in the
round, as decision 7 has it.

`perform_closes`, `perform_releases` and `release_all` become this one
function. It runs before the landing, which today runs between the two.

- Not taken: one deadline shared by the separate steps. The time would
  be bounded, but a round would still make several writes, and on a
  remote branch each write is a push.

### 7. When it runs, and what an untried checkout bars

- **The lead's recovery** runs it only where a checkout stands that no
  round has tried: one listed, left or ended with no failed try. A
  checkout whose release failed before is no reason to run it there. It
  bars no claim
  (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`,
  `a-failed-release-holds-its-place-and-never-its-branch@93765c6b99be`),
  and joins the step whenever it runs.
- **After the decision** the round runs it where it has not run.
- **An instance that does not lead** runs it once, after it has read its
  runs' progress and before its claims, so a run that ended or was
  opened again in this round is in it.
- **A start that fails** leaves its run ended with its checkout. Where
  the round's step has not run, it runs then, and the round goes on.
  Where it has, the checkout is left.

While a checkout stands untried after the step, the round starts and
claims nothing, for the rest of that round. A landing goes ahead unless
a run of its own combination has yet to close. A round that left a
checkout counts as having work in play, so the next comes at the
repository's tick and always tries at least one.

`sluice release <checkout>` and a pool job's `start_claimed` are no
round, and release their one checkout as now.

### 8. Changes stay as they are

A change takes `changing.write()`, so it waits for the pass in flight,
with a line every ten seconds. No code changes for it. The end-to-end
test holds a pass with a release command that waits, which is allowed:
one release may take longer than ten seconds.

## Risks / Trade-offs

- [A state read and a pass read the same files at one time] → Each opens
  its own binding, and a read gives one version of a branch's records
  whole. One state read runs at a time for a repository.
- [An inbox and a push both show one outcome to a session] → Only where
  the inbox runs in the seconds the push takes, or in the moment between
  the round's decision and the carrier's start. The outcome's key is the
  same in both, and confirming it once is enough.
- [A checkout listed by a round's own landing waits for the next round]
  → That round comes at the next tick, and starts wait for it.
- [Many failing starts release one checkout a round] → Each round still
  tries one and starts what it can before the next failure. Releases
  that failed hold their checkouts and bar nothing.

## Migration Plan

No record, setting or message changes. `sluice host` hands over to the
new version as at each release, and an earlier version reads what this
one writes.
