# equip Specification

## Purpose
How sluice makes a working copy ready for its branch's runner before
anything runs in it: one sequence of steps for every checkout, worktree
and preview it runs a check or a command in, and `sluice equip` for a
working copy sluice did not make.

## Requirements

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

### Requirement: The sequence stops at the first step that fails

Each step SHALL give its outcome and its words, and no step SHALL run
after one that failed. A moon below 2.6 SHALL fail `moon --version`.
A step's words SHALL be what it printed, its output then its error
stream, the toolchain's error stream alone; a step that failed SHALL be
given sluice's reason before them (147; record 0081).

#### Scenario: The setup fails

- **WHEN** `moon setup` exits 1 printing `error: no such toolchain`
- **THEN** `sluice equip main --json` prints the steps `toolchain`,
  `proto install` and `moon --version` passed, then `moon setup` failed
  with words `exited 1: error: no such toolchain`, and exits 1
  (`equip_stops_at_the_step_that_failed` in
  `crates/sluice/tests/checks.rs`; `a_failed_step_exits_1` in
  `crates/sluice/tests/in_process/equip.rs`)

#### Scenario: An old moon

- **WHEN** the moon the toolchain puts first answers `moon 2.5.3`
- **THEN** `moon --version` fails with words naming `moon 2.5.3` and
  moon 2.6, and `moon setup` is not run (`an_old_moon_is_refused` in
  `crates/sluice/tests/profiles/moon.rs`)

#### Scenario: The toolchain fails

- **WHEN** the toolchain exits 1 printing `error: flake.lock is not up to
  date` on its error stream
- **THEN** the one step is `toolchain`, failed, with words `exited 1:
  error: flake.lock is not up to date`, and nothing of the runner is run
  (`a_toolchain_that_fails_runs_nothing_after_it`)

### Requirement: A step's words hold no secret of the host's

What a step printed SHALL be cleaned, on the host that ran it and before
it is in any answer, record or log, of the secrets that a failed check's
output is cleaned of, in the same forms, a secret too short to take out
named by its variable
(`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`). So SHALL what
the task runner printed where it refuses what a run's start or a reading
asks of it. The secrets that the toolchain gave the step SHALL be taken
out too.

#### Scenario: A step prints a secret of the host's

- **WHEN** the host's `[[caches]]` give every run `CACHE_PASSWORD`, and
  the toolchain, `moon setup` or `moon query tasks` fails printing its
  value
- **THEN** the words the start fails with, the step's words and the
  refused list hold `[redacted]` in its place
  (`a_step_before_the_checks_says_no_secret_of_the_hosts` in
  `crates/sluice/src/profiles/checks.rs`)

### Requirement: The toolchain's script is sourced by a bash sluice names

sluice SHALL source what the toolchain printed, before each later step,
each command of a run and the release command, with the bash the
toolchain step names on the run's PATH: the first `bash` there whose
`--version` names version 4 or later, run by its path, never one a
command looks up. A pool's chain of several setups SHALL run in it too
(`known-setups`). devenv's script uses bash 4's `;&`, and macOS's
`/bin/bash` is 3.2 (`tools-at-their-pinned-versions@274efe1244ff`).

#### Scenario: A bash 3.2 first on the PATH

- **WHEN** the caller's PATH holds a bash that names version 3.2.57 first
  and a bash 5 after it, and the toolchain prints `;&` before it puts
  moon on the path
- **THEN** `sluice exec main -- moon --version` equips the worktree, runs
  moon and exits 0
  (`a_toolchain_is_sourced_by_the_first_current_bash_on_the_runs_path` in
  `crates/sluice/tests/end_to_end/commands.rs`;
  `the_command_runner_against_real_processes` in
  `crates/sluice/tests/end_to_end/processes.rs`;
  `the_toolchain_is_sourced_by_the_first_current_bash_on_the_runs_path` in
  `crates/sluice/src/profiles/checks.rs`)

### Requirement: A PATH with no current bash fails the toolchain step

A run's PATH that holds no `bash` of version 4 or later SHALL fail the
toolchain step before the toolchain runs, with words that name each
`bash` on the PATH and the version it names.

#### Scenario: No current bash on the PATH

- **WHEN** the run's PATH holds only a bash that names version 3.2.57
- **THEN** the toolchain step fails with words naming that bash and
  `bash 3.2.57`, and the toolchain is not run
  (`the_toolchain_is_sourced_by_the_first_current_bash_on_the_runs_path` in
  `crates/sluice/src/profiles/checks.rs`;
  `a_path_with_no_current_bash_is_refused_naming_each_bash_and_its_version`
  in `crates/sluice-setup/src/lib.rs`)

### Requirement: sluice equip equips the working copy it runs in

`sluice equip <branch>` SHALL equip, through the setup, the top of the
git worktree holding the folder it runs in, by the policy at
`--at <revision>` where one is named and at the branch's current
revision otherwise, as this host last fetched it for a branch on a
remote. With `--at` it SHALL read nothing of the branch,
and SHALL equip by the revision's `[tests]` whether or not its
`[branches]` names the branch; the revision need not be one the branch
has landed (147, 56; record 0081).

#### Scenario: At a revision named

- **WHEN** `main`'s current revision names one toolchain and an earlier
  revision another, and `sluice equip main --at <earlier>` runs
- **THEN** the earlier revision's toolchain is the one asked for, and
  the document's `revision` is the earlier revision in full
  (`equip_reads_the_policy_at_the_revision_named` in
  `crates/sluice/tests/in_process/equip.rs`)

#### Scenario: At a revision whose policy manages no branch

- **WHEN** a revision's policy names a toolchain and no `[branches]`
  table, and `sluice equip main --at <revision>` runs
- **THEN** that toolchain is the one asked for, and the command exits 0
  (`equip_at_a_revision_equips_whatever_its_branches_name` in
  `crates/sluice/tests/in_process/equip.rs`)

#### Scenario: At the branch's revision

- **WHEN** `sluice equip main` runs with no `--at`
- **THEN** the policy at `main`'s current revision is the one asked for
  (`equip_reads_the_branchs_policy`)

#### Scenario: From a folder inside the worktree

- **WHEN** `sluice equip main` runs in a folder below the worktree's top
- **THEN** the steps run at the worktree's top, where its `.prototools`
  is (`equip_runs_at_the_top_of_the_worktree` in
  `crates/sluice/tests/equip_tools.rs`)

### Requirement: sluice equip answers its steps in one document

With `--json`, `sluice equip` SHALL print on stdout one document,
`{"branch", "revision", "copy", "steps": [{"step", "passed",
"words"}]}`, each step named as sluice runs it. It SHALL exit 0 when
every step passed, and when there was none, and 1 when one failed.
Without `--json` it SHALL print each step and its outcome on a line of
its own, and a failed step's words after it (147, the command).

#### Scenario: Every step passed

- **WHEN** every step passes under `--json`
- **THEN** stdout is one document whose `steps` name each step with
  `passed: true`, stderr is empty, and the command exits 0
  (`every_step_passed_exits_0` in `crates/sluice/tests/in_process/equip.rs`)

#### Scenario: Printed for a person

- **WHEN** `sluice equip main` runs without `--json` and `moon setup`
  fails
- **THEN** it prints `equipping <worktree> for main at <revision>`, a
  `<step>: passed` line for each step that passed, `moon setup: failed`,
  and the step's words indented beneath it
  (`a_failed_step_is_printed_with_its_words`)

### Requirement: A refusal gives no steps

`sluice equip` SHALL refuse, running nothing, a branch it cannot read, a
revision that is no commit in the repository, a revision that holds no
policy, a folder in no worktree, and, without `--at`, a branch whose
policy at its current revision names no `[branches]` table for it.
With `--json` a refusal SHALL be `{"error": {"kind", "message",
"next"}}` with no `steps`, and every refusal SHALL exit 2 (147; record
0081).

#### Scenario: No such branch

- **WHEN** `sluice equip nosuch --json` runs
- **THEN** stdout is one error document whose `kind` is `refused`, whose
  `message` names `nosuch`, and which holds no `steps`; the fake check
  seam was asked nothing; and the command exits 2
  (`equip_refuses_a_branch_it_cannot_read` in
  `crates/sluice/tests/in_process/equip.rs`)

#### Scenario: A branch the policy does not manage

- **WHEN** `sluice equip main` runs with no `--at`, and the policy at
  `main`'s current revision has no `[branches]` table naming `main`
- **THEN** the refusal names `.config/sluice.toml`, the revision and the
  branch, and the command exits 2
  (`equip_refuses_a_branch_its_policy_does_not_manage`)

#### Scenario: A revision with no policy

- **WHEN** `sluice equip main --at <revision>` runs, and the revision
  holds no `.config/sluice.toml`
- **THEN** the refusal names `.config/sluice.toml` and the revision, the
  fake check seam was asked nothing, and the command exits 2
  (`equip_refuses_a_revision_with_no_policy`)

#### Scenario: A revision that is no commit

- **WHEN** `sluice equip main --at nosuch` runs
- **THEN** the refusal says `nosuch` names no revision here, and the
  command exits 2 (`equip_refuses_a_revision_it_cannot_read`)

#### Scenario: A folder in no worktree

- **WHEN** `sluice equip main` runs in a repository's bare git directory
- **THEN** the refusal says the folder is in no worktree, nothing is run,
  and the command exits 2 (`equip_refuses_a_folder_in_no_worktree` in
  `crates/sluice/tests/equip_tools.rs`)

### Requirement: sluice equip adopts and keeps nothing

`sluice equip` SHALL hold no ports, write no record of the working copy,
take no part of the host's bound and wait for no room in it, and SHALL
leave nothing of its own once it answers: the toolchain's script SHALL
be gone (147, 71; rules core.16, core.18, core.46).

#### Scenario: Nothing to release after it

- **WHEN** `sluice equip main` has run in a worktree sluice never ran
  in, under a policy that names no release command
- **THEN** the host's state names no record and no ports for the
  worktree, and `sluice release` there says `nothing to release` and
  exits 0 (`equip_adopts_nothing` in
  `crates/sluice/tests/equip_tools.rs`)

#### Scenario: At the host's bound

- **WHEN** the host's bound is full of running checks
- **THEN** `sluice equip main` runs its steps at once, and the count of
  running checks is unchanged by it
  (`equip_takes_no_part_of_the_bound` in `crates/sluice/tests/in_process/equip.rs`)

#### Scenario: Its script is gone

- **WHEN** `sluice equip main` has answered
- **THEN** no directory of its own is left under the repository's
  `sluice/.runs/` (`equip_keeps_nothing` in
  `crates/sluice/tests/checks.rs`)

### Requirement: Each step runs outside the executor with a run's environment

Each step SHALL run outside the executor, with the environment a run of
the branch's checks starts from: what sluice keeps of its own, the
working copy's paths and the host's caches' variables, and nothing else
of the caller's (147, 35; rule core.46).

#### Scenario: The caller's variables do not reach the steps

- **WHEN** `sluice equip main` runs with `FROM_THE_CALLER=1` in its
  environment, under a host whose cache declares `CACHE_DIR`, and the
  toolchain prints its environment on its error stream
- **THEN** the toolchain's words hold `CACHE_DIR` and `SLUICE_CHECKOUT`,
  and not `FROM_THE_CALLER`
  (`equip_steps_get_a_runs_environment` in
  `crates/sluice/tests/checks.rs`)

### Requirement: A run says where moon's and proto's plugins come from

Each equip step and each run of a branch whose `[tests] runner` is `moon`
SHALL be given `MOON_BUILTIN_REGISTRY_NAMESPACE=titon`, the owner at
ghcr.io of moon's own plugins, on a host and in a pool's job alike. Where
`proto install` equips the working copy, each SHALL be given
`PROTO_BUILTIN_REGISTRY_NAMESPACE=titon` too, the owner of proto's. A run
whose runner is `command` SHALL be given neither by sluice.

#### Scenario: A pool's job with nothing installed

- **WHEN** a pool's job runs `proto install`, `moon --version` and `moon
  setup` with an empty proto home and an empty moon home, and its
  environment sets none of the four variables
- **THEN** each step is given `titon` for both owners and `true` for both
  addresses, and proto and moon fetch their plugins from there
  (`a_run_says_where_moons_and_protos_plugins_come_from` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A moon run that pins no tools

- **WHEN** the working copy of a moon run holds no `.prototools`, and the
  host sets neither variable
- **THEN** the run is given `titon` for moon's plugins, and nothing for
  proto's (`a_run_says_where_moons_and_protos_plugins_come_from`)

#### Scenario: A plain command

- **WHEN** the branch's runner is `command` and the host sets neither
  variable
- **THEN** the run is given neither, whether or not its working copy holds
  a `.prototools`
  (`a_run_says_where_moons_and_protos_plugins_come_from`)

### Requirement: A run fetches the built-in plugins from their releases

With each owner that is `titon`, whoever named it, each step and each run
SHALL be given `MOON_PLUGINS_USE_URL_DIST=true` for moon's plugins and
`PROTO_PLUGINS_USE_URL_DIST=true` for proto's, by which the tool downloads
each plugin from its release's address. With another owner, a mirror, sluice
SHALL give no such variable for that tool.

#### Scenario: A computer with none of the tools yet

- **WHEN** a run, in the sandbox and under the open executor, starts with an
  empty proto home and an empty moon home, on a Mac
- **THEN** its tools and their plugins are fetched and its command starts,
  and that command is refused each of the five services by which macOS gives
  a key or a right
  (`a_run_with_no_tools_yet_starts_in_the_sandbox_or_out_of_it`, with
  stand-ins, and
  `a_real_fetch_with_an_empty_home_starts_in_the_sandbox_or_out_of_it`, by
  hand with the network, both in
  `crates/sluice/tests/end_to_end/processes.rs`)

### Requirement: The steps that fetch the tools reach one service more than a check

On macOS `proto install`, `moon --version`, `moon setup` and each question
that sluice asks moon SHALL reach `com.apple.SecurityServer`, which macOS's TLS asks as it
checks a registry's certificate, so a plugin that a repository names at a
registry is fetched. Each other step and each check SHALL be refused it.
Those that reach it SHALL be refused all else that a check is, and each
file of a key store: the person's, the system's, and one named as a key
store wherever it lies.

#### Scenario: A repository's own plugin at a registry

- **WHEN** `.prototools` names a plugin at ghcr.io and the caches are empty,
  on a Mac
- **THEN** `proto install` fetches it and installs its tool
  (`a_real_fetch_with_an_empty_home_starts_in_the_sandbox_or_out_of_it`, by
  hand with the network)

#### Scenario: A plugin that asks for a key

- **WHEN** a program that one of these steps starts asks a key store for a
  password, a signature, all it holds or what git's `osxkeychain` helper
  asks for, or reads its file by another path
- **THEN** it gets nothing, where the same program outside the hold gets
  each
  (`what_readies_the_tools_gets_nothing_of_a_key_store_in_the_sandbox_or_out_of_it`
  in `crates/sluice/tests/end_to_end/processes.rs`)

### Requirement: Another owner of the plugins wins over sluice's

A value that the host sets for `MOON_BUILTIN_REGISTRY_NAMESPACE`,
`PROTO_BUILTIN_REGISTRY_NAMESPACE`, `MOON_PLUGINS_USE_URL_DIST` or
`PROTO_PLUGINS_USE_URL_DIST` SHALL reach each equip step and each
run, whatever the runner, in place of sluice's. A value that the script of
the toolchain sets SHALL win over both, since each command runs with the
script sourced. No workflow and no policy names them.

#### Scenario: A host with a mirror

- **WHEN** the host sets `MOON_BUILTIN_REGISTRY_NAMESPACE` to `a-mirror`
  and does not set proto's, and the working copy of a moon run holds a
  `.prototools`
- **THEN** the run is given `a-mirror` for moon's plugins and no address
  for them, and `titon` with the address for proto's
  (`a_run_says_where_moons_and_protos_plugins_come_from`)

### Requirement: Every working copy a check or a command runs in is equipped through the setup

Before sluice runs a check or a command in a working copy, the working
copy SHALL be equipped through the setup by the runner the branch's
policy names: a combination's checkout and a session's worktree before
their checks run, and a preview's checkout and a session's worktree
before the command, though the command runs in place of the runner's
checks (147, 33, 89, 98, S72; rule core.46).

#### Scenario: A session's command on a fresh clone

- **WHEN** a repository is cloned with a `.prototools` pinning a moon
  nothing has installed, and `sluice exec main -- moon run app:test`
  runs in a worktree of it
- **THEN** the pins are installed, and `moon --version` and `moon setup`
  run, before `moon run app:test` runs and passes
  (`exec_equips_before_its_command` in
  `crates/sluice/tests/equip_tools.rs`)

#### Scenario: A preview on a fresh clone

- **WHEN** the same repository's policy names a `[preview]` command
  `moon run app:preview`, and `sluice preview main <revision> --wait`
  runs
- **THEN** the preview's checkout is equipped through `moon setup`
  before its command, and the preview is up
  (`a_preview_is_equipped_before_its_command`)

#### Scenario: A worktree sluice did not make

- **WHEN** a caller runs `sluice equip main` in a worktree of the same
  repository that sluice never ran in
- **THEN** the same four steps run in the same order, and the worktree
  is adopted no further (`equip_installs_the_pins_before_moon_runs`)

#### Scenario: A combination that runs a check

- **WHEN** a combination affects a required check
- **THEN** its checkout is set up after moon's queries and before the
  check runs (`a_run_that_runs_a_check_is_set_up` in
  `crates/sluice/tests/checks.rs`)

### Requirement: A working copy sluice only reads in is equipped up to the version check

sluice SHALL equip a working copy it only asks the runner a question in,
through `moon --version` and never through `moon setup`: a submitter's
worktree at `sluice submit` (record 0050), the affected reading's tree
(140), and a combination that affects no required check, which runs
nothing (147; rule core.46).

#### Scenario: A combination that affects nothing

- **WHEN** a combination affects no required check
- **THEN** its run passes with nothing run, and `moon setup` was not run
  in its checkout (`a_run_that_runs_nothing_is_never_set_up` in
  `crates/sluice/tests/checks.rs`)

#### Scenario: A submitter's worktree

- **WHEN** `sluice submit` reads which required checks moon keeps out of
  CI in the submitting worktree
- **THEN** the toolchain, `proto install` and `moon --version` ran
  there, and `moon setup` did not
  (`the_submitters_read_is_never_set_up`)

### Requirement: A run whose working copy could not be equipped could not start

When a step fails before a run, sluice SHALL start nothing of the run
and SHALL say why as the step's name and its words. A combination's
run SHALL then be recorded as one whose tests could not be started,
every test not run with those words, nobody blamed and nothing recorded
under any test's key (114, 147).

#### Scenario: A combination's setup fails

- **WHEN** a combination's checkout cannot be set up, `moon setup`
  exiting 1 with `error: no such toolchain`
- **THEN** the branch's log records the run with no result, each test
  not run with `could not start: moon setup: exited 1: error: no such
  toolchain`, and nobody is blamed
  (`a_run_whose_working_copy_could_not_be_equipped_could_not_start` in
  `crates/sluice/tests/checks.rs`, for the words the start fails with;
  the record of a run that could not start is `run-outcome`'s, held as
  before)

### Requirement: equip says how old this host's copy of the branch is
For a branch on a remote read with no `--at`, `sluice equip` SHALL say,
after its `equipping` line, `read <branch> at <revision> from this
host's copy: ` and the copy's words as the overview says them, with the
first line of a refusal that stands. Its document's `copy` SHALL be an
entry of the overview's `copies`, or `null` for a branch in this host's
own refs and under `--at`
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: A branch on a remote
- **WHEN** `main` is on `origin`, this host's last answered fetch of `origin` began at `2026-12-12T09:58:02Z` with `main` at `c41e8f2`, and `sluice equip main` runs
- **THEN** it prints `equipping <worktree> for main at c41e8f2`, then `read main at c41e8f2 from this host's copy: origin as fetched at 2026-12-12T09:58:02Z`, then each step; under `--json` the document's `copy` gives `origin` and that `began` (`equip_says_how_old_the_copy_is` in `crates/sluice/tests/in_process/equip.rs`)

#### Scenario: At a revision named
- **WHEN** `main` is on `origin`, and `sluice equip main --at <revision> --json` runs
- **THEN** the document's `copy` is `null`, and it prints no line of a copy without `--json` (`equip_says_how_old_the_copy_is`)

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
  `crates/sluice/tests/in_process/equip.rs`)

#### Scenario: Through sluice host

- **WHEN** a worktree holds `Cargo.toml` and `Cargo.lock`, its policy
  holds runs to `"localhost"`, and `sluice equip main` runs with a
  stand-in `cargo` on the toolchain's path
- **THEN** it prints `cargo fetch: passed` after `moon setup: passed`,
  and the stand-in was asked `cargo fetch --locked --offline` at the
  worktree's top (`sluice_equip_fetches_where_its_policy_holds_runs` in
  `crates/sluice/tests/end_to_end/commands.rs`)
