# remote-refresh Specification

## Purpose
What a person, an agent or another tool's resident asks sluice host of a
remote's state now: a refresh of this host's copy of a repository, and
the head of a branch as its remote holds it now, each asked of the
repository's one fetcher, so nothing else on the host calls the remote
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
items 2 and 7).

## Requirements

### Requirement: A refresh fetches each remote of the repository

`sluice refresh`, from any folder of a repository, SHALL have sluice
host fetch each of the repository's remotes, or only the one that
`--remote` names, and SHALL print each one's copy as the overview gives
it in `copies`: when its last answered fetch began and ended, and the
remote's words while a refusal stands. A refresh SHALL start sluice host
where none answers, as a command that changes something does.

#### Scenario: Another clone pushed main

- **WHEN** another clone pushes a new revision of `main` to `origin`,
  and `sluice refresh --json` runs in a worktree of this host's clone
- **THEN** this host's `origin/main` is at the pushed revision, and the
  output is `{"copies": [...]}` with `origin`'s `began` and `ended` at
  that fetch and `refused` `null`, and it exits 0
  (`sluice_refresh_brings_the_copy_up_and_gives_its_age` in
  `crates/sluice/tests/end_to_end/remote.rs`)

#### Scenario: One remote named

- **WHEN** the repository has the remotes `origin` and `upstream`, and
  `sluice refresh --remote upstream` runs
- **THEN** `upstream` is fetched, `origin` is not, and the output says
  `upstream as fetched at <began>` on one line
  (`a_refresh_fetches_each_remote_or_the_one_named` in
  `crates/sluice/src/refresh.rs`)

#### Scenario: A remote the repository lacks

- **WHEN** `sluice refresh --remote nowhere` runs in a repository with
  no remote `nowhere`
- **THEN** it is refused, naming the repository's remotes, nothing is
  fetched, and it exits 2
  (`a_refresh_fetches_each_remote_or_the_one_named`)

#### Scenario: No sluice host runs

- **WHEN** no sluice host runs for the host's state folder, no service
  manager keeps one, and `sluice refresh` runs
- **THEN** a sluice host is running after it, and the refresh was
  answered by it
  (`sluice_refresh_brings_the_copy_up_and_gives_its_age`)

### Requirement: A refresh of a branch gives its head as its remote holds it now

`sluice refresh <branch>` SHALL fetch the remote that the branch's
policy names, or the one that `--remote` names, and SHALL answer the
branch's revision there, or that the remote has no such branch, with
when the fetch it read began and ended, and the remote's words while a
refusal stands. Under `--json` it SHALL print `branch`, `remote`,
`revision`, `began`, `ended` and `refused`.

#### Scenario: A branch another clone moved

- **WHEN** `main`'s policy names `origin`, another clone pushes `R2` to
  `origin`'s `main`, this host's copy is at `R1`, and `sluice refresh
  main --json` runs
- **THEN** it prints `"branch": "main"`, `"remote": "origin"`,
  `"revision": "R2"`, the fetch's `began` and `ended`, and `"refused":
  null`, and exits 0; without `--json` it says `main on origin at R2 ·
  origin as fetched at <began>`
  (`a_refresh_of_a_branch_gives_its_head_on_its_remote` in
  `crates/sluice/src/refresh.rs`)

#### Scenario: A branch the remote lacks

- **WHEN** `origin` has no branch `bolt/gone`, and `sluice refresh
  bolt/gone --remote origin --json` runs
- **THEN** it prints `"revision": null` with the fetch's `began` and
  `ended`, says `origin has no branch bolt/gone` without `--json`, and
  exits 1
  (`a_refresh_of_a_branch_gives_its_head_on_its_remote`)

#### Scenario: A repository with no queue on this host

- **WHEN** a repository has no `.config/sluice.toml` on any branch and
  no queue on this host, and `sluice refresh main --remote origin` runs
- **THEN** sluice host fetches `origin` and answers `origin`'s `main`
  (`a_refresh_of_a_branch_gives_its_head_on_its_remote`)

### Requirement: A branch kept in this host's own refs is answered with nothing fetched

Where the branch's policy keeps it in this host's own refs and no
`--remote` is named, `sluice refresh <branch>` SHALL answer the host's
own branch, with `remote`, `began`, `ended` and `refused` `null`, and
SHALL fetch nothing.

#### Scenario: A branch with no remote

- **WHEN** `main`'s policy names no remote, and `sluice refresh main
  --json` runs
- **THEN** it prints `main`'s revision on this host with `"remote":
  null`, says `main is this host's own branch, at <revision>: nothing
  was fetched` without `--json`, no remote is called, and it exits 0
  (`a_branch_this_host_keeps_is_answered_with_nothing_fetched` in
  `crates/sluice/src/refresh.rs`)

### Requirement: Refreshes within the floor share one fetch

A refresh SHALL get the answer of the fetch of its remote in flight, or
of the one that began within the floor of 10 seconds before it, and
SHALL fetch only where neither stands, as every act does
(`one-read-in-flight@46e5af6765be`,
`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

#### Scenario: A burst of refreshes and a submit

- **WHEN** twenty refreshes of `main` and a submit to `main` ask
  `origin` within one floor, then a refresh asks it a floor later
- **THEN** the twenty-one acts make one fetch, each refresh answers that
  fetch's `began`, and the refresh a floor later makes one more
  (`refreshes_within_a_floor_make_one_fetch` in
  `crates/sluice/src/refresh.rs`)

### Requirement: A refused remote gives the copy, its age and its words

Where the remote refuses the fetch, or a refusal's wait stands, a
refresh SHALL fetch nothing more, and SHALL answer with the copy as last
fetched, when its last answered fetch began and ended, and the remote's
words, and SHALL exit 3 with the words on stderr. Under `--json` the
answer SHALL be the refresh's own document, `refused` set.

#### Scenario: origin cannot be reached

- **WHEN** this host's `origin/main` is at `R1` from an answered fetch,
  `origin` then refuses, and `sluice refresh main --json` runs twice
  within one floor
- **THEN** each prints `"revision": "R1"`, the answered fetch's `began`
  and `ended`, and `refused` holding git's words, and exits 3, and only
  the first calls `origin`
  (`a_refused_refresh_gives_the_copy_its_age_and_the_words` in
  `crates/sluice/src/refresh.rs`)

### Requirement: sluice host answers a refresh with no wait for a round

sluice host SHALL answer a refresh with no wait for the repository's
pass in flight or the changes asked before it, and SHALL send its client
a line every ten seconds until it answers
(`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change@82eea48f0777`).
A refresh SHALL write no record, put back no hook and wake no pass.

#### Scenario: A round runs a long check

- **WHEN** a round of `main` runs a check that takes a minute, and a
  refresh of `main` is asked while it runs
- **THEN** the refresh is answered before the round ends, and the round
  is the same pass it was
  (`a_refresh_is_answered_while_a_pass_is_in_flight` in
  `crates/sluice/src/host_process/refresh.rs`)

#### Scenario: A slow fetch

- **WHEN** the fetch that a refresh makes takes 25 seconds
- **THEN** its client gets two lines that say sluice host is fetching,
  ten seconds apart, then the refresh's answer
  (`a_slow_refresh_sends_a_line_every_ten_seconds` in
  `crates/sluice/src/host_process/refresh.rs`)

### Requirement: A resident asks the refresh on sluice host's socket

sluice host SHALL answer `{"ask": "refresh", "folder": <folder>}`, with
`branch`, `remote` and `json` as `sluice refresh` names them, with what
the command prints, its lines on standard error and its exit code, so
another tool's resident asks the head of a branch with no command of its
own (`residents-ask-each-other-by-socket@1c25d836b9e1`).

#### Scenario: flume's ask for a base

- **WHEN** a client says `hello` on sluice host's socket and asks
  `{"ask": "refresh", "folder": <the host's clone>, "branch": "main",
  "json": true}`
- **THEN** sluice host answers with an `output` whose `stdout` is the
  refresh's document of `main` and whose `code` is its exit
  (`sluice_refresh_brings_the_copy_up_and_gives_its_age`)
