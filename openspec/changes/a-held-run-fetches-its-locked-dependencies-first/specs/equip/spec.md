## MODIFIED Requirements

### Requirement: A working copy is equipped by one sequence

sluice SHALL equip a working copy by these steps, in order: the
toolchain the branch's policy names, its output the environment of the
steps after it; under the moon runner, `proto install --config-mode
upwards` where the working copy holds a `.prototools`, `moon --version`
and `moon setup`; and, before a run the policy holds from the network,
`cargo fetch`. Under the command runner only the toolchain and the fetch
SHALL run (`every-working-copy-is-equipped-by-one-sequence`).

#### Scenario: A moon repository whose pins nothing has installed

- **WHEN** a worktree holds a `.prototools`, its policy names a toolchain
  and the moon runner, and no moon is installed until `proto install`
  installs it
- **THEN** `sluice equip main` runs the toolchain, `proto install
  --config-mode upwards`, `moon --version` and `moon setup` in that
  order, each passes, and the command exits 0
  (`sluice_equip_equips_a_worktree_in_sluice_host` in
  `crates/sluice/tests/end_to_end/commands.rs`;
  `equipping_runs_the_toolchain_then_the_runners_steps_each_to_its_stop`
  in `crates/sluice/src/profiles/checks.rs`)

#### Scenario: Nothing pinned

- **WHEN** the worktree holds no `.prototools`
- **THEN** no `proto install` step is run or named, and `moon --version`
  follows the toolchain (`a_working_copy_that_pins_nothing_installs_nothing`
  in `crates/sluice/src/profiles/checks.rs`)

#### Scenario: The command runner

- **WHEN** the branch's policy names `runner = "command"` and a toolchain,
  and lets its runs reach the network
- **THEN** the toolchain is the one step; with no toolchain there is no
  step, `sluice equip` says there is nothing to equip, and exits 0
  (`the_command_runner_is_equipped_by_its_toolchain_alone` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A run held from the network

- **WHEN** a combination's checkout holds a `.prototools` and a
  `Cargo.lock` beside its `Cargo.toml`, its policy names a toolchain and
  the moon runner and says `[executor] network = "localhost"`, and the
  combination affects a required check
- **THEN** the toolchain, `proto install`, `moon --version`, `moon setup`
  and `cargo fetch` run in that order, and the check runs after them
  (`a_held_run_fetches_its_locked_dependencies_last` in
  `crates/sluice/src/profiles/checks.rs`)

## ADDED Requirements

### Requirement: A run held from the network fetches its locked dependencies last

Before a check or a command runs in a working copy whose branch's policy
says `[executor] network = false` or `"localhost"`, and whose top holds a
`Cargo.lock` beside its `Cargo.toml`, sluice SHALL end the sequence with
the step `cargo fetch` there, which fetches every package the lock names,
for every platform. A run whose policy lets it reach the network, and a
working copy with no such lock, SHALL get no fetch.

#### Scenario: A combination's run that runs a check

- **WHEN** a combination held to `"localhost"` affects a required check,
  and its checkout's top holds `Cargo.toml` and `Cargo.lock`
- **THEN** `cargo fetch` runs after `moon setup` and before the check,
  at the checkout's top, and names no platform
  (`a_held_run_fetches_its_locked_dependencies_last` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: An agent's command

- **WHEN** an agent runs `sluice exec main -- cargo clippy` in a worktree
  holding `Cargo.toml` and `Cargo.lock`, and `main`'s policy says
  `[executor] network = false`
- **THEN** `cargo fetch` runs after `moon setup` and before the command
  (`a_held_command_is_fetched_for_first`)

#### Scenario: The command runner

- **WHEN** the policy names `runner = "command"`, a toolchain and
  `[executor] network = "localhost"`, and the checkout holds
  `Cargo.toml` and `Cargo.lock`
- **THEN** the steps are the toolchain and `cargo fetch`, in that order
  (`a_held_run_under_the_command_runner_fetches_after_the_toolchain`)

#### Scenario: A run that may reach the network

- **WHEN** the policy says `[executor] network = true`, or names no
  `network`, and the checkout holds `Cargo.toml` and `Cargo.lock`
- **THEN** no cargo is run in equipping it
  (`a_run_that_may_reach_the_network_fetches_nothing`)

#### Scenario: No lock at the top

- **WHEN** a held run's checkout holds a `Cargo.toml` and no `Cargo.lock`
  at its top
- **THEN** no cargo is run in equipping it
  (`a_run_that_may_reach_the_network_fetches_nothing`)

#### Scenario: A combination that runs nothing

- **WHEN** a held combination affects no required check
- **THEN** its checkout is equipped up to `moon --version` alone, and
  `cargo fetch` is not run
  (`a_held_run_that_runs_nothing_is_never_fetched_for`)

### Requirement: The fetch reaches the network only for what the caches lack

The step SHALL first ask cargo to fetch from the caches alone, with no
network, and SHALL fetch with the network only where that call fails.
The step's words SHALL be what its last call printed.

#### Scenario: Every package is in the caches

- **WHEN** `cargo fetch --locked --offline` exits 0
- **THEN** it is the step's one cargo call, and the step passes
  (`a_fetch_reaches_the_network_only_for_what_the_caches_lack` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A package the caches lack

- **WHEN** `cargo fetch --locked --offline` exits 101, and `cargo fetch
  --locked` then exits 0 printing `Downloaded winreg v0.56.0`
- **THEN** the step passes with the words `Downloaded winreg v0.56.0`
  (`a_fetch_reaches_the_network_only_for_what_the_caches_lack`)

### Requirement: The fetch neither resolves past the lock nor writes it

Every cargo call of the fetch SHALL hold `--locked`, so that cargo
fetches no package the lock does not name and refuses, rather than
writes, a lock that does not hold what its manifests need.

#### Scenario: Each call holds the lock

- **WHEN** a held run's checkout is fetched for, from a warm cache and
  from a cold one
- **THEN** each cargo call asked is `cargo fetch` with `--locked`
  (`a_fetch_reaches_the_network_only_for_what_the_caches_lack`)

#### Scenario: A lock its manifests outgrew

- **WHEN** both cargo calls exit 101 printing `error: cannot update the
  lock file Cargo.lock because --locked was passed to prevent this`
- **THEN** the step fails with those words, and no other cargo call is
  made (`a_lock_its_manifests_outgrew_fails_the_fetch`)

### Requirement: A fetch that fails is a failed step and blames nobody

A fetch that fails SHALL be the failure of the step `cargo fetch`,
whatever failed it: the registry refusing it, no network, a lock its
manifests outgrew, or a cargo that could not be run. The run SHALL then
be one that could not start: its tests not run with the step's words,
and no submission blamed.

#### Scenario: The registry refuses

- **WHEN** a held combination's `cargo fetch --locked` exits 101 printing
  `error: failed to download winreg v0.56.0`
- **THEN** the run's start fails at equip with words beginning
  `cargo fetch: exited 101`, its check is not run, and nobody is blamed
  (`a_refused_fetch_could_not_start` in
  `crates/sluice/src/profiles/checks.rs`; the record of a run that could
  not start is `run-outcome`'s, held as before)

### Requirement: The fetch runs with a run's environment and is not told it is offline

The step SHALL run outside the executor at the working copy's top, with
the environment a run of the branch starts from, the host's caches'
variables among them, and the toolchain's output sourced. It SHALL NOT
get `PROTO_OFFLINE`, which only the run's own command gets.

#### Scenario: The host's cargo home

- **WHEN** the host declares a cache whose `env` sets `CARGO_HOME`, and a
  held run's checkout is fetched for
- **THEN** both cargo calls get that `CARGO_HOME` and no
  `PROTO_OFFLINE`, and the run's command gets `PROTO_OFFLINE=1`
  (`the_fetch_gets_a_runs_environment_and_no_offline_word` in
  `crates/sluice/src/profiles/checks.rs`)

### Requirement: sluice equip fetches where its policy holds runs from the network

`sluice equip <branch>` SHALL run the fetch as its last step where the
policy it reads holds the branch's runs from the network, and SHALL list
the step as `cargo fetch` in what it prints and in its `--json` document.

#### Scenario: The policy it reads

- **WHEN** the policy at `main`'s revision says `[executor] network =
  "localhost"`, and `sluice equip main` runs
- **THEN** the check seam is asked to equip through the setup with that
  network (`equip_asks_with_the_policys_network` in
  `crates/sluice/tests/equip.rs`)

#### Scenario: Through sluice host

- **WHEN** a worktree holds `Cargo.toml` and `Cargo.lock`, its policy
  holds runs to `"localhost"`, and `sluice equip main` runs with a
  stand-in `cargo` on the toolchain's path
- **THEN** it prints `cargo fetch: passed` after `moon setup: passed`,
  and the stand-in was asked `cargo fetch --locked --offline` at the
  worktree's top (`sluice_equip_fetches_where_its_policy_holds_runs` in
  `crates/sluice/tests/end_to_end/commands.rs`)
