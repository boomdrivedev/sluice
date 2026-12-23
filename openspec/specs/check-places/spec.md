# check-places Specification

## Purpose
Lets a policy say where each check may run, on the branch's hosts or in
its named pools, and holds every run sluice starts to the checks that may
run where it runs (`a-policy-lists-where-a-check-may-run@45e88444965b`).

## Requirements

### Requirement: The policy lists where a check may run in [place]

The policy SHALL accept a `[place]` table. Each key SHALL name a check by
its task, a pattern of tasks or its `#tag`, as a `[costs]` key does, and
each value SHALL list the places the check may run in: the name of a
pool of the policy, or `"hosts"` for the branch's hosts. The order of a
list SHALL decide nothing. A policy that writes no `[place]` SHALL read
and run as it did before.

#### Scenario: The archives in a pool

- **WHEN** a policy names `[pools.github]`, `main` requires
  `#check-static`, `cli:dist-x86_64-linux` and `cli:build`, and
  `[place]` gives `"cli:dist-*" = ["github"]` and
  `"#check-static" = ["hosts"]`
- **THEN** the policy reads, `cli:dist-x86_64-linux` may run only in the
  pool `github`, `#check-static` only on the branch's hosts, and
  `cli:build` on the hosts and in every pool

#### Scenario: No [place]

- **WHEN** a policy names `[pools.forge]` and writes no `[place]`
- **THEN** every required check may run on the branch's hosts and in
  `forge`, as it could before

### Requirement: A [place] list that names no place sluice knows is refused

The policy SHALL be refused, naming `[place]` and the check, where an
entry's value is not a list of names, the list is empty, a name is
neither `"hosts"` nor a pool of the policy, or the list names one place
twice. Where the policy names a pool `hosts`, a list that names
`"hosts"` SHALL be refused, since it could mean either.

#### Scenario: A pool the policy lacks

- **WHEN** the policy names `[pools.github]` alone, and `[place]` gives
  `"cli:dist-*" = ["forge"]`
- **THEN** the policy is refused, and the message names `[place]`,
  `cli:dist-*`, `forge` and the pool `github`

#### Scenario: An empty list

- **WHEN** `[place]` gives `"cli:build" = []`
- **THEN** the policy is refused, and the message names `[place]` and
  `cli:build`

#### Scenario: A pool named hosts

- **WHEN** the policy names `[pools.hosts]`, and `[place]` gives
  `"cli:build" = ["hosts"]`
- **THEN** the policy is refused, and the message names `[place]`,
  `cli:build` and the pool `hosts`

### Requirement: A check may run only where every key that names it lets it

A check SHALL be read as a run holds it, by the name the gate requires
it by. It SHALL run only in the places that every `[place]` key naming
it lists. A key SHALL name no task that the check reaches only through
a tag. A check that no key names SHALL run on the branch's hosts and in
every pool of the policy.

#### Scenario: Two keys

- **WHEN** `[place]` gives `"cli:*" = ["hosts", "github"]` and
  `"cli:dist-*" = ["github"]`
- **THEN** `cli:dist-x86_64-linux` may run only in `github`, and
  `cli:build` on the hosts and in `github`

#### Scenario: A task under a tag

- **WHEN** `main` requires `#check-static`, which holds `cli:lint`, and
  `[place]` gives `"cli:lint" = ["github"]` alone
- **THEN** `#check-static` may run on the branch's hosts and in every
  pool

### Requirement: A required check left no place is refused

The policy SHALL be refused where a branch requires a check that the
`[place]` keys naming it leave no place in common, and the message SHALL
name the branch, the check and each of those keys.

#### Scenario: No place in common

- **WHEN** `main` requires `cli:dist-x86_64-linux`, and `[place]` gives
  `"cli:*" = ["hosts"]` and `"cli:dist-*" = ["github"]`
- **THEN** the policy is refused, and the message names `main`,
  `cli:dist-x86_64-linux`, `cli:*` and `cli:dist-*`

### Requirement: A host claims a run only where its checks may run on hosts

A host SHALL claim a run only where every check of the run may run on
the branch's hosts, whatever room the host has. A run that holds a
check no `[place]` key names, and no other check, SHALL be claimable by
a host as before.

#### Scenario: A build kept off an idle box

- **WHEN** `main` requires `cli:build` on `linux-x64`, `[place]` gives
  `"cli:build" = ["forge"]`, and the box, which signs for `linux-x64`
  and is trusted by `main`, holds nothing
- **THEN** the box claims no run of `cli:build`, and the lead gives the
  run to `forge`

#### Scenario: A check with no entry

- **WHEN** the same `main` requires `#check-fast` on `linux-x64`, and no
  `[place]` key names it
- **THEN** the box claims the run of `#check-fast`

### Requirement: A worktree's run holds only the checks that may run on its host

A worktree's run SHALL hold only the gate's required checks that
`[place]` lets run on the branch's hosts and that the gate requires on
any system or on the host's own, as the policy names it. It SHALL leave
out every other required check, name it with where it runs, record
nothing for it, and exit by the checks it holds
(`a-branchs-gate-is-its-policys@644db2454dbc`).

#### Scenario: An archive kept to Linux by its systems

- **WHEN** `main` requires `#check-static` on `macos-arm64` and
  `weir:dist-x86_64-linux` on `linux-x64` alone, by `systems_for`, no
  `[place]` key names either, and a worktree's run is on a
  `macos-arm64` host
- **THEN** the run holds `#check-static` and leaves out
  `weir:dist-x86_64-linux`, named with `linux-x64`

#### Scenario: A check sent to the pool

- **WHEN** the same `main` requires `site:release`, and `[place]` gives
  `"site:release" = ["forge"]`
- **THEN** the run leaves out `site:release`, named with `forge`

#### Scenario: A check on the host's system

- **WHEN** the same `main` requires `cli:build` on `linux-x64` and
  `macos-arm64`
- **THEN** the run on the `macos-arm64` host holds `cli:build`

### Requirement: A pull request's head run holds only the checks its pool may run

A run of a pull request's head on the branch's pool on GitHub SHALL hold
only the gate's required checks that may run in that pool and that the
gate requires on any system or on the run's own, as the policy names it
(`a-pass-on-one-system-never-stands-for-another@d3e870c68add`). Every
other required check SHALL be left out of the run, and run on a
combination of the branch as any other check. A run that would hold no
check SHALL start nothing, and say so with its pool and its system.

#### Scenario: A host's check on a pull request

- **WHEN** `main`'s policy names `[pools.github]`, `main` requires
  `#check-static` and `cli:dist-x86_64-linux`, `[place]` gives
  `"#check-static" = ["hosts"]`, and `sluice-pr`'s run job runs a pull
  request's head
- **THEN** its run holds `cli:dist-x86_64-linux` and not `#check-static`

#### Scenario: Each system's archive on a pull request

- **WHEN** `main` requires `cli:dist-x86_64-linux` on `linux-x64` alone
  and `cli:dist-aarch64-linux` on `linux-arm64` alone, by `systems_for`,
  and `sluice-pr`'s run job runs a pull request's head on each system
- **THEN** the run on `linux-x64` holds `cli:dist-x86_64-linux` and not
  `cli:dist-aarch64-linux`, and the run on `linux-arm64` the reverse
  (`a_heads_run_holds_only_the_checks_the_gate_asks_of_its_system` in
  `crates/sluice-conformance/tests/peers.rs`)
