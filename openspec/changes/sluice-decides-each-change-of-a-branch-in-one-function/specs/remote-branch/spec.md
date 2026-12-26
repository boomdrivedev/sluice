## ADDED Requirements

### Requirement: A refused ask stops a round's acts alone

While the remote's refusal of the last ask stands, a round of a branch
with a remote SHALL form and land nothing, and one that would SHALL fail
saying the read failed, once it has kept its lead where that is due. A
round that does not act SHALL read its copy and keep its lead, as it
does while the remote answers. Every read SHALL still show the branch's
records.

#### Scenario: A lead whose remote refuses it for ten minutes

- **WHEN** this host leads `main`, a combination of `main` is under test
  in a run this host holds, and `origin` refuses every ask for ten
  minutes
- **THEN** each round reads its copy, this host keeps its lead, and no
  other host lapses the run's claim or takes the lead
  (`a_round_that_does_not_act_keeps_its_lead_while_a_refusal_stands` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: A round that would act keeps its lead

- **WHEN** this host leads `main` with a combination under test in a run
  it holds, its lead is due to be kept, and a round that would form a
  combination behind it has its ask of `origin` refused
- **THEN** the round keeps the lead and does nothing else, and fails
  saying the read failed (`a_refused_act_still_keeps_the_lead` in
  `crates/sluice-core/src/step.rs`)

### Requirement: Only the branch and what other machines need reach the remote

sluice SHALL push nothing to the remote but the branch's landing commits
and, for a branch with signers and a remote, refs under `refs/sluice/`:
the heads and combinations that another machine needs, and the ref that
names the branch's lead. It SHALL push no other ref, and SHALL keep no
record of a branch, no run record and no output on the remote.

#### Scenario: Nothing else is pushed

- **WHEN** three submissions are queued, tested and landed on a branch
  with a `remote` which has no signers
- **THEN** the remote holds only the branch's new commits, and no other
  ref on the remote changed

#### Scenario: A branch with signers

- **WHEN** three submissions are queued, tested and landed on a branch
  with signers and a remote, and one host is up
- **THEN** the only refs that sluice changed on the remote are the
  branch and `refs/sluice/lead/<branch>`

## MODIFIED Requirements

### Requirement: Every round reads the branch from its remote

For a branch with a `remote`, a round SHALL ask the remote before it
writes a combination the records lack or a landing, joining an ask
within the floor. Where the ask brings a revision other than the one the
round decided on, the round SHALL decide again, and SHALL form on the
revision brought where it holds the branch's last landing; one that does
not holds the branch (121). Every other read SHALL be as last fetched,
and the policy read from the revision read (56).

#### Scenario: The remote cannot be reached

- **WHEN** a round that would form a combination asks the remote, and
  the ask fails
- **THEN** the round forms and lands nothing, its output says the fetch
  failed, and checks already running keep running

#### Scenario: A round that waits on its own run

- **WHEN** `main` is on `origin` with a combination under test in a run
  this host holds, and another host lands on `origin`'s `main`
- **THEN** each round while the run goes reads `main` as last fetched
  and asks `origin` nothing, and the round after the run ends asks
  `origin` before it writes its landing, finds `main` moved, and forms
  the combination again on the revision found

#### Scenario: The remote moved before a round forms

- **WHEN** `main` is on `origin`, a submission is queued, and another
  host lands on `origin`'s `main` after this host last fetched it
- **THEN** the round asks `origin` before it writes the combination,
  decides again, and forms it on the revision the other host landed
  (`a_round_decides_again_on_what_its_ask_brought` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: The remote holds a copy older than the last landing

- **WHEN** the remote's branch is a revision that the branch's last
  landing descends from
- **THEN** the round forms nothing on the remote's revision, lands
  nothing, leaves the local branch where it is, and reports both
  revisions

### Requirement: A submit reads the branch fetched, and a read outside a round as this host last fetched it

A submit SHALL read a branch on its remote fetched and judge the
submission there, so the next submit takes the work with no round run.
Status, the overview, `sluice` with no command, and what a watch or a
wait shows SHALL read its policy at the remote's revision as this host
last fetched it, never where its records last saw it (see
branch-refusal), and SHALL fetch nothing, so they read it whole once a
fetch on this host, a submit's among them, has brought the pushed
revision (56, 124, 129).

#### Scenario: A quiet branch this host fetched is read whole by status

- **WHEN** `main` is on origin, nothing is queued, `main`'s records last
  saw `R1`, whose policy has a `[[checkout.cache]]` table, and this
  host's `origin/main` is at `R2`, which removes it
- **THEN** `sluice status main` and `sluice overview` show `main` whole,
  nothing is fetched, nothing is written, and no round has run

#### Scenario: A quiet branch this host never fetched takes a submit

- **WHEN** `bolt/x` is on origin, nothing is queued, `bolt/x`'s records
  last saw `R1`, whose policy has a `[[checkout.cache]]` table, origin's
  `bolt/x` is at `R2`, which removes it, and this host's `origin/bolt/x`
  is still `R1`
- **THEN** `sluice status bolt/x` refuses it naming `R1`; `sluice submit
  bolt/x --no-wait` from a worktree on a branch of its own takes the
  submission; and `sluice status bolt/x` after it shows the submission
  queued, with no round run

## REMOVED Requirements

### Requirement: Only the branch reaches the remote

**Reason**: "Only the branch and what other machines need reach the
remote" states it for a branch's records as they are, without the
scenarios that they made untrue.

**Migration**: Read "Only the branch and what other machines need reach
the remote" in this spec.
