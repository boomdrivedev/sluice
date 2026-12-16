# Proposal

## Why

The person ruled on 2026-12-14 that the point of the early check for
conflicts is to warn the agent while its work is small. The accepted
`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
item 5, now has the check on unless the host turns it off. sluice host
gives each place's finding on its socket: whether the place's head still
merges with its branch, and where it does not, the contested files and
the branch's commits that contest them. The check passes over a worktree
whose head is the head of a branch that follows a base, since sluice's
take checks that branch
(`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
flume tells the place's agent from that finding
(`flume-tells-a-places-agent-when-its-branch-no-longer-merges@56046bc3a122`).

On the bolt, the check is off unless the host sets it. Its finding names
the contested files alone, and it checks a bolt's base place, which the
take into that bolt already checks.

## What Changes

- **BREAKING** for a host whose settings leave `[conflicts] early_check`
  unset: the early check is on there. `early_check = false` turns it
  off. The interval, `[conflicts] early_check_interval`, stays 5 minutes
  where unset and a minute at least. While the check is on, sluice host
  asks the remote of each branch a held worktree with work is checked
  against one time in each interval, as it does now where the host turns
  the check on.
- The finding names the branch's commits that contest the files: each
  commit of the branch's revision that the head lacks and that changes a
  contested file, newest first, with its revision and subject. It names
  10 at most, and how many more there are. `base_check` gains `commits`
  and `more_commits`, and `sluice status` names the commits' short forms
  on the worktree's line.
- sluice host gives each place's finding on its socket. Each held
  worktree's `base_check` is in `sessions[]` of the overview that a
  subscription to the repository is sent, and of the answer to the
  socket's `overview` ask. A finding that changes sends each
  subscription to the repository a new overview. flume reads the finding
  there.
- The check passes over a worktree whose head is the revision of a
  branch that follows a base, as the host's copy holds that revision. The
  worktree gets no finding, and a kept finding goes at the next interval.
  sluice host asks no remote for that worktree.
- sluice's module for nix-darwin and NixOS says that the check is on
  where `early_check` is unset. The site's configuration and commands
  pages say the check's default, the pass-over and the commits.
- A new version of `a-host-fetches-only-for-an-act-even-under-load` is
  proposed to Boom: it names the early check's asks beside those of the
  refresh of the copies. The finding's list of commits is proposed as a
  claim of its own.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `conflict-check`: the check is on unless the host turns it off. The
  finding names the branch's commits that contest the files. The socket
  gives each place's finding. The check passes over a worktree at a
  following branch's head.
- `reader-tick`: the early check asks a remote on its timer unless the
  host turns it off. The count of the calls to a remote takes the
  check's new tests.
- `host-settings-module`: the description of `settings.conflicts.early_check`
  says the check is on where the key is unset.

## Out of scope

- flume reading the finding and telling the place's agent once, at its
  next wait. That is flume's change under
  `flume-tells-a-places-agent-when-its-branch-no-longer-merges`, which
  reads `sessions[]` from the overview its subscription is sent.
- Herdr's pane token and the board showing a worktree's `base_check`.
  Each waits on a later change of its plugin.
- A place that has not run `sluice exec <base>` in its worktree. sluice
  knows a worktree's branch only from the worktree it holds. A place's
  base that flume names waits on a new version of the claim's event in
  sluice's store and a change of flume's claim, as the change
  `sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on`
  left it.
- `sluice exec` saying a worktree's `base_check` at its start. It waits
  on a later change of exec's opening. No change carries it yet.
- The floor as a setting of the host. No change carries it yet.

## Impact

- `crates/sluice/src/instance.rs`: `[conflicts] early_check` is on where
  unset, and off only where `false`.
- `crates/sluice/src/host_process/conflicts.rs`: the pass-over of a
  worktree at a following branch's head, the commits of each finding,
  and the check's new tests.
- `crates/sluice-seams/src/lib.rs`: `BaseCheck` gains `commits` and
  `more_commits`, and `Branch` gains `contesting`.
- `crates/sluice/src/profiles/local_refs.rs`, each branch seam that
  wraps another (`branches.rs`, `pushed_refs.rs`, `github/pulls.rs`),
  `crates/sluice-fakes/src/lib.rs`, and the submit's stand-in in
  `crates/sluice-core/src/ops.rs`: `Branch::contesting`.
- `crates/sluice/src/lib.rs`: the status line names the commits.
- `crates/sluice/moon.yml`: the count's filter takes the new tests.
- `nix/modules/options.nix` and `nix/tests/file.nix`: the default of
  `settings.conflicts.early_check`.
- `site/src/content/docs/reference/configuration.md` and
  `reference/commands.md`: the default, the pass-over and the commits.
- Boom: a new version of
  `a-host-fetches-only-for-an-act-even-under-load`, and one new claim.
