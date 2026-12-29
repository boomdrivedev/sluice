# asked-checks Specification

## Purpose
Runs the checks that a caller names at a landed revision that it names, on the
machines the branch's policy allows, and records each result under that
revision. No merge waits for them, and sluice never learns why they were asked
for (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).

## Requirements

### Requirement: sluice check asks for named checks at a landed revision

`sluice check <revision> --check <name>...` SHALL ask for each named check at
that revision, a name being a task or a `#tag`. It SHALL print the commit and
where each check stands, and exit `0` without waiting unless `--wait` is given.
With `--status` it SHALL ask for none. The branch SHALL be the repository's
default branch unless `--branch` names another. With no `--check` it SHALL exit
`64`.

#### Scenario: Two checks of a tagged revision

- **WHEN** the tag `v0.42.0` names `4f1c9ae`, which `main` holds, and `sluice check v0.42.0 --check '#check-tools' --check '#check-e2e'` runs
- **THEN** both checks are asked for at `4f1c9ae`, the command names the commit, `main` and where each check stands, and it exits `0`

#### Scenario: No check named

- **WHEN** `sluice check v0.42.0` runs
- **THEN** nothing is written, and it exits `64`

### Requirement: The revision is one that the branch holds

The revision SHALL be named by a commit, whole or shortened to what is unique,
or by a tag. A tag SHALL be read from the branch's remote where its records are
there, and for a status from this host alone. sluice SHALL refuse, naming the
revision and why, one that names no commit, one named by a branch, and one that
the branch does not hold. A refusal SHALL write nothing and exit `2`.

#### Scenario: A commit that has not landed

- **WHEN** `9b0e4d1` is the head of a worktree, `main` does not hold it, and `sluice check 9b0e4d1 --check app:tools` runs
- **THEN** it is refused saying that `main` does not hold `9b0e4d1`, records nothing and exits `2`

#### Scenario: A tag this host has not seen

- **WHEN** the remote holds the tag `v0.42.0` at a commit of `main`, and the host's copy has no such tag
- **THEN** `sluice check v0.42.0 --check app:tools` asks for the check at that commit

#### Scenario: A branch's name

- **WHEN** `sluice check main --check app:tools` runs
- **THEN** it is refused, saying that a commit or a tag is named, and exits `2`

### Requirement: A name that no task has is refused

sluice SHALL refuse an ask that names a check that no task of that revision
has, or whose every task the runner keeps out of its CI mode, naming each such
check. It SHALL then write nothing, for the other checks too, and exit `2`. The
tasks SHALL be read at the asked revision, never at the branch's current one.
Under a runner that cannot say which tasks it has, no name SHALL be refused.

#### Scenario: One name of two

- **WHEN** no task of `4f1c9ae` has the tag `#check-e2e`, and `sluice check 4f1c9ae --check app:tools --check '#check-e2e'` runs
- **THEN** it is refused naming `#check-e2e`, neither check is asked for, and it exits `2`

#### Scenario: A task added since

- **WHEN** `main` now has the task `app:soak`, `4f1c9ae` has not, and `sluice check 4f1c9ae --check app:soak` runs
- **THEN** it is refused naming `app:soak`

### Requirement: An asked check is not started twice

A check that is asked for or running at a revision SHALL be joined when it is
asked for there again. One whose tasks each hold a trusted pass at that
revision, on the systems the policy asks it on, SHALL be answered from the
record with no run, unless `--again` asks. A result SHALL count as it does for
the branch's gate. A worktree's result SHALL count for nothing here.

#### Scenario: Asked twice at once

- **WHEN** `app:tools` runs at `4f1c9ae` by one ask, and a second ask names it there
- **THEN** no second run is opened, and the second answer shows the run under way

#### Scenario: Asked a week after it passed

- **WHEN** `app:tools` passed at `4f1c9ae`, signed by `forge`, and is asked for there a week later
- **THEN** no run is opened, and the answer shows it passed, with when and by which signer

#### Scenario: One of two passed

- **WHEN** `app:tools` passed at `4f1c9ae`, and it is asked for with `#check-e2e`
- **THEN** one run is opened, holding `#check-e2e` alone

#### Scenario: A pass at the merge

- **WHEN** `app:tools` passed for the combination that landed as `4f1c9ae`, which is another commit
- **THEN** an ask for it at `4f1c9ae` opens a run

### Requirement: A failed check runs again when asked again

A check that failed at a revision and holds no trusted pass there SHALL run
again when it is asked for again. A key with both a pass and a fail SHALL read
as the branch's `flaky` says, and the answer SHALL say that it is flaky. It
SHALL then be answered from the record.

#### Scenario: A pass after a fail

- **WHEN** `app:tools` failed at `4f1c9ae`, is asked for again and passes, and `main` has `flaky = "fail"`
- **THEN** it is shown as failed and flaky, and a third ask opens no run

#### Scenario: A policy that takes the pass

- **WHEN** the same happens and `main` has `flaky = "pass"`
- **THEN** it is shown as passed and flaky

### Requirement: An asked check never cached reads at its revision alone

A check that a run of the ask reported as never cached SHALL be answered
from its results at the asked revision alone. A pass or a fail of its key
at another revision SHALL change nothing of the answer
(`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@5ef2c0fd8f59`).
A check that its runner caches SHALL read across revisions, by its key.

#### Scenario: A pass at another revision

- **WHEN** `app:tools` is never cached, passed at `9b0e4d1`, fails at `4f1c9ae` under the same key, and `main` has `flaky = "pass"`
- **THEN** it is shown as failed at `4f1c9ae`, and not as flaky (`a_never_cached_asked_check_reads_at_its_revision_alone` in `crates/sluice-conformance/tests/conformance/asked.rs`)

#### Scenario: A pass and a fail there

- **WHEN** it is asked for again at `4f1c9ae` and passes
- **THEN** it is shown as flaky, and as passed or failed as `main`'s `flaky` says (`a_never_cached_asked_check_reads_at_its_revision_alone`)

### Requirement: Asked checks run where the policy lets them

Each run SHALL run in a checkout of the asked revision, and SHALL run every
check it holds. Its limits, places, systems, setups and trusted signers SHALL
be those of the branch's policy at the branch's current revision. `[runs_on]`,
`systems` and `systems_for` SHALL be read for each check as for a required one,
whether or not any branch requires it. A task run again on its own SHALL keep
the places of the name it was asked by.

#### Scenario: main has moved on

- **WHEN** `4f1c9ae` is ten landings behind `main`, and `app:tools` is asked for there
- **THEN** it runs on the files of `4f1c9ae`, under the policy that `main` has now

#### Scenario: A heavy tag kept to a pool

- **WHEN** `[runs_on]` gives `"#check-e2e" = ["forge"]`, `systems_for` gives it `linux-x64`, and no branch requires it
- **THEN** its run goes to the pool `forge` on `linux-x64`, and no host claims it, nor a run of one of its tasks left with no result

### Requirement: Each result is signed under the asked revision

Each result of an asked run SHALL be recorded and signed as a
combination's is, in the same form and by the same signer, naming the
asked revision as what was tested. No list of quarantined tests SHALL
change how it reads.

#### Scenario: A pool's pass

- **WHEN** `app:tools` passes in the pool `forge` at `4f1c9ae`
- **THEN** `main`'s records hold the result of `4f1c9ae`, with the
  digest of the bundle that `forge` signed, which names `app:tools`, its
  key, its system and its pass

#### Scenario: A quarantined test fails

- **WHEN** a test on the list of quarantined tests fails in `app:tools`
  at `4f1c9ae`
- **THEN** the check is shown as failed, as its signed record says

### Requirement: No merge waits for an asked check

No submission, combination or landing SHALL wait for an asked check or read its
result to be decided. An asked run SHALL take room on a host only where no
combination's run waits for room there, SHALL count nothing toward `parallel`,
and SHALL blame no submission. An asked check that cannot go on SHALL fail no
round and hold no branch.

#### Scenario: A landing beside an asked check

- **WHEN** `app:tools` runs in the pool for an ask, and a submission to `main` passes its gate
- **THEN** it lands at the round that reads its pass, `app:tools` still running

#### Scenario: Room for one

- **WHEN** a host has room for one run, and a combination's run and an asked run both wait for it
- **THEN** the combination's starts, and the asked one waits

#### Scenario: A small asked run beside a large one of the queue

- **WHEN** a combination's run waits for more room than the host has left, and an asked run would fit in it
- **THEN** the asked run waits

#### Scenario: A failure

- **WHEN** an asked `#check-e2e` fails at `4f1c9ae`
- **THEN** every submission stands as it was, and `main` lands as before

#### Scenario: Two repositories and one free place

- **WHEN** repositories A and B each have a combination's run waiting for the one free place, A's waited longer, and A has an asked run going
- **THEN** A's combination starts first, as it would with no asked run

### Requirement: A check that no machine may run waits

An asked check that no live host and no pool may take SHALL stay waiting, under
no time limit, and SHALL start once a machine may take it, with no new ask. One
that only the branch's `after_merge` asked for SHALL wait until that list moves
on. The answer SHALL show it as waiting and say why. sluice SHALL record no
result for it, and SHALL never show it as passed.

#### Scenario: A pool with no such runner

- **WHEN** `app:tools` may run only in `forge` on `linux-arm64`, `forge` has no runner for it, and a day passes
- **THEN** it is shown as waiting, naming `linux-arm64` and `forge`, and no result of it is recorded

#### Scenario: Two keys that leave no place

- **WHEN** the `[runs_on]` keys that name `app:tools` have no place in common, and no branch requires it
- **THEN** the policy still reads, and an asked `app:tools` waits, naming those keys

#### Scenario: A runner added

- **WHEN** the policy then gives `forge` a runner for `linux-arm64`
- **THEN** the run starts, with no new ask

### Requirement: Only a pass reads as passed

A check SHALL be shown as passed only where each of its tasks holds a trusted
pass on each system the policy asks it on. A check that failed, or that its
time limit ended, SHALL be shown as failed, with why and where its output is
kept. A check left with no result SHALL be tried again within the bound a
combination's is, and then shown as failed, saying that it gave no result and
why.

#### Scenario: A failed check

- **WHEN** `app:e2e` fails under an asked `#check-e2e`
- **THEN** `#check-e2e` is shown as failed, naming `app:e2e` and its log

#### Scenario: One system of two

- **WHEN** the policy asks `app:tools` on `linux-x64` and `macos-arm64`, and it passed on `linux-x64` and waits on `macos-arm64`
- **THEN** it is shown as waiting, with its pass on `linux-x64` beside it

### Requirement: A waited ask exits by its checks

With `--wait`, `sluice check` SHALL follow its checks and exit `0` once every
one passed, and `1` once every one ended and one or more failed. With
`--timeout` it SHALL exit `5` when the time runs out, the checks going on. A
check that fails while it waits SHALL not run again for that ask. While a check
waits for a machine it SHALL say so and why. `--timeout` without `--wait` SHALL
exit `64`.

#### Scenario: Both pass

- **WHEN** `app:tools` and `#check-e2e` are asked for with `--wait`, and both pass
- **THEN** the command prints both as passed, with their system, their machine and their time, and exits `0`

#### Scenario: One fails first

- **WHEN** `app:tools` fails while `#check-e2e` still runs, and `#check-e2e` then passes
- **THEN** the command exits `1` once both ended, and `app:tools` ran once

#### Scenario: The policy adds a system since

- **WHEN** `app:tools` passed at the commit on `linux-x64`, the policy asks it on `macos-arm64` too since, and it is asked for again with `--wait`
- **THEN** no run is opened for it, the answer says that it has no result on `macos-arm64` and that a submission runs it, with the cause `no_result`, and the command exits `1`

#### Scenario: Waiting for a machine

- **WHEN** no machine may run `app:tools`, and it is asked for with `--wait --timeout 1m`
- **THEN** the command says that `app:tools` waits and why, and exits `5` after a minute

### Requirement: The answer is one document for a tool

With `--json`, `sluice check` SHALL print one JSON document, with `--wait` at the
end: `branch`, `revision`, the whole commit, and `checks`. Each check SHALL give
`check`, `tasks`, `state` and its `runs`, one for each system, each with a
`state`: `passed`, `failed`, `running`, `waiting` or, for a status, `not_asked`
or `passed_over`. One that waits or failed SHALL give `why`, and one that failed
its `cause`: `failed`, `time_limit` or `no_result`. A refusal SHALL print the
error document.

#### Scenario: Each state

- **WHEN** a check passed, failed, runs or waits, and it is asked for with `--json`
- **THEN** the document has the form of the example for that state, key for key

#### Scenario: Each state of a status

- **WHEN** a check passed, failed, runs, waits or was not asked for, and its status is read with `--json`
- **THEN** the document has the form of the example for that state, key for key

#### Scenario: A run that its time limit ended

- **WHEN** the branch's time limit ends the run of an asked check
- **THEN** its `state` is `failed`, and its `cause` is `time_limit`

#### Scenario: Two systems that differ

- **WHEN** a check failed on `linux-x64` and still runs on `macos-arm64`
- **THEN** its `state` is `failed`, and its `runs` give `failed` and `running`

#### Scenario: A refusal

- **WHEN** the revision is one that `main` does not hold, and `--json` is given
- **THEN** the one document printed is the error document, of the kind `refused`, and the exit is `2`

#### Scenario: A check passed over

- **WHEN** the branch's list ran `#check-e2e` at an older commit and at the newer `b7d2e94`, and its status at a commit between them is read with `--json`
- **THEN** its `state` and that of each of its `runs` is `passed_over`, and its `ran_at` is the whole commit `b7d2e94`

### Requirement: sluice asks no one why

`sluice host` SHALL start an asked check only for an ask, which a caller makes,
or the branch's own `after_merge` at a landing. It SHALL start none by a clock or
by a tag, and SHALL read no version, channel or policy of another tool.

#### Scenario: A tag on a quiet night

- **WHEN** a tag is made at a landed revision, nobody asks, and a day passes on a paused clock
- **THEN** no run is opened at that revision

#### Scenario: A landing on a branch with no list

- **WHEN** work lands on a branch whose table has no `after_merge`, and nobody asks
- **THEN** no run is opened at the merged commit

### Requirement: A status says where named checks stand

`sluice check <revision> --check <name>... --status` SHALL print the commit and
where each named check stands there, in the form that `sluice check` prints, and
SHALL exit `0` wherever they stand. A check that waits SHALL have why, as an ask
of it would say. `--branch` and `--json` SHALL do what they do for an ask. With
`--wait` or `--timeout` it SHALL exit `64`.

#### Scenario: One runs and one waits

- **WHEN** `app:tools` runs in the pool `forge` at `4f1c9ae`, `#check-e2e` was asked for there and no machine may run it, and `sluice check 4f1c9ae --check app:tools --check '#check-e2e' --status` runs
- **THEN** it shows `app:tools` as running in `forge` and `#check-e2e` as waiting with why, in that order, and exits `0`

#### Scenario: A failed check

- **WHEN** an asked `app:tools` failed at `4f1c9ae`, and its status is read twice
- **THEN** each shows it as failed, with why and its log, exits `0`, and `app:tools` ran once

#### Scenario: A status that waits

- **WHEN** `--status` is given with `--wait`, or with `--timeout 9m`
- **THEN** it exits `64`, and `sluice host` is asked nothing

### Requirement: A status changes nothing

`sluice check --status` SHALL ask for no check, open no run, and write no record,
ref or note of the host's. It SHALL ask no remote and run no task runner. Where
no `sluice host` answers, it SHALL say so, start none and exit `3`. A
`sluice host` that does not know the read SHALL ask for no check in its place.
(`a-read-of-sluice-changes-nothing@0da3064ddbf7`)

#### Scenario: A check that never ran

- **WHEN** nobody asked for `app:tools` at `4f1c9ae`, its status is read, and the host that leads `main` then takes a round
- **THEN** no run is opened, and `main`'s records name no ask

#### Scenario: A quiet lead

- **WHEN** another host leads `main`, and the status of a check that waits is read
- **THEN** this host's own note of that lead's last sign of life is as it was

#### Scenario: No host

- **WHEN** no `sluice host` runs, and `sluice check 4f1c9ae --check app:tools --status --json` runs
- **THEN** it prints the error document that says no sluice host runs, exits `3`, and none runs after it

### Requirement: A status is read from the records alone

A status SHALL read each check from the results at the revision that count for
the branch's gate and from the asks in the branch's records, both as the host
last read them. A task with such a pass or fail SHALL read as passed or failed,
whether or not anyone asked for it. A tag's tasks SHALL be those its ask at that
revision recorded. An ask that stands for a tag SHALL stand for each of its
tasks.

#### Scenario: A pass that nobody asked for here

- **WHEN** `app:tools` has a pass at `4f1c9ae` signed by `forge`, which `main` trusts, and no ask names it
- **THEN** its status is passed, with when, where and by which signer

#### Scenario: A signer that the branch does not trust

- **WHEN** the one pass of `app:tools` at `4f1c9ae` is by a signer that `main` does not trust, and no ask for it stands
- **THEN** its status is not asked

#### Scenario: A tag that was asked for

- **WHEN** `#check-e2e` was asked for at `4f1c9ae`, has the task `app:e2e`, and passed
- **THEN** the status of `#check-e2e` is passed, its `tasks` naming `app:e2e`

#### Scenario: A task of a tag that waits

- **WHEN** `#check-e2e` was asked for at `4f1c9ae`, no round has taken the ask up, and the status of its task `app:e2e` is read
- **THEN** `app:e2e` is shown as waiting, with why

### Requirement: A check with no result and no ask is not asked

A status SHALL show a check as not asked, on each system where no result of it
counts at the revision, no ask for it stands and the branch's list did not pass
it over. A tag that was never asked for there SHALL read as not asked, with no
tasks. A check SHALL be not asked where one of its systems is and none failed,
runs or waits. A name that no task has SHALL read as not asked, never as refused.

#### Scenario: Never asked for

- **WHEN** nobody asked for `app:tools` or `#check-e2e` at `4f1c9ae`, neither has a result there, and their status is read with `--json`
- **THEN** both have the `state` `not_asked`, `app:tools` with itself as its one task and `#check-e2e` with none, and the exit is `0`

#### Scenario: A tag whose tasks passed

- **WHEN** every task of `#check-e2e` has a trusted pass at `4f1c9ae`, and nobody asked for the tag there
- **THEN** the status of `#check-e2e` is not asked, and that of each task is passed

#### Scenario: One system of two

- **WHEN** the policy asks `app:tools` on `linux-x64` and `macos-arm64`, it passed on `linux-x64`, and no ask for it stands
- **THEN** it is not asked, with its pass on `linux-x64` beside it

### Requirement: A status refuses a revision that the branch does not hold

A status SHALL refuse, with exit `2`, a revision that the branch does not hold as
this host last read it. Where the host has no commit and no tag of that name, the
refusal SHALL say that a status asks no remote, and that the commit can be
named. Each command that a refusal names SHALL be a status too.

#### Scenario: A commit that has not landed

- **WHEN** `main` does not hold `9b0e4d1`, and the status of `app:tools` is read there
- **THEN** it is refused saying that `main` does not hold `9b0e4d1`, and exits `2`

#### Scenario: A tag that only the remote has

- **WHEN** the remote holds the tag `v0.42.0`, this host does not, and `sluice check v0.42.0 --check app:tools --status` runs
- **THEN** it is refused, saying to name the commit, exits `2`, and the remote is asked nothing

#### Scenario: Another branch holds it

- **WHEN** `bolt/x` holds `9b0e4d1`, `main` does not, and the status of `app:tools` is read there on `main`
- **THEN** the command that the refusal names has `--branch bolt/x` and `--status`

### Requirement: An ask is a part of the branch's records

Any machine that can submit to the branch SHALL be able to ask. The ask
SHALL be written to the branch's records as a submission is, and the
host that leads the branch SHALL start its runs. Where no host leads the
branch, the ask SHALL stand, and the answer SHALL show each check as
waiting and say that no host leads the branch.

#### Scenario: Asked on one host, led by another

- **WHEN** host B leads `main`, and `sluice check 4f1c9ae --check
  app:tools` runs on host A
- **THEN** the ask is in `main`'s records, and B's next round that reads
  it opens the run

#### Scenario: No host up

- **WHEN** the host that led `main` has stopped, no other may lead it,
  and a check is asked for from a machine that may not
- **THEN** the check is shown as waiting, saying that no host leads
  `main`, and it starts once a host leads `main` again

### Requirement: A check that no ask runs any more does not wait

A check with no result on a system that no ask runs it on any more,
since it passed on each system that it ran on, SHALL not wait. It SHALL
be shown as failed there, with no result, saying that a submission runs
it.

#### Scenario: A system that the policy added

- **WHEN** `app:tools` passed at the commit on `linux-x64`, and the
  policy asks it on `macos-arm64` too since
- **THEN** its status on `macos-arm64` is failed with the cause
  `no_result`, and no command waits for it

### Requirement: --again runs a passed check once more

`sluice check <commit> --check <name> --again` SHALL run each named check
at that revision once more, also where it passed there or runs there, and
SHALL take no saved answer of the task runner. The run SHALL be signed,
pushed and recorded as any other. `--again` with no `--check`, or with
`--status`, SHALL be refused with exit `64`
(`sluice-runs-named-checks-at-a-landed-revision-when-asked@6318db541193`).

#### Scenario: A check that passed

- **WHEN** `cli:build` passed at `4f1c9ae`, and `sluice check 4f1c9ae --check cli:build --again` runs
- **THEN** one run is opened for it with no saved answer, and once it passes, its files and its signed result are pushed

#### Scenario: No check named

- **WHEN** `sluice check 4f1c9ae --again` runs
- **THEN** nothing is written, the words say that `--again` needs `--check` with a name, and it exits `64`

#### Scenario: Waiting for it

- **WHEN** the same ask has `--wait`
- **THEN** it waits for the run that it asked for, and exits by that run's result and not by the earlier pass

### Requirement: Each --again is one run

The lead SHALL plan the runs of each request with `--again` once, one for
each system that the policy asks the check on. A change of lead SHALL plan
none a second time. A run that ended with no outcome SHALL be followed up
as any other.

#### Scenario: Another host leads

- **WHEN** a host plans the run of an `--again` and stops, and another host leads
- **THEN** no second run is planned for that request

#### Scenario: Asked two times

- **WHEN** `--again` is given twice for one check at one revision
- **THEN** two runs are planned, one for each request

### Requirement: A run by --again changes how no key reads

A pass or a fail of a run by `--again` SHALL be held by no key: no gate, no
combination, no saved answer and no plain ask SHALL read it. It SHALL give
a landing commit its trailer in place of a copied one, and nothing more
(`a-flaky-key-reads-as-the-policy-says-whatever-came-first@7671dffad8d1`).

#### Scenario: An older fail

- **WHEN** the key of `cli:build` holds a fail, `main` has `flaky = "fail"`, and a run by `--again` passes it
- **THEN** a combination with that key reads as it did before the run

#### Scenario: It fails

- **WHEN** the run by `--again` fails, and the key holds a pass
- **THEN** the ask says failed, the key still reads passed, and a landing copies the trailer as it is

### Requirement: The command that a refusal suggests keeps --again

Where `sluice check --again` is refused because another branch holds the
revision, each command that the refusal suggests SHALL have `--again`.

#### Scenario: Another branch holds it

- **WHEN** `bolt/x` alone holds `4f1c9ae`, and `sluice check 4f1c9ae --check cli:build --again` runs for `main`
- **THEN** it suggests `sluice check 4f1c9ae --check 'cli:build' --branch bolt/x --again`
