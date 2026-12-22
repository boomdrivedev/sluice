# Spec Delta

## Purpose

Runs the checks that stable's gate names for a version that is to become
stable, once, on the machines the policy gives, and records each pass where
timber can read it. No merge runs these checks or waits for them.

## ADDED Requirements

### Requirement: timber says which checks a version needs

The checks a version needs SHALL be each check that a required verdict of
the `stable` channel of the version's component names, as timber answers
the policy in force on the branch. sluice SHALL take each name as written,
a task or a `#tag`. It SHALL run none of the other claims the gate asks for,
and none of the checks every version needs to be accepted.

#### Scenario: A verdict and a soak

- **WHEN** `stable` of `app` requires a verdict of `app:tools`, a verdict of `#check-e2e` and a soak on `staging`
- **THEN** a version of `app` needs `app:tools` and `#check-e2e`, and nothing else

#### Scenario: A gate that names no check

- **WHEN** `stable` of `site` requires an approval alone, and `sluice versions check 0.4.0 --component site` runs
- **THEN** it says that stable of `site` names no check, runs nothing and exits `0`

#### Scenario: A repository timber does not publish

- **WHEN** the branch's revision holds no `.config/timber.toml`
- **THEN** sluice never starts timber, and `sluice versions` lists nothing

### Requirement: An answer sluice cannot read is said and runs nothing

Where timber cannot be started, refuses, or gives an answer that holds no
readable channel or version, sluice SHALL run no check, SHALL say what it
asked and timber's own words, and SHALL never read the version as needing no
check. The branch's rounds SHALL go on as before.

#### Scenario: A policy the installed timber cannot read

- **WHEN** timber answers that `.config/timber.toml` is unreadable, and `sluice versions check 0.9.0` runs
- **THEN** the command prints timber's words, records nothing and exits `3`

#### Scenario: The same at night

- **WHEN** timber answers so at the night's test while a submission is queued on `main`
- **THEN** `sluice versions` shows the words and when they were given, and the submission lands as it would have

### Requirement: sluice versions check asks for a version's test

`sluice versions check <version>` SHALL ask `sluice host` to test that
version for stable, on `main` unless `--branch` names another branch. It SHALL
print each check with where it stands and exit without waiting, unless
`--wait` is given. A version already under test SHALL be joined, never tested
twice.

#### Scenario: A version asked for

- **WHEN** `0.9.0` is on `beta`, needs `app:tools`, was never tested, and `sluice versions check 0.9.0` runs
- **THEN** a test of `0.9.0` is recorded with `app:tools` in it, and the command names the check and exits `0`

#### Scenario: Asked twice

- **WHEN** a second `sluice versions check 0.9.0` runs while `app:tools` runs for it
- **THEN** no second run is opened, and the command shows the run under way

### Requirement: Only a published version that landed is tested

sluice SHALL take a version's revision from timber's record of its publish,
and SHALL test it only where the branch holds that revision. It SHALL refuse,
naming the version and why, one timber records no publish of, one whose
revision the branch does not hold, and one more than one component has where
no `--component` is given.

#### Scenario: No such version

- **WHEN** timber records no publish of `9.9.9`, and `sluice versions check 9.9.9` runs
- **THEN** it is refused naming `9.9.9`, records nothing and exits `2`

#### Scenario: Two components' version

- **WHEN** `app` and `site` each have a version `0.4.0`, and `sluice versions check 0.4.0` runs
- **THEN** it is refused naming both components and `--component`

### Requirement: A version's checks run at its own revision

Each run of a version's test SHALL run in a checkout of the version's
revision. Its limits, places, systems, setups and trusted signers SHALL be
those of the branch's policy at the branch's current revision, as any run's
are.

#### Scenario: main has moved on

- **WHEN** `0.9.0` landed as `a1b2c3d`, `main` is now ten landings later, and `0.9.0` is tested
- **THEN** its checks run on the files of `a1b2c3d`, under the policy `main` has now

### Requirement: A version's checks run where the policy lets them

A version's test SHALL open its runs as a combination's are opened: one for
each system and list of places its checks need. `[place]`, `systems` and
`systems_for` SHALL be read for each check as for a required one, whether or
not any branch requires it.

#### Scenario: A heavy tag kept to the pool

- **WHEN** `[place]` gives `"#check-tools" = ["forge"]`, `systems_for` gives it `linux-x64`, no branch requires it, and a version needs it
- **THEN** its run goes to the pool `forge` on `linux-x64`, and no host claims it

### Requirement: A check no machine may run waits

A version's run that no live host and no pool may take SHALL stay waiting,
under no time limit, and SHALL start once a machine may take it. sluice SHALL
name each of its checks as waiting, with why. It SHALL never give such a check
a result, and never show it as passed or the version as passed.

#### Scenario: A pool with no such runner

- **WHEN** `app:tools` may run only in `forge` on `linux-arm64`, `forge` has no runner for it, and a day passes
- **THEN** `sluice versions` shows `app:tools` as waiting, naming `linux-arm64` and `forge`, and no result of it is recorded

#### Scenario: Two keys that leave no place

- **WHEN** the `[place]` keys that name `app:tools` have no place in common
- **THEN** the policy still reads, and `app:tools` waits, naming those keys

#### Scenario: A runner added

- **WHEN** the policy then gives `forge` a runner for `linux-arm64`
- **THEN** the next round starts the run, with no new ask

### Requirement: A check that passed for a version never runs again for it

A version's test SHALL hold only the checks its version needs that no counted
pass at its revision exists for. A result SHALL count as it does for the
branch's gate, by a signer the gate trusts. A version whose every check
passed SHALL open no run, however often and by whomever it is asked.

#### Scenario: Asked again after it passed

- **WHEN** `app:tools` and `#check-e2e` passed for `0.9.0`, and `sluice versions check 0.9.0` runs a week later
- **THEN** no run is opened, and both are shown as passed with when and by which signer

#### Scenario: One of two failed

- **WHEN** `app:tools` passed and `#check-e2e` failed for `0.9.0`, and it is asked for again
- **THEN** one run is opened, holding `#check-e2e` alone

#### Scenario: Stable's gate gains a check

- **WHEN** `0.9.0` passed, stable's gate then names `app:soak-test` too, and `0.9.0` is asked for
- **THEN** one run is opened, holding `app:soak-test` alone

### Requirement: Only a pass reads as passed

A version SHALL be shown as passed only where every check it needs passed. A
check that failed, ran out of time or gave no result SHALL be shown as that,
with where its output is kept. A run that gave no result SHALL be tried again
within the bound a combination's is, and then said with why. No submission
SHALL be blamed for any of them.

#### Scenario: A failed check

- **WHEN** `#check-e2e` fails for `0.9.0`
- **THEN** `0.9.0` is shown as failed, naming `#check-e2e` and its log, and every submission stands as it was

#### Scenario: A tag no task carries

- **WHEN** stable's gate names `#check-e2e` and no task at the version's revision has that tag
- **THEN** `#check-e2e` has no result, saying that no task has the tag, and the version is not shown as passed

### Requirement: Each result is signed under the version's revision

Each result of a version's run SHALL be recorded and signed as a
combination's is, in the same form and at the same signer's ref, naming the
version's revision as what was tested. sluice SHALL move no channel, and SHALL
write nothing to timber's store.

#### Scenario: A pool's pass

- **WHEN** `app:tools` passes in the pool `forge` for `0.9.0`, whose revision is `a1b2c3d`
- **THEN** `refs/sluice/runs/forge` gains a signed record under `a1b2c3d` that names `app:tools`, its key, its system and its pass

### Requirement: No merge waits for a version's checks

No submission, combination or landing SHALL wait for a version's test or read
its results. A round SHALL give room to its combinations' runs before a
version's, and a version's run SHALL count nothing toward `parallel`. A
version's test that cannot go on SHALL fail no round.

#### Scenario: A landing beside a test

- **WHEN** `app:tools` runs for `0.9.0` in the pool, and a submission to `main` passes its gate
- **THEN** it lands at the round that reads its pass, `app:tools` still running

#### Scenario: Room for one

- **WHEN** a host has room for one run, a combination's run and a version's run both wait for it, and both may run there
- **THEN** the combination's starts, and the version's waits

### Requirement: The newest version on beta is tested once a night

At the first pass after 02:00 by the clock of the host that leads the branch,
sluice SHALL test, for each component whose stable gate names a check, the
version now at the head of the channel `stable` is bound to. It SHALL do so
once a night. A host that slept through 02:00 SHALL do it at its first pass
after.

#### Scenario: Three landings in a day

- **WHEN** `0.9.0`, `0.9.1` and `0.9.2` reached `beta` since last night
- **THEN** the night tests `0.9.2`, and never `0.9.0` or `0.9.1`

#### Scenario: No submission in play

- **WHEN** the repository has nothing queued at 02:00 and `sluice host` runs
- **THEN** the night's test starts with no command run

#### Scenario: A host that restarts at 03:00

- **WHEN** `sluice host` starts again after the night's test was recorded
- **THEN** it records no second one that night

### Requirement: A night passes over a version already tested

The night SHALL open no run for a version whose every check already passed or
failed, so a version that has not changed is not tested again. A nightly test
of an older version that no run has started for SHALL give way to the newer
one. A test someone asked for SHALL stay.

#### Scenario: Nothing landed

- **WHEN** `0.9.2` was tested last night and is still at the head of `beta`
- **THEN** the night opens no run

#### Scenario: A test still waiting for a machine

- **WHEN** last night's test of `0.9.2` still waits for a machine, and `0.9.3` is now at the head of `beta`
- **THEN** `0.9.3` is tested, and `0.9.2` is no longer listed as waiting

#### Scenario: A failure

- **WHEN** `#check-e2e` failed for `0.9.2` last night and `beta` has not moved
- **THEN** the night runs nothing, and `sluice versions check 0.9.2` still runs it again

### Requirement: timber is asked only for a test

`sluice host` SHALL start timber only when a version's test is asked for and
once a night, and never in a round, at an idle tick, for a read or in another
command's process. Both answers SHALL be asked with timber's own commands that
only read.

#### Scenario: A busy day

- **WHEN** ten submissions land on `main` between two nights and nobody asks for a version
- **THEN** timber is started for no round of them

### Requirement: sluice versions shows each version's checks

`sluice versions` SHALL list, newest first, each version under test and the
last tested one of each component, with its revision, whether a person or the
night asked, and each check's state: passed, failed, no result, running or
waiting, with why. `--json` SHALL give the same as one document. It SHALL read
sluice's records alone.

#### Scenario: One of each

- **WHEN** `0.9.2` has `app:tools` passed and `#check-e2e` waiting for a machine
- **THEN** `sluice versions` shows both under `0.9.2`, `#check-e2e` with why it waits, and does not call `0.9.2` passed

### Requirement: A waited test exits by its result

`sluice versions check <version> --wait` SHALL exit `0` once every check
passed, and `1` once each check has ended and one did not pass. With
`--timeout`, it SHALL exit `5` when the time runs out, the test going on. While
a check waits for a machine it SHALL say so, and SHALL not exit `0`.

#### Scenario: Waiting for a machine

- **WHEN** no machine may run `app:tools`, and `sluice versions check 0.9.0 --wait --timeout 1m` runs
- **THEN** it says that `app:tools` waits and why, and exits `5` after a minute
