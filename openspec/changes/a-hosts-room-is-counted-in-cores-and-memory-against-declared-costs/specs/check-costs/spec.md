# Spec Delta

## Purpose

Lets a repository declare what each heavy check costs a host in cores
and memory, gives each run the cost of its checks, and records and shows
what each check measured beside the cost declared for it, so the
repository sets its costs from what its checks use
(`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`).

## ADDED Requirements

### Requirement: The policy declares a check's cost in [costs]

The policy SHALL accept a `[costs]` table whose keys name checks, a
task such as `cli:build`, a pattern of tasks such as `cli:dist-*`, whose
`*` matches any run of characters but `/`, or a tag such as
`#check-static`, and whose values give `cores`, a whole number of at
least 1, and optionally `memory`, a size such as `"12G"`. A cost with no
`cores`, cores below 1, a size that does not read or a key it does not
know SHALL be refused, naming `[costs]` and the check.

#### Scenario: Two costs

- **WHEN** `.config/sluice.toml` has `[costs]` with `"#check-static" =
  { cores = 1 }` and `"cli:dist-*" = { cores = 8, memory = "12G" }`
- **THEN** the policy reads `#check-static` at one core and no memory,
  and `cli:dist-*` at eight cores and 12 GiB

#### Scenario: A cost with no cores

- **WHEN** `[costs]` has `"cli:build" = { memory = "4G" }`
- **THEN** the policy is refused, and the message names `[costs]`,
  `cli:build` and `cores`

#### Scenario: No cores

- **WHEN** `[costs]` has `"cli:build" = { cores = 0 }`
- **THEN** the policy is refused, saying `cores` for `cli:build` must be
  at least 1

### Requirement: A check takes the largest cost whose key names it

A check SHALL take the cost of the key that names it as the run holds
the check: the same task, a pattern that matches the task, or the same
tag. Where several keys name it, it SHALL take the largest cores of
theirs and the largest memory. A key SHALL name no task that the run
reaches only through a tag.

#### Scenario: A pattern names a task of the gate

- **WHEN** `main` requires `cli:dist-aarch64-linux` and `[costs]` gives
  `"cli:dist-*" = { cores = 8, memory = "12G" }`
- **THEN** `cli:dist-aarch64-linux` costs eight cores and 12 GiB

#### Scenario: A task under a tag

- **WHEN** `main` requires `#check-static`, which holds `root:licenses`,
  and `[costs]` gives `"root:licenses" = { cores = 2 }` and no cost for
  `#check-static`
- **THEN** `#check-static` takes no declared cost, and the run counts it
  at the even share

### Requirement: A run costs the largest of its checks

A run SHALL cost the largest cores of its checks and the largest memory
of its checks. A check with no declared cost SHALL cost the even share:
the host's allocation of cores divided by its `[runs] max`, never less
than one core, and no memory. A combination's run, a session's run and a
preview's run SHALL be costed alike, a preview's command and a session's
command each being one check with no declared cost.

#### Scenario: Static checks and a release build

- **WHEN** a run of `main` holds `#check-static`, at one core, and
  `cli:dist-aarch64-linux`, at eight cores and 12 GiB
- **THEN** the run costs eight cores and 12 GiB

#### Scenario: A check with no cost

- **WHEN** a host's allocation is twelve cores with `max = 3`, and a run
  holds `#check-static`, at one core, and `root:licenses`, with no cost
- **THEN** the run costs four cores and no memory on that host

#### Scenario: An agent's checks

- **WHEN** an agent runs `sluice exec main` in a worktree whose changes
  affect only `#check-static`'s tasks, and `[costs]` gives
  `"#check-static" = { cores = 1 }`
- **THEN** the session's run costs one core and no memory

### Requirement: Each check's result keeps its CPU time and peak memory

Each result a run records SHALL keep, beside its wall time and its
outcome, the check's CPU time, that of its processes and of the children
they waited for, and its peak memory, the most resident memory its
processes held at once, each read about once a second while it runs. A
replay SHALL keep neither. `sluice status <n> --json` SHALL give them on
each check's row as `cpu_ms` and `peak_memory`, in bytes.

#### Scenario: A build's figures

- **WHEN** a combination's run of `main` runs `cli:build`, whose
  processes use about four cores for a minute and at most 3 GiB at once,
  and passes
- **THEN** `sluice status <n> --json` gives `cli:build`'s row a
  `cpu_ms` of about 240000, a `peak_memory` of about 3 GiB in bytes and
  its `took_ms`

#### Scenario: A replay

- **WHEN** a combination replays `cli:build` from a pass sluice holds
- **THEN** its row gives no `cpu_ms` and no `peak_memory`

### Requirement: A check's figures are its own processes'

Under the moon runner, a process SHALL count toward the task whose
working folder and command it has, as moon gives the task before the
run, or toward that of its nearest ancestor that has one; a process with
no such ancestor, moon's own among them, SHALL count toward none. Under
the command runner every process of the run SHALL count toward its one
check.

#### Scenario: Two tasks at once

- **WHEN** moon runs `a:build` and `b:test` of one run at once
- **THEN** `a:build`'s CPU time and peak memory count only the processes
  run for `a:build`, and `b:test`'s only those run for `b:test`

#### Scenario: One command in two folders

- **WHEN** moon runs `a:format` and `b:format` of one run at once, each
  `cargo fmt --check` in its own project's folder
- **THEN** each counts only the processes started in its own folder

#### Scenario: Two tasks with one folder and one command

- **WHEN** a run holds two tasks that moon runs with the same command in
  the same folder
- **THEN** their processes count toward neither, and neither task's
  result keeps a CPU time or a peak memory

### Requirement: A check's processes are told the same way on every host

sluice SHALL tell a task's processes apart by their working folders and
commands on every host, and SHALL read no process's environment to do
so.

#### Scenario: A host that hides each process's environment

- **WHEN** a run of `main` on a macOS host runs `cli:build` and
  `root:licenses` at once
- **THEN** each check's result keeps its own CPU time and peak memory, as
  it would on a Linux host

### Requirement: A pool's result carries its figures under its signature

A pool's job, and a host that records results under its own claim, SHALL
carry each check's CPU time and peak memory in its signed result beside
its wall time. No verifier or verdict SHALL read them.

#### Scenario: A pool's build

- **WHEN** a pool's job runs `cli:dist-x86_64-linux` and its sign job
  signs the result
- **THEN** the lead records the check's `cpu_ms` and `peak_memory` with
  its result, and the verdict reads its outcome alone

### Requirement: sluice costs shows each declared cost beside what it measured

`sluice costs <branch>` SHALL show, for each check the branch's gate
requires, the cost it takes and the key that gives it, or the even share
on this host where none does, and for each of its tasks what its last
twenty results on this host measured: cores, its CPU time divided by its
wall time, as their median; peak memory, the largest; wall time, the
median; and how many results. `--json` SHALL give the same document.

#### Scenario: A release build measured

- **WHEN** `main` requires `cli:dist-aarch64-linux`, `[costs]` gives
  `"cli:dist-*" = { cores = 8, memory = "12G" }`, and its last four
  results on this host each used about 7.5 cores and at most 10 GiB
- **THEN** `sluice costs main` shows `cli:dist-aarch64-linux` declared
  at eight cores and 12 GiB by `cli:dist-*`, beside about 7.5 cores and
  10 GiB measured over 4 results

#### Scenario: A check with no cost

- **WHEN** `main` requires `root:licenses`, which no key of `[costs]`
  names, on a host whose allocation is twelve cores with `max = 3`
- **THEN** `sluice costs main --json` gives `root:licenses` no declared
  cost and an even share of four cores

#### Scenario: Never measured

- **WHEN** a check of `main`'s gate has no result on this host
- **THEN** `sluice costs main` shows its cost and says it has no result
  measured here

### Requirement: Measurements decide nothing

A check's CPU time and peak memory SHALL be read by no round, start,
room, claim, gate, verdict, blame or replay: a run's cost is what the
policy declares, and the host's room counts only declared costs.

#### Scenario: A check that uses more than it declares

- **WHEN** `cli:build` declares two cores and its runs measure six
- **THEN** each of its runs is counted at two cores and given two, and
  `sluice costs` shows the six beside the two
