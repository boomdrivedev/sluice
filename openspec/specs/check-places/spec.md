# check-places Specification

## Purpose
Lets a policy say where each check may run, on the branch's hosts or in
its named pools, and holds every run sluice starts to the checks that may
run where it runs (`a-policy-lists-where-a-check-may-run@840893b4924b`).

## Requirements

### Requirement: The policy lists where a check may run in [runs_on]

The policy SHALL accept a `[runs_on]` table. Each key SHALL name a check
by its task, a pattern of tasks or its `#tag`, as a `[costs]` key does,
and each value SHALL list the places the check may run in: the name of a
pool of the policy, of any kind, or `"hosts"` for every host of the
branch, a pool's machines among them. The order of a list SHALL decide
nothing. A policy that writes no such table SHALL read and run as it did
before.

#### Scenario: The archives in a pool

- **WHEN** a policy names `[pools.github]`, `main` requires
  `#check-static`, `cli:dist-x86_64-linux` and `cli:build`, and
  `[runs_on]` gives `"cli:dist-*" = ["github"]` and
  `"#check-static" = ["hosts"]`
- **THEN** the policy reads, `cli:dist-x86_64-linux` may run only in the
  pool `github`, `#check-static` only on the branch's hosts, and
  `cli:build` on the hosts and in every pool

#### Scenario: Tests in a pool of hosts

- **WHEN** a policy names `[pools.studio]`, a pool of hosts, and
  `[runs_on]` gives `"control-plane:test-*" = ["studio"]`
- **THEN** the policy reads, and `control-plane:test-unit` may run only
  on the hosts that sign as `studio`'s signer

#### Scenario: No [place]

- **WHEN** a policy names `[pools.forge]` and writes neither `[runs_on]`
  nor `[place]`
- **THEN** every required check may run on the branch's hosts and in
  `forge`, as it could before

### Requirement: A [runs_on] list that names no place sluice knows is refused

The policy SHALL be refused, naming `[runs_on]` and the check, where an
entry's value is not a list of names, the list is empty, a name is
neither `"hosts"` nor a pool of the policy, or the list names one place
twice. Where the policy names a pool `hosts`, a list that names
`"hosts"` SHALL be refused, since it could mean either.

#### Scenario: A pool the policy lacks

- **WHEN** the policy names `[pools.github]` alone, and `[runs_on]` gives
  `"cli:dist-*" = ["forge"]`
- **THEN** the policy is refused, and the message names `[runs_on]`,
  `cli:dist-*`, `forge` and the pool `github`

#### Scenario: An empty list

- **WHEN** `[runs_on]` gives `"cli:build" = []`
- **THEN** the policy is refused, and the message names `[runs_on]` and
  `cli:build`

#### Scenario: A pool named hosts

- **WHEN** the policy names `[pools.hosts]`, and `[runs_on]` gives
  `"cli:build" = ["hosts"]`
- **THEN** the policy is refused, and the message names `[runs_on]`,
  `cli:build` and the pool `hosts`

### Requirement: A check may run only where every key that names it lets it

A check SHALL be read as a run holds it, by the name the gate requires
it by. It SHALL run only in the places that every `[runs_on]` key naming
it lists, a pool of hosts being among `"hosts"`. A key SHALL name no
task that the check reaches only through a tag. A check that no key
names SHALL run on the branch's hosts and in every pool of the policy.

#### Scenario: Two keys

- **WHEN** `[runs_on]` gives `"cli:*" = ["hosts", "github"]` and
  `"cli:dist-*" = ["github"]`
- **THEN** `cli:dist-x86_64-linux` may run only in `github`, and
  `cli:build` on the hosts and in `github`

#### Scenario: Every host, and one pool of them

- **WHEN** `[pools.studio]` is a pool of hosts, and `[runs_on]` gives
  `"cli:*" = ["hosts"]` and `"cli:test" = ["studio"]`
- **THEN** the policy reads, and `cli:test` may run only in `studio`

#### Scenario: A task under a tag

- **WHEN** `main` requires `#check-static`, which holds `cli:lint`, and
  `[runs_on]` gives `"cli:lint" = ["github"]` alone
- **THEN** `#check-static` may run on the branch's hosts and in every
  pool

### Requirement: A required check left no place is refused

The policy SHALL be refused where a branch requires a check that the
`[runs_on]` keys naming it leave no place in common, and the message
SHALL name the branch, the check and each of those keys.

#### Scenario: No place in common

- **WHEN** `main` requires `cli:dist-x86_64-linux`, and `[runs_on]` gives
  `"cli:*" = ["hosts"]` and `"cli:dist-*" = ["github"]`
- **THEN** the policy is refused, and the message names `main`,
  `cli:dist-x86_64-linux`, `cli:*` and `cli:dist-*`

### Requirement: A host claims a run only where its checks may run on it

A host SHALL claim a run only where every check of the run may run on
that host, whatever room the host has and whether or not it leads the
branch: a check may run on it where the check's places hold `"hosts"`,
or a pool of hosts whose signer the host signs as. A run that holds a
check no `[runs_on]` key names, and no other check, SHALL be claimable
by a host as before.

#### Scenario: A build kept off an idle box

- **WHEN** `main` requires `cli:build` on `linux-x64`, `[runs_on]` gives
  `"cli:build" = ["forge"]`, and the box, which signs for `linux-x64`
  and is trusted by `main`, holds nothing
- **THEN** the box claims no run of `cli:build`, and the lead gives the
  run to `forge`

#### Scenario: Two hosts of one system, one in the pool

- **WHEN** hosts `deneb` and `studio` are both `macos-arm64` and idle,
  each signs as a signer of its own that `main` trusts, `deneb` leads
  `main`, `[pools.studio]` signs as `studio`'s signer, and `[runs_on]`
  gives `"a:test" = ["studio"]`
- **THEN** `deneb` claims no run of `a:test`, `studio` claims it, and the
  submission lands on `studio`'s pass

#### Scenario: A check with no entry

- **WHEN** the same `main` requires `#check-fast`, and no `[runs_on]` key
  names it
- **THEN** either host may claim the run of `#check-fast`

### Requirement: A worktree's run holds only the checks that may run on its host

A worktree's run SHALL hold only the gate's required checks that
`[runs_on]` lets run on its own host and that the gate requires on any
system or on the host's own, as the policy names it. It SHALL leave out
every other required check, name it with where it runs, record nothing
for it, and exit by the checks it holds
(`a-branchs-gate-is-its-policys@c9ed6f99ab85`).

#### Scenario: An archive kept to Linux by its systems

- **WHEN** `main` requires `#check-static` on `macos-arm64` and
  `weir:dist-x86_64-linux` on `linux-x64` alone, by `systems_for`, no
  `[runs_on]` key names either, and a worktree's run is on a
  `macos-arm64` host
- **THEN** the run holds `#check-static` and leaves out
  `weir:dist-x86_64-linux`, named with `linux-x64`

#### Scenario: A check sent to the pool

- **WHEN** the same `main` requires `site:release`, and `[runs_on]` gives
  `"site:release" = ["forge"]`
- **THEN** the run leaves out `site:release`, named with `forge`

#### Scenario: A check kept to a pool of hosts

- **WHEN** `[runs_on]` gives `"a:test" = ["studio"]`, a pool of hosts,
  and one worktree's run is on a host that signs as the pool's signer
  and another's on a host of the same system that signs as `sessions`
- **THEN** the first run holds `a:test`, and the second leaves it out,
  named with `studio`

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
combination of the branch as any other check.

#### Scenario: A host's check on a pull request

- **WHEN** `main`'s policy names `[pools.github]`, `main` requires
  `#check-static` and `cli:dist-x86_64-linux`, `[runs_on]` gives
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
  `crates/sluice-conformance/tests/conformance/peers.rs`)

### Requirement: A pull request's job that is asked nothing ends green

A run of a pull request's head that would hold no check SHALL start
nothing, say so in one line with its pool and its system, and end its job
with success. Nothing SHALL be signed or count as passed by it
(`a-pull-requests-head-run-counts-for-no-merge@44a73a522223`).

#### Scenario: A branch that asks nothing of the pool

- **WHEN** `main` names `[pools.forge]` and requires nothing, or only
  checks that `[runs_on]` keeps to the hosts, or none on the run's system,
  and `sluice-pr`'s run job runs a pull request's head there
- **THEN** the job says `main asks nothing of the pool forge on
  macos-arm64, so no check ran`, keeps no checkout and exits 0
  (`job_run_of_a_head_that_nothing_is_asked_of_ends_green` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: A green job passes no check that nothing gives

- **WHEN** a pull request's head requires `#ghost` on the hosts alone, no
  task of its tree has that tag, and the head's job ended green with
  nothing asked of the pool
- **THEN** a submit of that head is refused, naming `#ghost`
  (`a_green_job_that_ran_nothing_passes_no_check_that_nothing_gives` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A policy that writes [place] is read as [runs_on]

A policy that writes a `[place]` table and no `[runs_on]` SHALL be read
as if it wrote `[runs_on]` with the same entries, and `sluice status`
SHALL warn that the table's name is `[runs_on]`. A refusal of an entry
SHALL name the table as the policy writes it. A policy that writes both
tables SHALL be refused, naming both.

#### Scenario: A main that holds the old name

- **WHEN** `main`'s policy writes `[place]` with
  `"cli:dist-*" = ["github"]`, and a submission to `main` is tested on a
  host that runs this sluice
- **THEN** `cli:dist-x86_64-linux` runs only in `github`, the submission
  lands, and `sluice status main` warns that `[place]` is named
  `[runs_on]`

#### Scenario: An entry refused under the old name

- **WHEN** a policy writes `[place]` with `"cli:build" = []`
- **THEN** the policy is refused, and the message names `[place]` and
  `cli:build`

#### Scenario: Both names

- **WHEN** a policy writes `[place]` and `[runs_on]`
- **THEN** the policy is refused, and the message names both tables

### Requirement: A follow-up run keeps the places of the run it follows

A run that follows another SHALL be held to the places of the run it
follows where it holds a task that run was not given by name, since that
task was reached through a tag.

#### Scenario: A tag's task run again

- **WHEN** `[runs_on]` gives `"#gate" = ["studio"]` alone, and a run of
  `#gate` on `studio` ends with `a:test`, a task of the tag, undecided
- **THEN** the follow-up run, which holds `a:test` alone, is claimed by
  `studio` and never by `deneb`, and the gate counts `studio`'s pass of it

### Requirement: A pass counts only from a signer its check's places admit

On a branch with signers and a remote, the gate SHALL count a result of
a check only where the check's places admit its signer: `"hosts"` admits
each `ssh` signer, a pool the signer it names, and a check with no entry
every signer. A result of any other signer SHALL be missing, never a
fail, and SHALL prove no replay
(`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`).

#### Scenario: Another host's pass of the same key

- **WHEN** `[runs_on]` keeps `a:test` to the pool `studio`, `main`
  trusts the signers `sessions` and `studio`, and the only recorded pass
  of `a:test`'s key is signed by `sessions` on the same system
- **THEN** `studio`'s replay of that key is unproven, `a:test` runs
  again on `studio` with no replay, and the submission lands on that
  pass

#### Scenario: A run another host reported

- **WHEN** a run of `a:test`, kept to `studio`, ends with a pass that a
  host signed as `sessions`
- **THEN** the check is missing, nobody is blamed, and a follow-up run
  holds it, open to `studio` alone

#### Scenario: A landing reads the results again

- **WHEN** a combination's checks read as passed, and the only signed
  result of `a:test`, kept to `studio`, is by `sessions`
- **THEN** the combination does not land, and `a:test` is named with the
  signer that its places do not admit

#### Scenario: A check with no entry

- **WHEN** no `[runs_on]` key names `b:test`, and `sessions` signed its
  pass
- **THEN** the pass counts, as it did before
