# Proposal

## Why

sluice host now fetches a repository only when an act needs the remote's
state, so a copy that no act fetched grows old. A person who reads the
copies with no network wants them fresh, and an agent learns that its
branch no longer merges with its base only at its submit's fetch. The
accepted decision
`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 5, gives each host two settings for these, both off unless the host
sets them. Item 1 has the host's settings of sluice name the clone root,
the same root as flume host's `[host] clones`. sluice reads neither
setting yet, and its module writes neither.

## What Changes

- The host's settings name the clone root, `[clones] root`: an absolute
  path or one under `~/`, as flume host's `[host] clones` takes it.
- `[clones] refresh = true` turns on the refresh of the copies. sluice
  host then fetches each clone under the root, `<root>/<owner>/<name>/<name>.git`,
  one time in each interval, `[clones] refresh_interval`, 5 minutes
  where unset. The fetches of the clones are spread across the
  interval, so they do not start together. A clone that an act fetched
  within the interval is not fetched again. Each fetch is the one an
  act's ask makes, through the repository's one fetcher, so the floor,
  the wait after a refusal and the age of the copy hold for it. A
  refresh with no root is refused.
- `[conflicts] early_check = true` turns on the early check for
  conflicts. sluice host then fetches, one time in each interval,
  `[conflicts] early_check_interval`, 5 minutes where unset, the base of
  each worktree it holds whose head has a commit the base lacks. It
  merges the head onto the base as fetched, and tells each worktree
  whose head no longer merges: `sluice status --json`'s `worktrees[]`
  and `sluice overview --json`'s `sessions[]` give the worktree's
  `base_check`, and `sluice status` says it on the worktree's line. The
  check writes no ref, no commit and no record of a branch.
- An interval is a duration of one minute or more. Each setting is off
  unless the host sets it, and a change of it is taken up between
  passes, as every setting of the host is.
- The refresh of the copies and the check run while sluice host runs. A host that
  turns either on keeps `sluice daemon` running under its service
  manager, as `the-service-manager-starts-each-resident@9df5246047d7`
  has each resident run.
- sluice's module for nix-darwin and NixOS declares `clones` and
  `conflicts` with their keys, and writes them into the host's file.
- The count of the calls to a remote (`cli:count`) runs the tests of the
  refresh of the copies and the check, beside those of `sluice refresh`.

## Capabilities

### New Capabilities

- `copy-refresh`: the clone root as the host's settings name it, and the
  refresh of the copies under it that the host turns on.
- `conflict-check`: the early check for conflicts that the host turns
  on, which worktrees it checks, and how it tells each one that no
  longer merges with its base.

### Modified Capabilities

- `host-settings-module`: the module declares `clones` and `conflicts`,
  their file holds them, and sluice reads them as written.
- `reader-tick`: "sluice host asks a remote only for an act" names the
  refresh of the copies and the early check as the only asks of a remote
  on a schedule, each only where the host turns it on, beside the acts,
  a refresh among them; and the count of calls under load takes their
  tests.

## Out of scope

- Herdr's pane token and flume's status showing a worktree's
  `base_check`: each reads the listings this change gives, in a later
  change of the plugin and of flume.
- The base of a place that has not run `sluice exec` in its worktree:
  sluice knows a worktree's base from the worktree it holds. A claim
  that names the place's base waits on a new version of the claim's
  event in sluice's store and a change of flume's claim.
- The pack and the prune of each clone under the root, which item 1
  gives sluice host: no change carries it yet.
- The fence of the modules that run git's remote calls: change
  `sluices-gate-fences-its-git-remote-calls`. Each fetch of the refresh
  of the copies is the fetcher's, in the module that already makes an
  act's fetch.
- The floor as a setting of the host: no change carries it yet.
- `sluice exec` saying a worktree's `base_check` at its start: change
  `sluice-exec-and-equip-read-the-branch-from-the-copy` reworks exec's
  opening, and a later change may add it there.

## Impact

- `crates/sluice/src/instance.rs`: `[clones]` and `[conflicts]` read,
  with their refusals.
- `crates/sluice/src/host_process/clones.rs`, `conflicts.rs`: the timers
  of the refresh of the copies and of the check. `host_process/refresh.rs`,
  which answers `sluice refresh`, stays as it is.
- `crates/sluice/src/profiles/fetches.rs`, `pushed_refs.rs`: a fetch of
  a clone under the root that sluice serves no branch of.
- `crates/sluice-seams/src/lib.rs`, `crates/sluice/src/profiles/places.rs`,
  `local_refs.rs`, `crates/sluice-fakes/src/lib.rs`: a merge with no
  commit, and a held worktree's `base_check`.
- `crates/sluice/src/lib.rs`, `overview.rs`: the listings and the status
  line.
- `nix/modules/options.nix`, `nix/tests/file.nix`,
  `nix/tests/files/every.toml`: the module's options and its file.
- `crates/sluice/moon.yml`: the count's filter.
- `site/src/content/docs/reference/configuration.md`,
  `reference/commands.md`: the settings and the listings.
