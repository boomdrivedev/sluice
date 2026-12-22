# resident-subscriptions Specification

## Purpose
A client holds one subscription to `sluice host` for many folders, as a watch, a wait or `sluice run`. `sluice host` makes one read in flight for each thing that it reads, however many asks come.

## Requirements

### Requirement: A subscription serves each folder that its client names

`sluice host` SHALL serve a subscription: a connection that stays open and gets each folder's newest overview. The client SHALL add or remove a folder on the same connection. `sluice host` SHALL send a folder's overview when the folder is added, and after that only when the overview changes in a part other than its time. (`flume-has-a-resident@49876bc5c73c`)

#### Scenario: Two folders on one connection

- **WHEN** a client subscribes to two worktrees of two repositories, and a submission lands in the second repository
- **THEN** the client gets each folder's overview once at the start, and then one new overview for the second folder only

#### Scenario: A folder added later

- **WHEN** a subscription serves one folder, and the client adds a second folder on the same connection
- **THEN** the client gets the second folder's overview, and the client opened no second connection

#### Scenario: A folder removed

- **WHEN** a subscription serves two folders, the client removes the first, and a submission then lands in the first folder's repository
- **THEN** the client gets no overview for the first folder

### Requirement: A subscription follows each folder as a watch, a wait or sluice run

A client SHALL name, for each folder that it adds, how it follows the folder: as a watch, a wait or `sluice run`. A watch is the default. While a watch follows a repository with work in play, `sluice host` SHALL read it each second. A folder that `sluice run` follows SHALL get each pass's report, in order, and no overview. Each follower SHALL keep `sluice host` running.

#### Scenario: A watch's folder is read each second

- **WHEN** a subscription follows a folder as a watch, and a submission of its repository is under test
- **THEN** each overview that the client gets holds `"tick": 1`

#### Scenario: sluice run prints the passes of its subscription

- **WHEN** `sluice run --rounds 1` runs in a repository whose `main` has one submission queued
- **THEN** it prints the report of the pass that its subscription got, and exits 0
- **AND** it sent no request but `hello` and `subscribe`, and `pass` where `sluice host` passes only when asked

### Requirement: A slow client gets only the newest overview

Where a client of a subscription reads slower than a folder's overview changes, `sluice host` SHALL send only the newest overview of that folder. The newest overview SHALL replace the older ones. A client SHALL get a folder's overviews in the order of the state that each read, also where the reads end in another order. (`one-read-in-flight@e99acda774d0`)

#### Scenario: A client that reads nothing for ten seconds

- **WHEN** a client reads nothing for ten seconds while three passes each change a folder's overview
- **THEN** the next overview that the client reads for that folder is the newest, and the two older ones never reach it

#### Scenario: A read that ends after a newer one

- **WHEN** three passes each read a folder's overview, and the read of the first pass ends after the reads of the other two
- **THEN** the overview of the first pass does not reach a client after the newer ones
- **AND** a client gets the overviews in the order of the passes (`a_document_read_that_ends_late_is_not_sent_after_a_newer_one` in `crates/sluice/src/host_process/tasks.rs`)

### Requirement: A folder with no sluice leaves the subscription

Where a folder's repository is gone or has no sluice, `sluice host` SHALL send the overview that says so. It SHALL then remove that folder from the subscription. It SHALL keep serving the other folders. A repository is gone when its git folder holds no `HEAD` file or no `objects` folder. This SHALL hold also when a round writes its records at that path after the git folder went (129). It SHALL hold also when the scan of the index finds the repository gone before the repository's own read does.

#### Scenario: A repository removed

- **WHEN** a subscription serves two folders, and the first folder's repository is removed
- **THEN** the client gets an overview for the first folder that says it is gone, and later overviews for the second folder

#### Scenario: A repository removed as a round writes in it

- **WHEN** a subscription serves a folder whose repository has work in play
- **AND** the repository's git folder goes, and a round writes its records at the git folder's path after it went
- **THEN** the client gets an overview for that folder that says it is gone (`a_repository_gone_as_a_round_writes_in_it_is_gone` in `crates/sluice/tests/host_process.rs`)

#### Scenario: The scan of the index finds the repository gone first

- **WHEN** a subscription serves a folder, and its repository's git folder goes
- **AND** the scan of the index finds the repository gone, and takes it out of the index, before the repository's own read does
- **THEN** the client gets an overview for that folder that says it is gone

### Requirement: The watch command serves the folders named on its input

`sluice overview --json --watch --stdin` SHALL open one subscription. A line `add <folder>` on its input SHALL add the folder. A line `remove <folder>` SHALL remove it. Each line of its output SHALL be one folder's overview, with `folder` in it. It SHALL end when its input closes and it serves no folder, or when it is stopped. (`flume-has-a-resident@49876bc5c73c`)

#### Scenario: Two folders from the input

- **WHEN** `sluice overview --json --watch --stdin` reads `add <a>` and `add <b>`, for worktrees of two repositories
- **THEN** it prints one line for `<a>` and one for `<b>`, each with its `folder`, and it holds one connection to `sluice host`

#### Scenario: A watch of one folder

- **WHEN** `sluice overview --json --watch` runs with no `--stdin`
- **THEN** each line that it prints is the overview as a watch printed it before this change, with no `folder`

### Requirement: Many asks of one read make one read in flight

For each repository, `sluice host` SHALL have at most one read in flight of each kind. The kinds are a folder's resolution, a reading of the repository, the read of the state that a change wrote, and each read with the same request. An ask that comes while its read is in flight SHALL join that read. An ask that comes after a command told of a change SHALL be answered from a read begun after that change. (`one-read-in-flight@46e5af6765be`)

#### Scenario: Ten statuses at one time

- **WHEN** `sluice host` read the repository within its tick, and ten `sluice status main --json` run at one time
- **THEN** each prints the same queue, and `sluice host` read `main`'s queue one time for them

#### Scenario: Twenty statuses during a reading

- **WHEN** a reading of the repository is in flight, a command told of a change, and twenty `sluice status main` run within the reading's time
- **THEN** one read of the state follows the change, the twenty are answered after it and before the reading ends, and no reading starts for those statuses

#### Scenario: A subscription and a status of one repository

- **WHEN** a subscription serves a worktree, and `sluice status main` runs in another worktree of the same repository while a reading is in flight
- **THEN** the status is answered without waiting for that reading, and no other reading starts for it

### Requirement: A pass's report comes before the document read after it

`sluice host` SHALL send a folder's report of a pass before any document
that it read after that pass. So a client that reads a document has the
report of each pass before it. A wait that ends on a document says what
each of those passes released (122, 123).

#### Scenario: A release fails after a landing

- **WHEN** a round lands a submission, the release of its checkout then
  fails, and a waiting submit follows the submission
- **THEN** the submit prints the failed release and the landing, and
  exits 0
  (`a_release_failing_after_the_landing_leaves_the_submit_landed` in
  `crates/sluice/tests/landed.rs`)

#### Scenario: A report and a document ready at one time

- **WHEN** a pass's report and the document read after it are both
  ready to send
- **THEN** the client gets the report first
  (`a_report_goes_before_the_document_read_after_it` in
  `crates/sluice/src/host_process/subscription.rs`)

### Requirement: A subscription answers a forecast

A client SHALL ask a forecast on its subscription with a line `{"forecast": "<worktree>", "branch": "<branch>"}`. `sluice host` SHALL answer it on the same connection with one line `{"forecast": {"folder", "branch", "forecast"}}`. The forecast is the document that `sluice submit <branch> --check --json` prints in the worktree. While a forecast is made, `sluice host` SHALL go on sending the documents, the reports and the other forecasts. (`one-subscription-per-plugin@57eb4dfbd366`)

#### Scenario: A slow forecast holds nothing back

- **WHEN** a subscription asks two forecasts, the first slow, and a folder's document changes while the first is made
- **THEN** the client gets the second forecast and the new document before the first forecast

### Requirement: The watch command asks a forecast named on its input

`sluice overview --json --watch --stdin` SHALL take a line `forecast <branch> <worktree>` on its input, and ask that forecast on its subscription. It SHALL print the answer as one line with `folder`, `branch` and `forecast`. (`one-subscription-per-plugin@57eb4dfbd366`)

#### Scenario: A forecast on the watch's input

- **WHEN** `sluice overview --json --watch --stdin` serves a folder and reads `forecast main <worktree>`, for a worktree one commit ahead of `main`
- **THEN** it prints one line whose `forecast` has `"conflict": null` and the worktree's head as `head`, with `folder` the worktree and `branch` `main`

### Requirement: A subscription follows a worktree

A client SHALL follow a worktree on its subscription with a line `{"worktree": "<folder>"}`, and stop with `{"remove": "<folder>"}`. An `add` of the folder, and a document that ends the folder's documents, SHALL keep its worktree followed. `sluice host` SHALL send one line `{"worktree": {...}}` with `folder`, `repository`, `top`, `branch`, `head`, `ahead`, `behind` and `remotes` when it is asked, and again each time one of them changes. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A worktree followed

- **WHEN** a subscription follows a worktree of a repository whose `main` sluice lands on, on `unit/a`, two commits ahead of `main`, with `origin` at `https://github.com/o/r.git`
- **THEN** the client gets one line whose `branch` is `unit/a`, whose `head` is the worktree's head, whose `ahead` is `{"main": 2}`, whose `behind` is `{"main": 0}`, and whose `remotes` is `{"origin": "https://github.com/o/r.git"}`

#### Scenario: A commit in the worktree

- **WHEN** a subscription follows that worktree, and the worktree commits once
- **THEN** within a second the client gets a line with the new `head` and `ahead` `{"main": 3}`

#### Scenario: The folder's documents added after its worktree

- **WHEN** a subscription follows the worktree of a folder, then reads `{"add": "<folder>"}` for the same folder, and the worktree commits once
- **THEN** the client gets the folder's document, and a line with the new `head`

#### Scenario: A folder in no repository

- **WHEN** a subscription follows a folder that is in no git repository
- **THEN** the client gets one line with that `folder` and `repository` null, and no other line for it

### Requirement: A worktree is followed only in a repository sluice serves

`sluice host` SHALL follow a folder only in a repository that sluice serves: one its index lists, or whose records list a branch, or where a revision it holds has the policy. A folder in any other repository SHALL get one line with `set_up` false, which ends its follow. `sluice host` SHALL note that repository nowhere and ask its remote nothing for the follow. (`a-refused-read-ends-no-watch@ea8e09104f65`, `residents-do-the-network-and-git-work@a2d68cf95ffe`)

#### Scenario: A folder in a repository with no sluice

- **WHEN** a subscription follows a folder of a git repository that has no policy and no records
- **THEN** the client gets one line with that `repository` and `set_up` false, and no other line for it, and the host's index does not list the repository

### Requirement: A worktree's read that fails ends no follow

A read of a followed worktree that fails SHALL end no follow. `sluice host` SHALL send the last line with `error`, the failure's words, and read again at the next event or its backstop. Only a folder that no folder up from it holds a repository in SHALL read as one with `repository` null. (`a-refused-read-ends-no-watch@ea8e09104f65`)

#### Scenario: A read that fails

- **WHEN** a subscription follows a worktree, and a read of it fails while its branch's file holds no commit id
- **THEN** the client gets the last line with `error` in the failure's words, and once the branch's file holds a commit again, a line with the new `head` and no `error`

### Requirement: A worktree's line is read from file events and once a minute

`sluice host` SHALL read a followed worktree again when a file event comes for its repository's refs, its `packed-refs`, its config or the worktree's `HEAD`. `sluice host` SHALL also read it at its one backstop, once a minute, and SHALL hold no timer for one worktree. It SHALL send a line only where the read differs from the last line sent. (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`)

#### Scenario: A branch moved by another worktree

- **WHEN** a subscription follows a worktree on `unit/a`, and `main` lands a submission from another worktree
- **THEN** the client gets a line with the new `ahead` of `main`, and its `head` unchanged

#### Scenario: An event missed

- **WHEN** the system refuses a watch of the repository, and the worktree commits once
- **THEN** within a minute and a second the client gets a line with the new `head`

#### Scenario: Nothing changed

- **WHEN** a subscription follows a worktree, and a minute passes with no change to it
- **THEN** the client gets no line for it

### Requirement: The watch command follows a worktree named on its input

`sluice overview --json --watch --stdin` SHALL take a line `worktree <folder>` on its input, and follow that worktree on its subscription. It SHALL print each `worktree` line it gets as one line with `worktree` in it. `remove <folder>` SHALL stop it. (`one-subscription-per-plugin@57eb4dfbd366`)

#### Scenario: A worktree on the watch's input

- **WHEN** `sluice overview --json --watch --stdin` reads `add <repository>` and `worktree <worktree>`
- **THEN** it prints the repository's overview and the worktree's line, and holds one connection to `sluice host`

### Requirement: A watch changes nothing

A subscription whose every folder is a watch SHALL start no `sluice host`: where none answers, the watch command SHALL say that no sluice host runs and exit 3. A watch's opening SHALL call for no ask of a remote. For a watch, `sluice host` SHALL note no repository in its index. (`a-read-of-sluice-changes-nothing`)

#### Scenario: A watch with no host

- **WHEN** no `sluice host` runs, and `sluice overview --json --watch --stdin` runs
- **THEN** it says that no sluice host runs, exits 3, and starts none

### Requirement: A repository that only a watch follows is read by looks alone

A repository that a watch follows and that no change noted SHALL be read by looks alone: `sluice host` SHALL bind no worker for it, take no pass of it, and ask its remote nothing. Once a change notes the repository, `sluice host` SHALL serve it as any other. While something follows a repository, `sluice host` SHALL keep watching its files. (`a-read-of-sluice-changes-nothing`)

#### Scenario: A watch of a repository no change noted

- **WHEN** `sluice host` runs, and a watch follows a repository that no change noted, whose `main` holds a submission under test
- **THEN** the watch gets the repository's overview, and `sluice host` takes no pass of it and asks its remote nothing
  (`a_watch_of_an_unserved_repository_takes_looks_alone` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A change notes the repository

- **WHEN** a watch follows a repository that no change noted, and a change of sluice's then runs there
- **THEN** `sluice host` serves the repository, and its readings ask the remote as for any repository it serves

### Requirement: A worktree's counts are walked only when its head or a branch's revision moves

`sluice host` SHALL keep each followed worktree's `ahead` and `behind` of each branch by the worktree's head and that branch's revision. It SHALL walk the history for a branch again only when the head or that revision moves. A read of the line where neither moved SHALL give the kept counts, walk no history and open no object. A follow that starts, as after a restart, SHALL count once. (`a-read-of-sluices-overview-walks-no-history@c1635c88b06c`)

#### Scenario: Nothing moved

- **WHEN** a subscription follows a worktree two commits ahead of `main`, and the repository's refs change with the worktree's head and `main`'s revision as they were
- **THEN** `sluice host` reads the line again with no object of the repository opened, and the client gets no line
  (`a_line_walks_only_when_its_head_or_a_branchs_revision_moves` in `crates/sluice/src/host_process/worktrees.rs`)

#### Scenario: The head moves

- **WHEN** that worktree commits once
- **THEN** `sluice host` counts it again, and the client gets a line with the new `head`, `ahead` `{"main": 3}` and `behind` `{"main": 0}`
  (`a_line_walks_only_when_its_head_or_a_branchs_revision_moves` in `crates/sluice/src/host_process/worktrees.rs`)

#### Scenario: A branch's revision moves

- **WHEN** `main` moves one commit past the revision the worktree was counted against, a commit that the worktree's head does not hold
- **THEN** `sluice host` counts the worktree against `main` again, and the client gets a line with the same `head` and `ahead`, and `behind` `{"main": 1}`
  (`a_line_walks_only_when_its_head_or_a_branchs_revision_moves` in `crates/sluice/src/host_process/worktrees.rs`)

#### Scenario: A document that lists no branch between two that do

- **WHEN** the repository's next document is one whose read of the queue failed, which lists no branch, and the one after it lists `main` at the revision it had before, with the worktree's head as it was
- **THEN** `sluice host` gives `main`'s counts as it kept them, with no object of the repository opened
  (`a_line_walks_only_when_its_head_or_a_branchs_revision_moves` in `crates/sluice/src/host_process/worktrees.rs`)

#### Scenario: A follow that starts

- **WHEN** `sluice host` starts afresh, and a subscription follows a worktree it never counted
- **THEN** `sluice host` counts it once, and the client gets its `ahead` and `behind`
  (`a_followed_worktree_gets_its_line` in `crates/sluice/tests/end_to_end/resident.rs`)
