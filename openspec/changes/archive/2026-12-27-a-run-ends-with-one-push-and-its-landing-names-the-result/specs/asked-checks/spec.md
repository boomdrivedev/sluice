# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
