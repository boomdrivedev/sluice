# Proposal

## Why

A submission can land a tree that sluice cannot run. A `.config/sluice.toml` that does not parse, a branch left with no table, or a pool's workflow that no longer takes a run lands with every check passed, and each later round of the branch is refused until a person pushes a fix past the queue. A required tag that no task carries is worse: sluice asks for no result for it, so the branch lands work untested and nothing says so.

sluice reads its settings in every round already. This change makes the same reading in each tree before the tree lands (Boom `a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check@61672927766c`, `a-gate-never-passes-on-a-check-that-nothing-gives@a785fedf622d`).

## What Changes

- sluice makes a settings check of a tree. It reads the tree's `.config/sluice.toml` and the workflows that run sluice's action by the code a round reads them with.
- A tree fails where its policy gives its own branch, or a branch that one of its tables matches, no gate that sluice reads.
- A tree fails where a gate of its policy requires a check that no task of the tree gives. The tasks are the runner's own list. A repository whose runner is one command names no checks, so only its settings are read.
- The check is made in three places: in the worktree before the work enters the queue; in each combination, on a host or in a pool, before its checks run; and in the tree of work that lands beside the queue.
- A refusal names the file, the gate, the entry and why. It blames one submission, as any failed combination does.
- One landing can take a check out of a gate together with its task: an entry that the tree's own policy drops, and that no task of its tree gives, asks for no result.
- Where a branch already names a check that nothing gives, sluice blames no submission. They wait, and `sluice status` names the gate and the entry. Work whose tree gives the task, or drops the entry, still lands and ends the wait.
- **BREAKING**: a required tag that no task carries no longer passes. A branch that names one holds its submissions until the tag has a task or leaves the gate.

No repository adds a task, a pin or a gate entry for the check, and no setting switches it off.

Out of scope:

- The family's release rules that sluice's settings check also owns: that no workflow runs a check by steps of its own, that `sluice.yml` and `sluice-pr.yml` are what `sluice init actions` writes, and that a gate trusts the signer of each of its pools. They wait on the later change `sluices-settings-check-refuses-each-family-release-rule-it-owns`, which adds them to the check this change makes.
- A pull request head's own run in a pool. It lands nothing, and the combination that carries the head is checked.
- One version of sluice on a host and in its pools. Until they match, each reads a tree as its own version does.

## Capabilities

### New Capabilities

- `settings-check`: what sluice reads of its own settings in a tree, where it makes that reading, what fails it, whom a failure blames, and what a branch does that already names a check nothing gives.

### Modified Capabilities

- `branch-gate`: a check of `require` that the combination's own policy drops, and that no task of its tree gives, asks for no result.
- `landing-beside`: work whose tree fails the settings check takes the queue.
- `moon-runner`: a submission whose required checks all run in CI is taken only where its tree passes the settings check.
- `verdict-report`: the report names the settings check that failed a submission, and each check the tree dropped with its task.

## Impact

- `crates/sluice-core`: a new settings reading beside `policy.rs`; the rounds in `step.rs` (opening a combination's runs, starting one, judging it, landing beside, holding a branch); the submit in `ops.rs`; the records of a run's end, a failed check and a branch's hold; the log's events.
- `crates/sluice-seams`: the check seam answers which entries no task gives, and whether the files a pool's launcher needs can be read.
- `crates/sluice`: the moon and check profiles, the GitHub profile's workflow reading, the pull request submits, the pool's jobs, the CodeBuild pool's record, and the words of `submit`, `wait` and `status`.
- `crates/sluice-fakes` and `crates/sluice-conformance`: a world that can lack a task, and one test file for the check.
- The records gain optional fields, which a sluice from before this change ignores.
- The site's configuration, commands, state and pools pages, and the plugin's two skills.
- No new dependency.
