# Verify: sluice-host-counts-a-worktrees-lead-only-when-its-head-or-base-moves

Verified at `bd50eb375` on
`change/sluice-host-counts-a-worktrees-lead-only-when-its-head-or-base-moves`,
cut from `bolt/sluices-overview-counts-a-lead-once`.

## Outcome

The work holds. The checks pass, every task is done, the change is
valid under `--strict`, and each requirement and scenario of its spec is
met by the work and proved by a test.

## Checks

`sluice exec bolt/sluices-overview-counts-a-lead-once`, run once with no
command: **passed, 4 tasks**, the gate's checks for what the head touched:

| Task | Outcome |
|---|---|
| `nix:typecheck` | passed |
| `root:format` | passed |
| `root:lint` | passed |
| `cli:count` | passed, 7 tests run, 7 passed |

sluice recorded the 4 results under their keys for `bd50eb3`.

The proofs the tasks name for themselves, run directly as narrow calls:

- `cargo test -p sluice --lib -- a_line_walks_only_when_its_head_or_a_branchs_revision_moves a_read_error_ends_no_follow`:
  2 passed (tasks 1.1 and 2.1).
- `vale site/src/content/docs/reference/commands.md`: 0 errors,
  0 warnings, 44 suggestions, all on lines the change did not touch (task 2.4).
- `boom show a-subscription-follows-a-worktrees-head-branch-commits-ahead-and-remotes`:
  lists version `ecc7284ef356`, proposed, which amends the accepted
  `bca3b209c31e`. Its provenance is this change's design, decision 3, and
  `a-read-of-sluices-overview-walks-no-history@c1635c88b06c`. Its Outcome
  names `behind` beside `ahead` (task 3.1).

The end-to-end proofs of tasks 2.2 and 2.3 run through `sluice exec`
with a command. This stage runs `sluice exec` once only, so they were
not run again here. The verification of 2.2 and 2.3 is by a read of
their assertions, below.

## OpenSpec

- `openspec instructions apply --change sluice-host-counts-a-worktrees-lead-only-when-its-head-or-base-moves --json`:
  6 of 6 tasks complete, state `all_done`.
- `openspec validate sluice-host-counts-a-worktrees-lead-only-when-its-head-or-base-moves --strict`:
  `Change 'sluice-host-counts-a-worktrees-lead-only-when-its-head-or-base-moves' is valid`.

## Requirements and scenarios

### Modified: A subscription follows a worktree

- The line has `behind`: `WorktreeLine::behind` in
  `crates/sluice/src/host_process/protocol.rs`, a map from branch to count
  read with `#[serde(default)]`. A line of an older `sluice host`
  continues to read.
- **A worktree followed**: `a_followed_worktree_gets_its_line` in
  `crates/sluice/tests/end_to_end/resident.rs` asserts `behind` of
  `main` is 0 beside `ahead`. Its fixture is one commit ahead of `main`
  where the scenario says two. That difference is in the spec and the test
  on the bolt already, and this change did not cause it.
- **A commit in the worktree**: `a_followed_worktree_gets_each_change_once`
  asserts the commit's line gives `ahead` 2 and `behind` 0. The landing's
  line gives `behind` as `git rev-list --count <head>..main`.
- **The folder's documents added after its worktree**, **A folder in no
  repository**: this change does not touch them.

### Added: A worktree's counts are walked only when its head or a branch's revision moves

`line` in `crates/sluice/src/host_process/worktrees.rs` keeps each
pair's `Lead` (the head's id and the branch's revision) in the follow's
`Counts`. It walks with `lead` only for a pair the set does not hold.
After a read that used a pair, it keeps only the pairs it used. A read
that used none leaves the set as it was. A revision this host lacks gives
no count, and `line` does not keep it. `reader` makes one set for each
follow. It takes the set out for each read and puts it back after the
read. A failure before the count leaves the set as it was.
`git_read::seen` reads the head with `Head::id`, unpeeled, so a read
opens no object.

- **Nothing moved**: `a_line_walks_only_when_its_head_or_a_branchs_revision_moves`
  moves the repository's `objects` folder away and reads again. The line
  is equal to the first. An equal line is not sent, as before.
- **The head moves**: the same test commits once and reads `ahead` 3,
  `behind` 0, with the new head.
- **A branch's revision moves**: the same test gives `main` a commit
  the head does not hold, and reads the same head and `ahead` 3 with
  `behind` 1.
- **A document that lists no branch between two that do**: the same
  test, with the objects still away, reads with no branch, then with
  `main` at its old revision. It gets `ahead` 2 and `behind` 0 with no
  failure.
- **A follow that starts**: `a_followed_worktree_gets_its_line` gets
  `ahead` and `behind` on a follow's first read.

## Findings

None that block the archive.
