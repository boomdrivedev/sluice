# Spec Delta

## MODIFIED Requirements

### Requirement: The board reads the queue only through its watch

The board SHALL read the overview only through `sluice overview --json
--watch --stdin`, one at a time, from the session's start for the
session's life, and SHALL start the watch again whenever it ends or can't
be started, but for a watch whose last line said the repository has no
sluice. It SHALL never run `sluice
overview --json`, at the session's start, on `/sluice` or on a timer: the
first overview a watch prints is the board's first queue.

#### Scenario: The first queue comes from the watch

- **WHEN** the session starts and its watch prints `main` with #3 queued
- **THEN** the band shows `main`'s line with #3 waiting, and no
  `sluice overview --json` has run

#### Scenario: The watch ends

- **WHEN** the session's watch prints `main` with #13 queued and ends,
  and the next watch prints `main` with #13 landed
- **THEN** the board starts a second `sluice overview --json --watch
  --stdin`, the session is told #13 landed on `main`, and no `sluice
  overview --json` runs

#### Scenario: One watch at a time

- **WHEN** the board's watch is open and the user runs `/sluice` twice
- **THEN** one `sluice overview --json --watch --stdin` is running, and
  no other is started until it ends

## ADDED Requirements

### Requirement: The board follows its worktree on its watch

The board SHALL start its watch with the input `add <folder>` and `worktree <folder>`, for the session's folder, and keep the worktree's line that the watch prints. (`one-subscription-per-plugin@57eb4dfbd366`)

#### Scenario: The watch's input

- **WHEN** a session starts in `/w/a`
- **THEN** its watch is `sluice overview --json --watch --stdin`, given `add /w/a` and `worktree /w/a` as its input

### Requirement: The board runs no git

The board SHALL take the session's worktree top, its head, its commits ahead of each branch and its remotes' addresses from the worktree's line on its watch. Its forecast's head and count SHALL come from that line. It SHALL start no git. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A commit forecasts again

- **WHEN** the worktree's line comes with a new head, 3 commits ahead of `main`, and no submission of the session's waits
- **THEN** one `sluice submit main --check --json` runs, and no git runs

#### Scenario: A session with no git

- **WHEN** a session starts in a worktree of a repository with sluice's records, with a `git` on the session's `PATH` that records each call, and the worktree commits twice
- **THEN** the band shows the queue, the session's remote links point at `origin`'s pull requests, and no git call is recorded

### Requirement: The board reads a log's last lines itself

When the user opens a failed check, the board SHALL read the last 20 lines of each log in its own process, and start no `tail`. A log over 4 MiB SHALL show its path and that it is too large to show.

#### Scenario: An opened failure

- **WHEN** the user opens a blamed row whose failed check's log holds 30 lines
- **THEN** the pane shows the log's last 20 lines, and no `tail` is started
