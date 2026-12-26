# remote-branch Specification

## Purpose

A branch whose shared copy lives on a remote, such as `main` on GitHub:
sluice reads it from the remote every round and lands on it by a push
that succeeds only if the branch has not moved.

## Requirements

### Requirement: A branch names its remote in its policy
A branch's policy SHALL accept `remote`, the name of a git remote, under
`[branches."<pattern>"]`. A branch with no `remote` SHALL behave exactly
as a local branch does today. A `remote` naming no configured remote
SHALL be refused with a message naming it.

#### Scenario: No remote, no change
- **WHEN** a branch's policy has no `remote` and a submission passes
- **THEN** the submission lands on the local branch and nothing is fetched or pushed

#### Scenario: An unknown remote is refused
- **WHEN** a branch's policy says `remote = "nowhere"` and the repository has no remote of that name
- **THEN** the round lands nothing and its output names `nowhere`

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

### Requirement: The host's own branch is a copy nothing is read from
For a branch with a `remote`, the remote's revision is the branch; the
host's own branch of that name is sluice's copy of it, from which
nothing is read: no combination is formed on it, no policy is read from
it and no submission is judged by it. Reading SHALL write no ref but the
remote-tracking ref and, as the copy's levelling says, the copy (124).

#### Scenario: A combination is formed on the remote's revision
- **WHEN** the remote's `main` is ahead of the local `main` and a submission is queued
- **THEN** the combination tested is the remote's `main` plus the submission, and the local `main` equals the remote's after the submission lands

### Requirement: A landing is a leased push
For a branch with a `remote`, a landing SHALL push the landing commit to
the remote's branch, accepted only if the remote's branch is still the
revision the combination was formed on. The submission SHALL read landed
once the remote accepts the push, whatever happens to the host's copy
after it; the copy SHALL then be levelled to the landing commit as the
copy's levelling says, and a failure to level it SHALL be reported
beside the landing, never as the landing's failure (122, 124).

#### Scenario: The push is accepted
- **WHEN** a submission's combination passes and the remote's branch has not moved
- **THEN** the remote's branch is the landing commit, the local branch is the same commit, and the submission reads landed

#### Scenario: The copy cannot be set after the push
- **WHEN** a submission's landing push is accepted and git holds the lock on the host's `bolt/x` at that moment
- **THEN** the submission reads landed, and `sluice status bolt/x` says this host's `bolt/x` is behind the landing and why

#### Scenario: The branch moved outside the queue
- **WHEN** someone pushes to the remote's branch after the combination was formed and before it lands
- **THEN** the push is refused, the refusal is reported, the submission is not landed, and the next round tests the submission again on the new revision

### Requirement: An unsettled landing is settled from the remote
When a landing's push fails for any reason other than a refusal, or
sluice stops between the push and recording it, the next round SHALL
fetch the branch and record the submission landed if the remote's branch
holds the landing commit, and form the chain again otherwise.

#### Scenario: Stopped after the push
- **WHEN** the push was accepted but sluice stopped before recording it
- **THEN** the next round finds the landing commit on the remote and records the submission landed, without testing it again

#### Scenario: The push never reached the remote
- **WHEN** the push failed because the remote could not be reached
- **THEN** the next round finds the remote's branch unchanged, lands the submission then, and does not test it again

### Requirement: A branch missing on its remote is refused, naming how to make it
A submission or a forecast on a branch whose policy names a `remote` the
remote has no such branch for SHALL be refused with a message saying the
branch is not on that remote and naming the `sluice branch create` that
makes it. A session run asks no remote, so it SHALL refuse such a branch
as one this host never fetched.

#### Scenario: A bolt not yet made
- **WHEN** `bolt/x`'s policy says `remote = "origin"` and origin has no `bolt/x`
- **THEN** `sluice submit bolt/x` is refused with `bolt/x is not on origin; make it with sluice branch create bolt/x --from main`

### Requirement: sluice levels the host's copy at each landing it reads
For a branch with a `remote`, each round that reads the branch at a
revision holding its last landing, or the revision the operator
accepted, SHALL set the host's copy to that landing, from exactly the
value it read there, when the copy is elsewhere; so SHALL the round
that confirms a landing. No round SHALL set it while the branch is held
(121), nothing SHALL write it at any other time, and a worktree that
has checked out the branch keeps its files and index (124, core.20).

#### Scenario: A copy two landings behind is levelled on the next read
- **WHEN** another host lands two submissions on `bolt/x`, this host's `bolt/x` stands at the revision before them, and this host runs `sluice step bolt/x`
- **THEN** this host's `bolt/x` is the second landing, the remote's revision, and a worktree on this host that has checked out `bolt/x` has the same files and index as before

### Requirement: A levelling that fails is tried again until the copy holds the landing
A levelling that fails, on git's lock or for any other reason, SHALL be
tried again by every later round on that host until the copy holds the
landing, and SHALL never be left until the next landing (124, S64).

#### Scenario: Git's lock holds the copy for one round (S64)
- **WHEN** a landing on `bolt/x` is pushed while git holds the lock on this host's `bolt/x`, and the lock is gone before the next round
- **THEN** the landing reads landed, the round after it sets this host's `bolt/x` to the landing, and from then on `sluice status bolt/x` shows nothing behind

#### Scenario: A held branch's copy is left as it is
- **WHEN** this host's `bolt/x` holds two landings that origin's `bolt/x` lacks, and the round holds the branch (S57)
- **THEN** this host's `bolt/x` is unchanged; once the operator accepts origin's revision, the next round sets this host's `bolt/x` to it

### Requirement: The branch's state shows a copy left behind and why
While a levelling on a host has failed and the copy does not hold the
landing, the branch's records SHALL say so for that host: the revision
the copy holds, the landing it lacks, and the failure. `sluice status
<branch>` SHALL show it above the queue in text and under `copy` in
`--json`, and SHALL show nothing of the copy once it holds the landing
(124, S64).

#### Scenario: Status shows the copy behind with git's lock as why
- **WHEN** a levelling of this host's `bolt/x` to `c43609b` failed because git held its lock, and the copy is at `10e4791`
- **THEN** `sluice status bolt/x` says this host's `bolt/x` is at `10e4791`, behind the landing `c43609b`, naming the lock, and `sluice status bolt/x --json` carries the same under `copy`

#### Scenario: The copy levelled clears it
- **WHEN** the next round levels this host's `bolt/x` to `c43609b`
- **THEN** `sluice status bolt/x` and its `--json` say nothing of the copy

### Requirement: A submit from a worktree on a branch sluice lands on submits the remote's revision
A `sluice submit` or `wt submit` from a worktree that has checked out a
branch sluice lands on, whose policy names a `remote`, SHALL submit that
branch as the remote holds it: the submission's head SHALL be the
remote's revision of the worktree's branch, and the submit SHALL push
nothing to that branch and write no ref of it on the host. A copy
behind, ahead or apart SHALL refuse no submit; a worktree holding
anything beyond its commits SHALL still be refused (1, 2, 124).

#### Scenario: A copy two landings behind (S58)
- **WHEN** a worktree has checked out `bolt/x`, whose policy names `remote = "origin"`, this host's `bolt/x` is two landings behind origin's `8079db3`, and the worktree runs `sluice submit main --no-wait`
- **THEN** the submission's head is `8079db3`, origin's `bolt/x` and this host's `bolt/x` are where they were, and the output says this host's `bolt/x` is behind origin's, naming both revisions

#### Scenario: A copy level with the remote says nothing of it
- **WHEN** the worktree's `bolt/x` is at origin's revision and it runs `sluice submit main --no-wait`
- **THEN** the submission's head is that revision and the output says nothing of the copy

#### Scenario: A worktree on a branch of its own is submitted at its head
- **WHEN** a worktree on `unit/a`, a branch sluice lands on nowhere, runs `sluice submit bolt/x`
- **THEN** the submission's head is the worktree's head, as before

### Requirement: A submit says when the host's copy differs from the remote
Where the worktree's head, the host's copy, differs from the remote's
revision it submits, the submit SHALL say so with both revisions and
whether the copy is behind, ahead of or apart from the remote, in text
and under `--json` (124).

#### Scenario: A copy ahead of the remote
- **WHEN** the worktree's `bolt/x` holds a commit origin's `bolt/x` lacks, and it runs `sluice submit main --no-wait --json`
- **THEN** the submission's head is origin's revision, and the document's `copy` names this host's revision, origin's revision and `ahead`

### Requirement: Which remote a branch is on is read from every revision of it the host holds
sluice SHALL read which remote a branch is on from the policy at every
revision of the branch the host holds: its own ref, then each remote's
tracking ref of it as last fetched. The branch SHALL be on the remote any
of them names; a revision that lags, holds no policy, or names no remote
SHALL decide nothing against one that names a remote. No fetch SHALL be
made to decide it (124).

#### Scenario: A host's copy from before the policy file
- **WHEN** this host's `main` is a revision from before the repository had `.config/sluice.toml`, and `origin/main`, as last fetched, holds a policy whose `[branches.main]` says `remote = "origin"`
- **THEN** `main` is read as origin's branch: a round fetches it from origin and forms on origin's revision, under the policy there, and this host's `main` is not read

#### Scenario: A host's copy whose policy names no remote yet
- **WHEN** this host's `main` holds a policy naming no `remote` for `main`, and `origin/main` holds a later policy saying `remote = "origin"`
- **THEN** `main` is read as origin's branch

#### Scenario: A bolt another host made
- **WHEN** only `origin/bolt/y` exists on this host and its policy names `origin`
- **THEN** a submission to `bolt/y` is accepted and lands on origin's `bolt/y`

#### Scenario: No revision names a remote
- **WHEN** this host's `main` and `origin/main` both hold policies that name no `remote` for `main`
- **THEN** `main` is a branch in local refs, read from this host's `main`, and nothing is fetched or pushed

#### Scenario: Deciding fetches nothing
- **WHEN** `origin` cannot be reached and `origin/main`, as last fetched, holds a policy saying `remote = "origin"`
- **THEN** sluice reads `main` as origin's branch without trying origin, and only the read of the branch that follows tries it, failing as an unreachable remote does

### Requirement: Revisions naming different remotes are refused, naming both
When two revisions of a branch the host holds name different remotes for
it, sluice SHALL refuse to read, land on or make anything on the branch,
and the refusal SHALL name each remote and the ref whose policy named it.

#### Scenario: Two remotes named
- **WHEN** this host's `main` holds a policy saying `remote = "origin"` and `upstream/main` holds one saying `remote = "upstream"`
- **THEN** `sluice step main` lands nothing, moves nothing, and its output names `origin` with `main` and `upstream` with `upstream/main`

### Requirement: Deciding which remote a branch is on reads each policy only as far as it needs
To decide which remote a branch is on, sluice SHALL read each revision's
policy only as far as the deciding needs: the `remote` its `[branches]`
table names for the branch, and whether `[signers]` names a signer. Every
other table and field SHALL be passed over, known to sluice or not, so a
revision refused elsewhere in its policy decides the remote as any other
does. A revision whose `remote` or `[signers]` can't be read SHALL refuse
it, naming the ref and revision (124).

#### Scenario: A copy refused elsewhere still says where the branch is
- **WHEN** this host's own `bolt/x` holds a policy with a `[[checkout.cache]]` table, which sluice no longer keeps, and `[branches."bolt/*"] remote = "origin"`, and `origin/bolt/x`, as last fetched, holds the same policy without that table
- **THEN** `bolt/x` is read as origin's branch, and deciding it says nothing of `[[checkout.cache]]`

#### Scenario: The one revision naming the remote is refused elsewhere
- **WHEN** this host's own `bolt/x` holds a policy with a `[[checkout.cache]]` table and `remote = "origin"` for `bolt/*`, the host holds no `origin/bolt/x`, and origin's `bolt/x` holds a clean policy
- **THEN** `bolt/x` is read as origin's branch, not as a branch in this host's own refs, and a round fetches it from origin

#### Scenario: A remote that can't be read refuses, naming the copy
- **WHEN** this host's own `bolt/x` holds a policy whose `[branches."bolt/*"]` says `remote = 1`
- **THEN** `sluice step bolt/x` lands nothing, and its output names `bolt/x`, its revision, and that `remote` must be the name of a git remote

#### Scenario: Two remotes are still refused when one copy is refused elsewhere
- **WHEN** this host's own `main` holds a policy with a `[[checkout.cache]]` table naming `remote = "origin"`, and `upstream/main` holds a clean one naming `remote = "upstream"`
- **THEN** `sluice step main` lands nothing, and its output names `origin` with `main` and `upstream` with `upstream/main`

### Requirement: A policy refused on the branch's remote refuses the branch until a push there clears it
Once a branch is on its remote, sluice SHALL read its policy whole at the
branch's revision on the remote, fetched, for its gate and every move of
it, and SHALL NOT judge the rest of the policy at the host's own copy. A
policy refused there SHALL refuse that branch's round, naming the branch,
the remote's revision and the refusal. A policy pushed to the remote that
sluice reads SHALL clear it on every host at the next sluice command
that reads the branch, queued or not (56, 124).

#### Scenario: The bolt's own round runs past a copy that lags
- **WHEN** this host's own `bolt/x` holds a policy with a `[[checkout.cache]]` table, origin's `bolt/x` holds a clean policy, and a submission to `bolt/x` is waiting
- **THEN** a round on `bolt/x` reads origin's revision, tests the submission and lands it on origin, and this host's `bolt/x` is levelled to the landing

#### Scenario: A refusal on the remote names the remote's revision
- **WHEN** origin's `bolt/x` holds a policy with a `[[checkout.cache]]` table and a submission to `bolt/x` is waiting
- **THEN** `sluice step bolt/x` lands nothing, runs nothing, and its output names `bolt/x`, origin's revision of it and `[[checkout.cache]]`

#### Scenario: A push to the remote clears the refusal
- **WHEN** origin's `bolt/x` was refused for a `[[checkout.cache]]` table, and a commit removing that table is pushed to origin's `bolt/x` by hand while this host's own `bolt/x` still holds it
- **THEN** the next round on this host reads origin's new revision, tests the waiting submission and lands it

### Requirement: A submission's status names the revision a submit would send

`sluice submit <branch> --status --json --worktree <w>` SHALL print, with the worktree's last submission to the branch, `sends`: the revision a submit from `<w>` would send now. That SHALL be the worktree's head, or, where `<w>` has checked out a branch sluice lands on, the remote's revision of that branch, read as a submit reads it (124). A read of the branch that fails SHALL fail the status read as any read of the branch does. The status read SHALL write nothing (rule core.4).

#### Scenario: A worktree on its own branch

- **WHEN** a worktree's last submission to `main` is queued, and `sluice submit main --status --json` runs there
- **THEN** it prints the submission's record with `sends` the worktree's head

#### Scenario: A worktree on a branch sluice lands on, its copy behind

- **WHEN** a worktree has checked out `bolt/x`, which sluice lands on and keeps on `origin`, this host's copy of `bolt/x` is behind origin's, and `sluice submit main --status --json --worktree <w>` runs after a submit from it
- **THEN** it prints `sends` origin's revision of `bolt/x`, the `head` of that submission, not the worktree's head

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

### Requirement: exec, equip and a release read a branch on a remote as this host last fetched it
`sluice exec`, `sluice equip` without `--at`, `sluice exec --release`
and `sluice release` SHALL read a branch on a remote at its revision as
this host last fetched it, and read the policy, the gate and the release
command at that revision. None of them SHALL ask the remote, so none
fetches
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
`a-branchs-gate-is-read-from-its-current-revision@69972742d595`).

#### Scenario: The remote moved on since this host last fetched it
- **WHEN** `main` is on `origin`, this host last fetched it at `R1`, whose policy names toolchain `a` and requires `#gate`, and `origin`'s `main` is now at `R2`, whose policy names toolchain `b` and requires `#full`
- **THEN** `sluice exec main` runs the checks `R1`'s policy requires, `#gate`, `sluice equip main` asks for toolchain `a` and names `R1`, and neither fetches anything (`exec_reads_the_branch_and_its_gate_as_last_fetched` in `crates/sluice/tests/in_process/exec.rs`; `equip_reads_the_branchs_policy_as_last_fetched` in `crates/sluice/tests/in_process/equip.rs`)

#### Scenario: A release reads the release command as last fetched
- **WHEN** `main` is on `origin`, this host last fetched it at `R1`, whose release command is `sh one.sh`, `origin`'s `main` is now at `R2`, whose release command is `sh two.sh`, and `sluice exec main --release` runs, then `sluice release` in a worktree sluice holds nothing for
- **THEN** each release runs `sh one.sh`, and nothing is fetched (`a_release_reads_the_release_command_as_last_fetched` in `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A branch this host never fetched is refused by exec and equip
Where a branch's policy puts it on a remote and this host has fetched
no such branch from that remote, `sluice exec` and `sluice equip`
without `--at` SHALL refuse it, run nothing and exit 2, saying that
this host's copy of the remote holds no such branch, with the copy's
age as the overview says it. They SHALL fetch nothing to tell
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: A bolt another host made
- **WHEN** `main`'s policy puts `bolt/*` on `origin`, another host pushed `bolt/x` to `origin`, this host last fetched `origin` before that, and `sluice exec bolt/x` runs
- **THEN** it says `refused: this host's copy of origin holds no bolt/x: origin as fetched at <began>`, runs nothing, fetches nothing and exits 2, and `sluice equip bolt/x` says the same and exits 2 (`exec_refuses_a_branch_this_host_never_fetched` in `crates/sluice/tests/in_process/exec.rs`; `equip_refuses_a_branch_this_host_never_fetched` in `crates/sluice/tests/in_process/equip.rs`)

### Requirement: A refused ask stops a round's acts alone

While the remote's refusal of the last ask stands, a round of a branch
with a remote SHALL form and land nothing, and one that would SHALL fail
saying the read failed, and SHALL keep its lead. A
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
  it holds, and a round that would form a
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
