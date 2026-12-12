## ADDED Requirements

### Requirement: exec, equip and a release read a branch on a remote as this host last fetched it
`sluice exec`, `sluice equip` without `--at`, `sluice exec --release`
and `sluice release` SHALL read a branch on a remote at its revision as
this host last fetched it, and read the policy, the gate and the release
command at that revision. None of them SHALL ask the remote, so none
fetches
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
`a-branchs-gate-is-read-from-its-current-revision@69972742d595`).

#### Scenario: The remote moved on since this host last fetched it
- **WHEN** `main` is on `origin`, this host last fetched it at `R1`, whose policy names toolchain `a` and requires `#gate`, and `origin`'s `main` is now at `R2`, whose policy names toolchain `b` and requires `#full`
- **THEN** `sluice exec main` runs the checks `R1`'s policy requires, `#gate`, `sluice equip main` asks for toolchain `a` and names `R1`, and neither fetches anything (`exec_reads_the_branch_and_its_gate_as_last_fetched` in `crates/sluice/tests/exec.rs`; `equip_reads_the_branchs_policy_as_last_fetched` in `crates/sluice/tests/equip.rs`)

#### Scenario: A release reads the release command as last fetched
- **WHEN** `main` is on `origin`, this host last fetched it at `R1`, whose release command is `sh one.sh`, `origin`'s `main` is now at `R2`, whose release command is `sh two.sh`, and `sluice exec main --release` runs, then `sluice release` in a worktree sluice holds nothing for
- **THEN** each release runs `sh one.sh`, and nothing is fetched (`a_release_reads_the_release_command_as_last_fetched` in `crates/sluice/tests/cli.rs`)

### Requirement: A branch this host never fetched is refused by exec and equip
Where a branch's policy puts it on a remote and this host has fetched
no such branch from that remote, `sluice exec` and `sluice equip`
without `--at` SHALL refuse it, run nothing and exit 2, saying that
this host's copy of the remote holds no such branch, with the copy's
age as the overview says it. They SHALL fetch nothing to tell
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: A bolt another host made
- **WHEN** `main`'s policy puts `bolt/*` on `origin`, another host pushed `bolt/x` to `origin`, this host last fetched `origin` before that, and `sluice exec bolt/x` runs
- **THEN** it says `refused: this host's copy of origin holds no bolt/x: origin as fetched at <began>`, runs nothing, fetches nothing and exits 2, and `sluice equip bolt/x` says the same and exits 2 (`exec_refuses_a_branch_this_host_never_fetched` in `crates/sluice/tests/exec.rs`; `equip_refuses_a_branch_this_host_never_fetched` in `crates/sluice/tests/equip.rs`)

## MODIFIED Requirements

### Requirement: A branch missing on its remote is refused, naming how to make it
A submission or a forecast on a branch whose policy names a `remote` the
remote has no such branch for SHALL be refused with a message saying the
branch is not on that remote and naming the `sluice branch create` that
makes it. A session run asks no remote, so it SHALL refuse such a branch
as one this host never fetched.

#### Scenario: A bolt not yet made
- **WHEN** `bolt/x`'s policy says `remote = "origin"` and origin has no `bolt/x`
- **THEN** `sluice submit bolt/x` is refused with `bolt/x is not on origin; make it with sluice branch create bolt/x --from main`
