# host-events Specification

## Purpose
sluice's host process waits on events and timers, never on a poll. A change to a repository's files starts a reading of that repository, and triggers that come during a reading join one reading after it.

## Requirements

### Requirement: The host process waits on events, not on a poll

The host process SHALL answer a connection when it arrives, and SHALL learn of a signal and of a stop when they come. No wait of the host process SHALL be a loop that sleeps and looks again. (`tokio-streams-before-rxrust@0b9fc11cda8b`)

#### Scenario: An idle host process on a paused clock

- **WHEN** a host process with nothing in play runs on a paused clock, and the clock moves one minute
- **THEN** the host process woke only for the timers that fell due in that minute, and for no poll

#### Scenario: A connection to an idle host process

- **WHEN** a host process has had nothing to do for ten minutes, and a command connects
- **THEN** the host process answers `hello` with no timer of its own between the connection and the answer

### Requirement: A change to a repository's files starts a reading

The host process SHALL watch the refs of each repository that it holds and sluice's records in the host's files. A change there SHALL start a reading of that repository once the events stop for the debounce time. Many events in one burst SHALL start one reading. (`tokio-streams-before-rxrust@0b9fc11cda8b`)

#### Scenario: Another process writes the records

- **WHEN** a watch follows the host process, and nothing is in play
- **AND** another process writes a submission to `main`'s records, and no command tells the host process
- **THEN** the watch prints `main` with that submission queued within one second of the debounce time

#### Scenario: A burst of ref changes

- **WHEN** a script moves twenty refs of a repository within 50 ms
- **THEN** the host process makes one reading of that repository for the burst

### Requirement: A read of a repository's files starts no reading

An event that only says that a process opened, read, or closed a file after a read changes nothing. It SHALL NOT start a reading of a repository. The host process's own reading opens a repository's refs and records, and on Linux each open is an event. Read as a change, each such event starts another reading with no end.

#### Scenario: The host process reads a repository on Linux

- **WHEN** the host process holds a repository on Linux, and its reading opens the repository's refs and records
- **THEN** the opens start no other reading, and the host process takes up a change to its settings (`the_host_process_keeps_its_repositories_across_a_new_binding` in `crates/sluice/tests/host_process.rs`, and `a_read_is_no_change` in `crates/sluice/src/host_process/watch.rs`)

### Requirement: An idle repository is read only when something calls for it

A file event, a command, a follower's opening or the minute's backstop SHALL start a reading of a repository with nothing in play. Nothing else SHALL start one.

Before: the host process looked at each due repository every three seconds. Now: an event or a command starts a reading, and the backstop reads what no event reported. (`tokio-streams-before-rxrust@0b9fc11cda8b`)

#### Scenario: Three idle repositories for a minute

- **WHEN** the host process holds three repositories with nothing in play, on a paused clock
- **AND** the clock moves one minute with no event and no command
- **THEN** each repository was read once, at the minute's backstop

### Requirement: The minute's look makes up for a lost report

At the minute's backstop the host process SHALL send a followed repository's document again where its refs or a worktree's `HEAD` moved since that document was last read, whether or not the system watches its files. It SHALL learn this from the host's own files alone, with no call to a remote. Where nothing moved, it SHALL open none of those files and read no document. (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`)

#### Scenario: One report withheld

- **WHEN** something follows a repository with nothing in play, on a paused clock, a branch moves there, and its report is withheld
- **THEN** no document is read in the next 59 seconds, and the followers get the branch's new revision at the 60th (`a_lost_report_of_a_moved_branch_is_made_up_for_at_the_minute` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: Minutes in which nothing moved

- **WHEN** three more minutes pass and nothing moves in that repository
- **THEN** the host process looks at it once in each minute, and reads its document in none of them (the same test)

### Requirement: Triggers during a reading join one reading after it

For each repository, the host process SHALL have at most one reading in flight. Triggers that come while a reading is in flight SHALL make one more reading due after it, however many they are. The newest reading SHALL replace the older one in what the host process keeps. A change's own state read is no such reading, and SHALL run beside the one in flight. (`tokio-streams-before-rxrust@0b9fc11cda8b`, `one-read-in-flight@46e5af6765be`)

#### Scenario: Five serves during a reading

- **WHEN** a reading of a repository is in flight, and five commands send `serve` for it before the reading ends
- **THEN** the host process makes one more reading of it after the first, and no third
- **AND** it reads the state that those commands changed while the first reading is in flight

### Requirement: A signal stops each host process as a hand-over does

`SIGTERM` and `SIGINT` SHALL stop a host process that a command started, as they stop a daemon. Each task SHALL finish its round. The host process SHALL then let its locks and its socket go, and exit 0.

Before: only a daemon read these signals, and a host process that a command started ended at once on them. Now: each host process stops in order on them. (`tokio-streams-before-rxrust@0b9fc11cda8b`)

#### Scenario: SIGTERM during a round

- **WHEN** a host process that a submit started is in a round of `main`, and it receives `SIGTERM`
- **THEN** it finishes the round, its socket is gone, and it exits 0

### Requirement: The host process's waits are on one clock that a test can pause

Each timer, interval, debounce and time limit of the host process SHALL be on one clock. A test SHALL be able to pause that clock and move it, and the host process SHALL act as it would after that time. (`tokio-streams-before-rxrust@0b9fc11cda8b`)

#### Scenario: The minute's backstop on a paused clock

- **WHEN** a test pauses the host process's clock and moves it 59 seconds, then one second more
- **THEN** no backstop reading starts in the first 59 seconds, and one starts after the 60th
