# Spec Delta

## MODIFIED Requirements

### Requirement: Nothing is forked while nothing changes

Between a document's change, a worktree's line, a herdr event and a
popup's asking, the watcher SHALL start no process but the sleep that
times its tick, and, on a server that shows the plugin's tokens, once a
minute the herdr calls that read the server's panes and set its tokens
again. Its tick SHALL test no worktree's head.

#### Scenario: Idle, no token shown

- **WHEN** the watcher serves a server whose panes show no token of the
  plugin's, and for five ticks no document, worktree's line, herdr event
  or popup comes
- **THEN** in those ticks it runs no `herdr`, `sluice`, `git` or `jq`

#### Scenario: A token shown

- **WHEN** a pane shows `3 ahead · clean` and nothing changes for three
  minutes
- **THEN** herdr is asked for that server's panes and the token is set
  again about once a minute, never at every tick, and the token never
  lapses

#### Scenario: A change wakes it

- **WHEN** a source prints a document in which `#95`, from a pane's
  worktree, starts testing
- **THEN** within a second the pane's token says `#95 testing`, without
  waiting for a tick

## ADDED Requirements

### Requirement: The watcher follows each pane's worktree on its subscription

The watcher SHALL write `worktree <folder>` on its source's input for each folder that a pane of a server it serves is in, and `remove <folder>` once no pane is in it. It SHALL take each folder's repository, worktree top and head from the worktree's line, and SHALL start no git. (`reads-go-through-the-resident@69134e5825d7`, `one-subscription-per-plugin@57eb4dfbd366`)

#### Scenario: A new pane with no git

- **WHEN** a pane is created in a worktree of a repository with sluice's records, with a `git` on the watcher's `PATH` that records each call
- **THEN** within a second of the worktree's line the pane's token is about that repository, the source's input got one `worktree <folder>` line, and no git call is recorded

#### Scenario: The last pane in a folder closes

- **WHEN** the only pane in a folder closes
- **THEN** the source's input gets `remove <folder>` for it
