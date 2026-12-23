# remote-records Specification

## Purpose
Keeps a branch's state on its remote, under `refs/sluice/`, so every host
that submits to the branch reads and writes the same state and none of
them has to be running for the others to go on (80,
82, 109; C.6 remote refs).

## Requirements

### Requirement: A policy with signers keeps a remote branch's state on the remote
A branch whose queue has no home, and whose policy at its head names a
`remote` in a policy with a `[signers]` table, SHALL have its home on
that remote, its state kept under `refs/sluice/`. A branch with no
`remote`, or in a policy with no `[signers]`, SHALL have its home in the
host's own files. Once a branch has a home, the home its records name
SHALL be where its state is kept, whatever a later policy names, until a
move takes it elsewhere (queue-home; record 0122).

#### Scenario: Signers move the state to the remote
- **WHEN** a policy has `[signers.box]` and `[branches.main] remote = "origin"`, `main` has no home yet, and a submission is made to `main`
- **THEN** origin holds `refs/sluice/state/main`, and the host's own state files for `main` are not written

#### Scenario: No signers, no change
- **WHEN** a policy has no `[signers]` table and `main` names `remote = "origin"`
- **THEN** `main`'s state is kept in the host's own files, and nothing under `refs/sluice/` is pushed

### Requirement: The branch's state is one ref written only from the version read
A branch's state SHALL be one commit under `refs/sluice/state/<branch>`,
its tree the branch's state documents and its id the version. Every
write SHALL push a new commit leased on the commit read, and a write
whose lease fails SHALL be refused and reported as written since, and
SHALL fetch the ref again as a part of the write, so the next read
reads what the remote holds (62, 63).

#### Scenario: Two hosts write from one version
- **WHEN** two hosts read `refs/sluice/state/main` at the same commit and both push a write
- **THEN** exactly one push is accepted, and the other host reads its write as refused and reads the state again

### Requirement: The signers' runs are read as new as the state beside them
A fetch of a branch's state SHALL bring every signer's runs under
`refs/sluice/runs/` in the same fetch: an ask, and the fetch of a
refused write of the state alike. A signer adds a run's record before
the run's end is written in the state, so the runs a host reads beside
a state SHALL never be older than a run's end that state holds.

#### Scenario: A pool's run ends while the lead's write is refused
- **WHEN** `main`'s records are on `origin`, a pool's sign job adds its signed record of a run's pass under `refs/sluice/runs/<signer>` and then writes the run's end, and the lead's next write of `main`'s state, leased on the state it last fetched, is refused
- **THEN** the lead's next round reads the run's end with the signer's record beside it, counts the signed pass and lands the work, and logs no `unsigned` line (`a_round_judges_a_pool_runs_end_on_its_signers_runs_as_new_as_the_end` in `crates/sluice/src/profiles/records.rs`)

### Requirement: Each signer's runs have a ref of their own
Every signer's run records SHALL be kept under `refs/sluice/runs/<signer>`
and only added to. A write there SHALL never be refused because another
signer wrote, and SHALL never wait on the branch's state (109).

#### Scenario: Two signers record at once
- **WHEN** the `box` signer and the `forge` signer each record a result at the same moment
- **THEN** both are kept, one under `refs/sluice/runs/box` and one under `refs/sluice/runs/forge`, and neither write moved `refs/sluice/state/main`

#### Scenario: Two hosts of one signer record at once
- **WHEN** two session hosts that both sign as `sessions` record results at the same moment
- **THEN** both results are kept under `refs/sluice/runs/sessions`, and no earlier result is lost

### Requirement: Submitted heads and open combinations are fetchable by every host
From the moment a submission is written until it leaves sluice, its head
SHALL be on the remote under `refs/sluice/heads/<oid>`. A combination
SHALL be open to claims only while it is on the remote under
`refs/sluice/combinations/<branch>/<id>` (82). Each
SHALL be removed from the remote once nothing needs it.

#### Scenario: A head another host can test
- **WHEN** a session on host A submits to `main`
- **THEN** host B can fetch the submission's head from `refs/sluice/heads/<oid>` before any combination holding it is tested

#### Scenario: Gone once landed
- **WHEN** a submission lands and no combination holds it
- **THEN** its `refs/sluice/heads/<oid>` and every combination ref that held it are gone from the remote

### Requirement: A failed result's output is kept on the remote
The output kept of a failed combination's run and of its tasks SHALL be
pushed under `refs/sluice/logs/<branch>/<run>`, the run's own as `run.out`
beside each task's, and the blamed submission's state SHALL name where to
read it from any host. Only the last 20 failed combinations of a branch
SHALL keep theirs.

#### Scenario: Reading a failure from another host
- **WHEN** a combination fails on host B and its submitter is on host A
- **THEN** `sluice status` on host A shows the failed tasks and reads their output from `refs/sluice/logs/main/<run>`

#### Scenario: The run's output beside its tasks'
- **WHEN** `main`'s records are on `origin`, and a combination's run fails `a:test` or the time limit ends it
- **THEN** `refs/sluice/logs/main/<run>` holds `run.out` with what the run printed, beside `a:test.log` where `a:test` failed (`a_runs_output_is_pushed_beside_its_tasks` in `crates/sluice/src/profiles/remote_refs.rs`)

### Requirement: The state is readable from any host while another is unreachable
`sluice status`, `sluice overview` and every read of a submission SHALL
read the branch's state from the remote, as it was last written, with
no other host running (80). When the remote cannot
be reached, a read SHALL show the state last fetched and say it could
not be refreshed.

#### Scenario: The lead's host is off
- **WHEN** the host that last advanced `main` is switched off
- **THEN** `sluice status main` on any other host shows every submission's state as last written

#### Scenario: The remote is unreachable
- **WHEN** the remote cannot be reached
- **THEN** `sluice status main` shows the state last fetched and says it could not refresh it

### Requirement: A refused ask stops a round's acts alone
While the remote's refusal of the last ask stands, a round of a branch
whose state is on that remote SHALL form and land nothing, and one that
would SHALL fail saying the read failed, once it has kept its lead where
that is due. A round that does not act SHALL read its copy, write this
host's sign of life and keep its lead, as it does while the remote
answers. Every other read SHALL still show the state last fetched and
say it could not refresh it (80, 133).

#### Scenario: A round with the state's fetch refused
- **WHEN** `main`'s state is on `origin`, a fetch made earlier being kept on the host, and a round that would form a combination asks `origin` and is refused
- **THEN** the round forms and lands nothing and fails saying the read failed, while `sluice status main` shows the state last fetched and says it could not refresh it

#### Scenario: A lead whose remote refuses it for ten minutes
- **WHEN** this host leads `main`, whose state is on `origin`, a combination of `main` is under test in a run this host holds, and `origin` refuses every ask for ten minutes
- **THEN** each round reads its copy, this host's sign of life is written each round, the lead's `kept` is written each half lease, and no other host lapses the run's claim or takes the lead (`a_round_that_does_not_act_keeps_its_lead_while_a_refusal_stands` in `crates/sluice-core/src/step.rs`)

#### Scenario: A round that would act keeps its lead
- **WHEN** this host leads `main` with a combination under test in a run it holds, half a lease has passed since its last `kept`, and a round that would form a combination behind it has its ask of `origin` refused
- **THEN** the round writes `kept` and nothing else, and fails saying the read failed (`a_refused_act_still_keeps_the_lead` in `crates/sluice-core/src/step.rs`)

### Requirement: The signers a branch's records count are read from its revision on the remote
Where a branch's records are on its remote, the signers whose runs count,
and the keys their runs are verified by, SHALL be read from the policy,
whole, at the branch's revision on that remote, fetched, and when the
remote can't be reached, as last fetched. They SHALL NOT be read from the
host's own copy of the branch (27, 124). While its remote holds no
revision of the branch and the host no tracking ref of it, no signer's
runs SHALL count for it.

#### Scenario: A host whose own copy is refused counts the remote's signers
- **WHEN** two hosts share origin, `main`'s policy on origin names `[signers.box]` with box's key and `remote = "origin"`, and the second host's own `main` holds that policy with a `[[checkout.cache]]` table added
- **THEN** on the second host `sluice status main` reads `main`'s state from origin, and a round there counts the runs box signed and lands the submission they pass

#### Scenario: A branch its remote does not hold yet
- **WHEN** `release`'s policy routes it to origin, origin holds no `release` and the host no tracking ref of it, and the host's own `release` names `[signers.box]`
- **THEN** no run counts for `release` until origin holds it, and the host's own `release` is not read for its signers

### Requirement: A branch's runs are verified with its own policy's signers alone
The runs read for one branch's gate SHALL be verified with the signers
and keys its own policy names, never with those another branch on the
same remote names, whichever branch a process read first (78, 27). When
the branch's revision on its remote moves, its signers and keys SHALL be
read again at the new revision before any run is verified for it, and
while that revision stands they SHALL NOT be read again (56).

#### Scenario: Another branch's key for the same signer
- **WHEN** `main` and `release` keep their records on origin, `main`'s policy on origin lists key A for `[signers.box]` and `release`'s lists key B, and one process reads `main` first and then `release`
- **THEN** a pass signed with key A counts for `main` and is missing for `release`, and a pass signed with key B counts for `release` and is missing for `main`; read in the other order, the same

#### Scenario: A signer only the second branch names
- **WHEN** `main`'s policy on origin names `[signers.box]` alone, `release`'s names `[signers.box]` and `[signers.ci]` and trusts `ci`, and one process reads `main` first
- **THEN** a pass `ci` signed for `release`'s candidate counts for `release`

#### Scenario: A key added while a driver runs
- **WHEN** `sluice run` is driving `main`, whose policy on origin lists key A for `box`, and a landing on origin adds key B to `box`
- **THEN** once that driver has fetched `main`'s new revision, a pass signed with key B counts for `main`, with no restart, and the driver reads `main`'s policy for its signers no more often than `main`'s revision moves
