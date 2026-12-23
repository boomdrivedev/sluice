# Spec Delta

## ADDED Requirements

### Requirement: The status shows the line of waiting runs in its order

`sluice status` with no target SHALL print, after the host's line, one
line for each session's or preview's run that waits for room on the host,
first to start first: its place in the line, its worktree, or its preview
and repository, and its branch. `sluice status --json` and `sluice
overview --json` SHALL give the same runs in the same order as
`room.in_line`, each with its `repository`, `worktree` and `branch`, and
an empty list where none waits or no host process answers.

#### Scenario: Three runs of two worktrees wait

- **WHEN** the host is full, and two `sluice exec main` of worktree `/w/a`
  wait, then one of worktree `/w/b`, and `/w/a`'s first run starts
- **THEN** `sluice status` prints `waiting 1: /w/b → main` and then
  `waiting 2: /w/a → main`, and `room.in_line` gives `/w/b` and then
  `/w/a` in both documents
  (`the_status_lists_the_line_in_its_order` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: A preview waits

- **WHEN** the command of the preview `preview/0a1b2c3d4e5f` of `main` in
  the repository `/r/app/.git` waits alone for room
- **THEN** `sluice status` prints `waiting 1: preview/0a1b2c3d4e5f of
  /r/app/.git → main`
  (`a_waiting_preview_is_named_with_its_repository` in
  `crates/sluice/src/overview.rs`)

#### Scenario: Only a combination waits

- **WHEN** a combination's run waits for room and no session's or
  preview's run does
- **THEN** `sluice status` prints no `waiting 1:` line, and
  `room.in_line` is empty
  (`a_waiting_combination_is_not_in_the_line` in
  `crates/sluice/src/overview.rs`)
