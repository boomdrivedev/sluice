## ADDED Requirements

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
- **THEN** it prints `equipping <worktree> for main at c41e8f2`, then `read main at c41e8f2 from this host's copy: origin as fetched at 2026-12-12T09:58:02Z`, then each step; under `--json` the document's `copy` gives `origin` and that `began` (`equip_says_how_old_the_copy_is` in `crates/sluice/tests/equip.rs`)

#### Scenario: At a revision named
- **WHEN** `main` is on `origin`, and `sluice equip main --at <revision> --json` runs
- **THEN** the document's `copy` is `null`, and it prints no line of a copy without `--json` (`equip_says_how_old_the_copy_is`)

## MODIFIED Requirements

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
  `crates/sluice/tests/equip.rs`)

#### Scenario: At a revision whose policy manages no branch

- **WHEN** a revision's policy names a toolchain and no `[branches]`
  table, and `sluice equip main --at <revision>` runs
- **THEN** that toolchain is the one asked for, and the command exits 0
  (`equip_at_a_revision_equips_whatever_its_branches_name` in
  `crates/sluice/tests/equip.rs`)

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
  (`every_step_passed_exits_0` in `crates/sluice/tests/equip.rs`)

#### Scenario: Printed for a person

- **WHEN** `sluice equip main` runs without `--json` and `moon setup`
  fails
- **THEN** it prints `equipping <worktree> for main at <revision>`, a
  `<step>: passed` line for each step that passed, `moon setup: failed`,
  and the step's words indented beneath it
  (`a_failed_step_is_printed_with_its_words`)
