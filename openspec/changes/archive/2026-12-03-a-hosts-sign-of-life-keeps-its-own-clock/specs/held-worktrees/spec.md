## MODIFIED Requirements

### Requirement: A removed worktree is released by the next run or round

When an agent's worktree that sluice holds no longer exists, the next
`sluice exec` on the host, the next round of `sluice step` and the next
pass of `sluice host` SHALL release it as `sluice release` does, under
the policy read from the branch's current revision (session-runs-1
clauses 95, 97).

#### Scenario: The next exec releases it

- **WHEN** an agent ran `sluice exec` in worktree A, A is removed with
  nothing released, and another agent runs `sluice exec` in worktree B
- **THEN** the release command ran with A's ports, A's runs ended, its
  ports are free for the next worktree, and B's run goes on

#### Scenario: The next round releases it

- **WHEN** a worktree that ran `sluice exec` is removed with nothing
  released, and `sluice step` or `sluice run` runs a round
- **THEN** the step's round or the pass releases it, says so first, and
  a later round finds nothing more to release

## ADDED Requirements

### Requirement: sluice host releases a removed worktree apart from its rounds

`sluice host` SHALL release a removed worktree apart from its rounds,
in a release that a pass begins where none is under way, so a long
release holds no round. A round of its pass SHALL release none of it.
The first pass after that release ends SHALL say what it released
before anything else. Where `sluice host` passes only when asked, each
pass SHALL release first itself.

#### Scenario: A round of a pass leaves it to the release

- **WHEN** a worktree that ran `sluice exec` is removed with nothing
  released, and a round of `sluice host`'s pass runs
- **THEN** the round releases nothing of it, and the release apart from
  the round frees it once
  (`a_round_that_releases_apart_leaves_a_gone_place_to_the_release` in
  `crates/sluice-core/src/session.rs`)

#### Scenario: A long release holds no pass

- **WHEN** `sluice host` holds a repository with work in play, and the
  release apart from its passes waits
- **THEN** its passes go on at their tick, none begins a second release
  while the first is under way, and the pass after the first ends
  begins the next
  (`a_release_apart_from_the_passes_holds_none_of_them` in
  `crates/sluice/src/host_process/tasks.rs`)
