# standing-executor Specification

## Purpose
Makes a host the operator runs, a box kept warm with its caches, take
runs for the branches that trust its signer: `sluice run` watches the
drive's store and claims runs of its systems before any pool is
started (88, 107).

## Requirements

### Requirement: A host names itself an executor in its own config
A host's config SHALL say which systems it runs under `[runs]`, as
`systems`, and sign as its `[signing]` signer. A host with no `systems`
SHALL run the one system it is. The repository's policy SHALL never name
a host; only a signer and the claims it may make.

#### Scenario: A box for one system
- **WHEN** a Linux x86-64 host's config has `[signing] signer = "box"` and no `systems`
- **THEN** `sluice run` on it claims only runs needing `linux-x64`, or no system

#### Scenario: A system the host is not
- **WHEN** a Linux host's config has `systems = ["macos-arm64"]`
- **THEN** `sluice run` refuses to start and names `macos-arm64`

### Requirement: The host process claims runs its signer counts for

sluice's host process on a host with `[signing]` SHALL watch the records
of every branch with a remote in the repositories it holds, and claim
open runs of its systems on branches whose gate trusts its signer, up to
the host's bound, while it runs (135). It SHALL claim no run that its
signer's results could not satisfy.

#### Scenario: A session host and main

- **WHEN** a host signs as `sessions` and `main` trusts only `box` and
  `forge`
- **THEN** the host process on that host claims no run of `main`, and
  claims runs of a bolt whose `trust` lists `sessions`

#### Scenario: A confined gate and an unconfined signer

- **WHEN** `main` has `confined = true`, trusts `box`, and `box` has
  `confined = false`
- **THEN** the box's host process claims no run of `main`

### Requirement: An executor wakes on new work
A standing host SHALL notice new open runs within its sign-of-life bound
of their being written, without being told, and sooner when woken.

#### Scenario: A new combination
- **WHEN** a combination is opened on `main` and the box has room
- **THEN** the box claims its run within the sign-of-life bound

### Requirement: An executor's results are its own

A standing host SHALL sign its own results and record them in the
branch's records, and report them under its claim. No other host or job
SHALL record results for it.

#### Scenario: The box records a pass

- **WHEN** the box finishes a run of `main`
- **THEN** its results are in `main`'s records, signed by the box's key,
  and the claim reads reported

### Requirement: The overview shows hosts and their room

`sluice overview` SHALL show, for a repository with signers and a
remote, each host's signer, systems, runs held, and the cores and memory
its runs hold of its allocation, by its last sign of life, and mark a
host whose sign of life has lapsed. Where a host's runs hold no memory,
its line SHALL say memory is not declared. `--json` SHALL give each
host's `allocation` and `holds`, each `{cores, memory}`, memory in
bytes.

#### Scenario: A host gone quiet

- **WHEN** host A has not been connected for the bound
- **THEN** `sluice overview` marks host A lapsed and shows none of its
  room as free

#### Scenario: A host's cores and memory

- **WHEN** the box's last sign of life gives an allocation of twelve
  cores and 48 GiB, and one run holding eight cores and 12 GiB
- **THEN** `sluice overview` shows the box with one run held and eight
  of twelve cores and 12G of 48G held, and `--json` gives its
  `allocation` and `holds`

#### Scenario: A host whose runs declare no memory

- **WHEN** the box's last sign of life gives an allocation of twelve
  cores and 48 GiB, and one run holding four cores and no memory
- **THEN** `sluice overview` shows the box with `4 of 12 cores held,
  memory not declared`, and no `0B of 48G`
  (`overview_says_a_hosts_memory_is_not_declared` in
  `crates/sluice/tests/in_process/cli.rs`)
