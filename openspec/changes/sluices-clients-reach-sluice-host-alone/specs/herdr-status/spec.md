# Spec Delta

## ADDED Requirements

### Requirement: The segment starts no program

The segment SHALL read its line from the plugin's state with the shell's built-ins alone: the repository of its folder from the folders the watcher keeps, and that repository's line, which the watcher writes from the subscription. It SHALL start no git, `jq` or other program. A folder whose repository the watcher has not read SHALL print nothing. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A segment run

- **WHEN** the watcher holds a queue for the focused pane's repository, and herdr runs the segment in the pane's folder
- **THEN** the segment prints the queue's line, and its shell starts no program

#### Scenario: A folder the watcher has not read

- **WHEN** herdr runs the segment in a folder in which no pane was read
- **THEN** the segment prints nothing, and starts no program

### Requirement: The watcher writes each repository's segment line

The watcher SHALL write each repository's segment line when a document of the repository changes, and again at each tick while the line shows a combination's time under test, so the time moves within a tick. It SHALL write the line in the words of the tab-bar segment.

#### Scenario: A combination under test

- **WHEN** `main + #12` has been under test for 130 s of 900 s, and a tick passes with no new document
- **THEN** the segment's line gives a time no more than one tick past 2m10s against 15m

### Requirement: The popup finds its repository from the watcher's state

Opened from a pane, the popup SHALL find the pane folder's repository from the folders the watcher keeps, and start no git. Where the watcher has not read the folder, it SHALL say it is waiting for sluice.

#### Scenario: A popup with no git

- **WHEN** the user opens the popup from a pane in a worktree whose repository the watcher holds, with a `git` on the popup's `PATH` that records each call
- **THEN** the popup shows that repository's queue, and no git call is recorded
