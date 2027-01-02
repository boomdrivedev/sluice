# plugin-usage Specification

## Purpose
An agent in Claude Code landing its work through sluice.

## Requirements

### Requirement: An agent submits rather than merges

In a repository with a `.config/sluice.toml`, an agent asked to land its
work SHALL commit everything and submit with `sluice submit` or `wt
submit`, and SHALL NOT merge or push onto a protected branch.

#### Scenario: Asked to merge

- **WHEN** an agent in a worktree of a repository whose policy protects
  `main` is asked to merge its branch into `main`
- **THEN** it runs `sluice submit main` (or `wt submit main`) and reports
  the outcome by its exit code

### Requirement: A failure is read before it is fixed

On a failed submission, an agent SHALL read the blamed tests and their kept
logs, reproduce them alone with `sluice exec <branch> -- <command>`, fix, and submit again; on a
conflict it SHALL merge the branch in and submit again.

#### Scenario: Blamed

- **WHEN** `sluice submit` exits 1 naming `tests:t-cards` and a log path
- **THEN** the agent opens that log, runs `tests:t-cards` alone with
  `sluice exec <branch> -- <command>`, and submits again after a fix

### Requirement: An agent that writes code runs only the quick checks

The session-start note and the using-sluice skill SHALL tell an agent to run,
before it ends, only the quick checks of each project it changed, each as
`sluice exec <branch> -- <command>`: its format, its lint, its type check and
the tests of what it changed. They SHALL tell it never to run
`sluice exec <branch>` with no command after it, unless its task is to verify
a change (`a-check-runs-at-the-gates-that-require-it@6b0f8a630062`).

#### Scenario: The session-start note says so

- **WHEN** a session starts in a repository with a `.config/sluice.toml`, in a
  worktree a submitter claimed or in any other
- **THEN** the note tells the agent to run the quick checks of each project it
  changed, and never `sluice exec <branch>` with no command after it unless its
  task is to verify a change

### Requirement: The merge queue runs every check, and a formatter runs by itself

The session-start note and the using-sluice skill SHALL say that the merge
queue runs every check that the merge requires, and that a formatter, which
builds and tests nothing, runs by itself with no `sluice exec`
(`a-check-runs-at-the-gates-that-require-it`).

#### Scenario: An agent formats its work

- **WHEN** an agent that read the skill formats the files that it changed
- **THEN** it runs the formatter by itself, and its other checks through
  `sluice exec <branch> -- <command>`

### Requirement: An agent with a capped tool call waits with sluice wait

An agent whose tool calls cannot outlast a verdict SHALL submit with
`--no-wait --json` and then run `sluice wait <n> --timeout 9m --json`
again for as long as it exits 5, reading the outcome from the record's
`state` and the exit. It SHALL NOT read the outcome by searching
`sluice status`'s listing, which a decided submission leaves.

#### Scenario: A long gate

- **WHEN** an agent with ten-minute tool calls submits to a branch
  whose gate takes forty minutes
- **THEN** it runs `sluice submit main --no-wait --json`, then
  `sluice wait <id> --timeout 9m --json` until it exits other than 5,
  and reports the record's `state`

### Requirement: Under worktrunk an agent with a capped tool call waits with wt submit

Under worktrunk, an agent whose tool calls cannot outlast a verdict
SHALL instead run `wt submit <branch> --timeout 9m --json`, which
submits and then waits, and run it again for as long as it exits 5;
that removes its worktree once it lands, and it SHALL NOT remove a
landed worktree by hand.

#### Scenario: A long gate under worktrunk

- **WHEN** an agent with ten-minute tool calls, in a worktree worktrunk
  made, submits to a branch whose gate takes forty minutes
- **THEN** it runs `wt submit main --timeout 9m --json` until it exits
  other than 5, reports the record's `state`, and runs no `wt remove`

#### Scenario: The session-start note says so

- **WHEN** a session starts in a repository with a `.config/sluice.toml`
- **THEN** the note sluice's plugin adds tells an agent under worktrunk
  to submit and wait with `wt submit <branch> --timeout 9m --json` in
  the background, again while it exits 5, and never to remove a landed
  worktree by hand

### Requirement: An agent started in a worktree submits its own work

When Claude starts a background agent to work in a worktree of a
repository with a `.config/sluice.toml`, the prompt it gives that agent
SHALL tell it to commit its work and submit it through sluice from that
worktree when it is done, and to report the outcome.

#### Scenario: Two spikes in two worktrees

- **WHEN** a session in the main checkout is asked to build two spikes, each in its own worktree off `dev/ai-spike`, with background agents
- **THEN** the prompt for each agent tells it to submit with `sluice submit dev/ai-spike` from its worktree when its work is done and to report the outcome

### Requirement: Work whose agent has ended is submitted by an agent

When work is committed in a worktree whose agent has ended, Claude SHALL
start an agent in that worktree to submit it through sluice. It SHALL
NOT ask the user to run `sluice submit`, in that worktree or any other.

#### Scenario: The background agents have ended

- **WHEN** two background agents have committed their work in their worktrees and ended, and the user asks to land it on `dev/ai-spike`
- **THEN** Claude starts an agent in each worktree that runs `sluice submit dev/ai-spike` there and reports the outcome, and tells the user nothing to run

### Requirement: An agent confirms each outcome once it has acted on it

The note sluice's plugin adds when a session starts, and the
using-sluice skill, SHALL tell an agent that `sluice inbox` hands over
each outcome of its submissions still owed, that it confirms each with
`sluice confirm <key>` once it has acted on it, and that an outcome it
has not confirmed is handed over again by its next `sluice inbox` (51;
record 0102).

#### Scenario: The session-start note says so

- **WHEN** a session starts in a repository with a `.config/sluice.toml`
- **THEN** the note tells the agent to run `sluice inbox` once in its
  worktree, and to run `sluice confirm <key>` for each outcome once it
  has acted on it
