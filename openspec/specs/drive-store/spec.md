# drive-store Specification

## Purpose
sluice's store for each drive that its host serves: the events of its schema,
the Rust that weir generates from the schema, when `sluice host` commits an
event, and where the store is kept on the host.

## Requirements

### Requirement: sluice's store has one schema in sluice's repository

The folder `schema/` SHALL hold the schema of sluice's store, in the form that weir reads. Its version 1 SHALL hold five events, each naming the one permission it needs: `v1.Submitted` (`sluice.submit`), `v1.Combined` (`sluice.test`), `v1.Judged` (`sluice.judge`), `v1.Blamed` (`sluice.judge`) and `v1.Landed` (`sluice.land`). Each event SHALL be closed: it carries only the fields that its file names.

#### Scenario: weir reads sluice's schema

- **WHEN** `weir schema gen schema --rust <folder>` runs at the root of sluice's repository, with weir at the revision that sluice's crates take
- **THEN** it exits 0, and the Rust it writes holds the events `v1.Submitted`, `v1.Combined`, `v1.Judged`, `v1.Blamed` and `v1.Landed`

#### Scenario: Each event's examples read as its schema gives them

- **WHEN** a test reads each example that an event's file gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

### Requirement: The committed Rust is what weir writes from the schema

The Rust of sluice's events SHALL be committed in the repository as `weir schema gen` writes it from `schema/`, and no one SHALL edit it by hand. A test SHALL fail where the committed Rust differs from what weir's generator writes, naming each file that differs.

#### Scenario: The schema and the Rust alike

- **WHEN** the test of the generated Rust runs over the committed schema and the committed Rust
- **THEN** it passes

#### Scenario: An event added to the schema alone

- **WHEN** a new event's file is added to `schema/v1/`, the committed Rust is left as it was, and the test runs
- **THEN** it fails, naming `v1.rs`

### Requirement: Each submission written is a submitted event

Once `sluice host` writes a new submission to a branch's records, the drive's store SHALL hold one `v1.Submitted` event for it. The event SHALL name the repository, the branch, the submission's number, its head, its work, its agent, its subject where it has one, its submissions to wait for, its priority, its attempt and when it was submitted.

#### Scenario: A submit

- **WHEN** an agent runs `sluice submit main` in a worktree of the repository `o/r`, and the submission is written as number 4
- **THEN** the store holds one `v1.Submitted` event naming `o/r`, `main`, number 4, the submission's head, the worktree's branch as its work and the agent

#### Scenario: A pull request taken in

- **WHEN** `sluice host` takes in pull request 12 of `o/r` as a submission to `main`
- **THEN** the store's `v1.Submitted` event for it names `pull/12` as its work

### Requirement: Each combination put under test is a combined event

Once `sluice host` writes that a combination is under test, the drive's store SHALL hold a `v1.Combined` event for it. The event SHALL name the repository, the branch, the combination's revision, the numbers of the submissions it holds, and when.

#### Scenario: Two submissions combined

- **WHEN** submissions 4 and 5 on `main` are combined, and the combination is put under test
- **THEN** the store holds a `v1.Combined` event naming the combination's revision and submissions 4 and 5

### Requirement: Each result of a combination is a judged event

Once `sluice host` writes the result of a combination, the drive's store SHALL hold one `v1.Judged` event for it. The event SHALL name the repository, the branch, the combination's revision, the result as sluice words it (`passed`, `failed`, `timed out` or `not passed`), the names of the checks that failed, and when.

#### Scenario: A combination passes

- **WHEN** the combination of submissions 4 and 5 on `main` passes
- **THEN** the store holds one `v1.Judged` event naming the combination, the result `passed` and no failed check, after the `v1.Combined` event of that combination

#### Scenario: A combination fails

- **WHEN** the combination of submission 6 on `main` fails on the check `cli:test`
- **THEN** the store holds one `v1.Judged` event naming the combination, the result `failed` and the check `cli:test`

### Requirement: Each blame is a blamed event

Once `sluice host` writes that a submission is blamed for a combination's failure, the drive's store SHALL hold one `v1.Blamed` event naming the repository, the branch, the submission's number, the combination and when.

#### Scenario: A submission blamed

- **WHEN** submission 6 on `main` is blamed for its combination's failure
- **THEN** the store holds one `v1.Blamed` event naming submission 6 and that combination, after the `v1.Judged` event of that combination

### Requirement: Each landing is a landed event

Once `sluice host` writes a landing, the drive's store SHALL hold one `v1.Landed` event naming the repository, the branch, the numbers of the submissions landed, the branch's revision after it, how it landed and when. How it landed SHALL be `tested` for a combination that passed, `beside` for work landed beside the chain, and `elsewhere` for work that the branch already held.

#### Scenario: A combination lands

- **WHEN** the passed combination of submissions 4 and 5 lands on `main` at revision `r`
- **THEN** the store holds one `v1.Landed` event naming submissions 4 and 5, revision `r` and `tested`

#### Scenario: Work the branch already held

- **WHEN** a round finds that `main` already holds the work of submission 7, landed at revision `r` by a landing that sluice did not make
- **THEN** the store holds one `v1.Landed` event naming submission 7, revision `r` and `elsewhere`

### Requirement: An event is committed only once its write stands

`sluice host` SHALL commit a write's events to the drive's store only after the branch's records took the write, and in the order that the write adds them to the branch's log. A write that the records refuse SHALL commit nothing, and so SHALL a write that changes nothing.

#### Scenario: A write refused

- **WHEN** a round's write of a branch's records is refused, because the records were written since the round read them
- **THEN** the store holds no event of that write

#### Scenario: A whole life in order

- **WHEN** a submission is written, put under test in a combination that passes, and landed
- **THEN** the store's events for it are `v1.Submitted`, `v1.Combined`, `v1.Judged` and `v1.Landed`, in that order

### Requirement: The branch's records stay the queue's records

The branch's records SHALL stay what every reader of sluice reads, and what decides each round. A commit to the drive's store that fails SHALL leave the write of the records standing, and `sluice host` SHALL say the failure in its log, naming the store and the branch. The round SHALL go on.

#### Scenario: A store that cannot be written

- **WHEN** the folder of the drive's store cannot be written, and a submission is queued on `main`
- **THEN** the submission lands, `sluice status` reads it landed, and the host's log names the store and `main`

### Requirement: A host that is not attached serves one drive, its own

On a host that is not attached to the cloud, every repository that `sluice host` holds SHALL belong to one drive, the host's own, named `local`. Its store SHALL be named `sluice_local`, and SHALL be kept in the host process's folder, at `$XDG_STATE_HOME/sluice/host/stores/sluice_local/`. The store SHALL have no backend: nothing of it leaves the host.

#### Scenario: Two repositories, one store

- **WHEN** a submission lands in the repository `o/a` and another in `o/b`, on a host that is not attached
- **THEN** the store in `host/stores/sluice_local/` holds the events of both, each naming its own repository

### Requirement: sluice host is the one process that opens the store

Only `sluice host` SHALL open a drive's store on a host, and it SHALL hold it open for as long as it runs. Before it ends, and before it hands over to a newer sluice, it SHALL shut the store, so that the process after it finds every event that it committed.

#### Scenario: A hand-over keeps every event

- **WHEN** a submission is written, a newer sluice's command has the host process hand over, and the submission then lands
- **THEN** the store holds the submission's `v1.Submitted` event and its `v1.Landed` event

#### Scenario: A second host process opens no store

- **WHEN** `sluice host` runs and holds the drive's store, and a second `sluice host` starts on the same state folder
- **THEN** the second ends at once, and the first still commits each event of the next landing

### Requirement: The store holds only what its events name

An event of sluice's store SHALL hold only the fields that its schema names. It SHALL hold no path on the host, no session, no trace context, no task's output and no file of the repository.

#### Scenario: A submission from a worktree

- **WHEN** an agent submits from a worktree at `/home/a/work/o-r.feature`, in a session that the driver names
- **THEN** the store's `v1.Submitted` event for it holds neither the worktree's path nor the session
