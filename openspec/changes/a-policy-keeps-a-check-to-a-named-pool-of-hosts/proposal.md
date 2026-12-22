# Proposal

## Why

A policy can keep a check off the branch's hosts, but it cannot keep a
check to some of them. deneb, where agents work, and a Mac Studio set
aside for checks are both `macos-arm64` hosts, and any trusted one with
room takes a run. The accepted decision
`a-policy-lists-where-a-check-may-run@840893b4924b` lets a policy name a
pool of hosts and keep a check to it, and names the table `[runs_on]`,
since `[place]` says one thing in sluice and another in Flume.

## What Changes

- A policy may name a pool of hosts, `[pools.<name>]` with `hosts = {}`
  and a `signer`: its machines are the hosts that sign as that signer,
  an `ssh` signer. They run sluice and claim runs themselves, so sluice
  starts no job for the pool.
- A check kept to a pool of hosts runs on that pool's machines alone. No
  other host claims it, the host that leads the branch among them, and
  the lead counts no other host's room for it. It waits for a machine of
  the pool, up to the branch's `timeout`.
- The gate counts a pass of a check only from a signer that the check's
  `[runs_on]` admits, at a run's end, for a replay and at the landing.
- `sluice exec` holds a check kept to a pool of hosts on that pool's
  machines, and leaves it out on every other host, saying where it runs.
- The table that says where each check runs is named `[runs_on]`. A
  policy that writes `[place]` reads as if it wrote `[runs_on]`, with a
  warning, so the eleven repositories whose mains hold `[place]` keep
  merging on a host that runs this sluice. A policy that writes both is
  refused.
- `sluice pool check` names a pool of hosts with the signer of its
  machines.

A check that names no pool, and a policy with no pool of hosts, run as
they do today.

Out of scope:

- The account's ledger vouching for a pool's machines. A pool's signer
  lists each machine's key in the policy. It waits on the later change
  that builds `the-accounts-ledger-vouches-for-each-machine-of-a-pool`.
- A provider's machines, and a pool that grows or shrinks. `hosts` takes
  no key until the change that builds them.
- Renaming the table in any of the eleven policies, this repository's
  `.config/sluice.toml` among them. A sluice older than this one refuses
  `[runs_on]`, so each policy takes the new name in a chore of its own
  once every host that reads it, and any fix build its pool's jobs
  install, runs a release that holds this change.
- Removing the CodeBuild pool, which
  `codebuild-runs-the-github-pools-jobs@5b87dd8c7241` asks and its own
  change does.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `check-places`: the table is `[runs_on]`, and `[place]` reads as it; a
  list may name a pool of hosts; a host claims, and a worktree's run
  holds, only the checks that may run on that host; the gate counts a
  pass only from a signer that the check's places admit.
- `run-claims`: `[pools]` takes a pool of hosts, which signs as an `ssh`
  signer and starts no job; the lead counts only the hosts where a run's
  checks may run.
- `exec-checks`: `sluice exec` leaves out the checks that may not run on
  its own host.
- `check-systems`: a combination's runs are divided by `[runs_on]`.
- `run-signing`: a replay whose key passed only under a signer that the
  check's places do not admit says so.
- `codebuild-pool`: `sluice pool check` names a pool of hosts.

## Impact

- `crates/sluice-core`: `policy.rs` (the table, the pool of hosts, who a
  place admits), `step.rs` (claims, the lead's choice, the landing's
  reading), `verdict.rs` (what counts), `session.rs` (a worktree's run)
  and `ops.rs` (the pool a submit wakes).
- `crates/sluice`: `pool.rs`, and the words of `exec.rs`.
- No record, sign of life or event changes shape: a host's sign of life
  already names its signer.
- Site: `reference/configuration.md`, `reference/commands.md`,
  `reference/state.md`, `guides/pools.md`,
  `guides/executors-and-systems.md`. Plugin: the `setting-up-sluice` and
  `using-sluice` skills.
