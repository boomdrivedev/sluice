# worktree-claims Specification

## Purpose
A submitter's claim of a worktree in sluice host, proved by the kernel's
report of the process that serves the submitter's socket, and the check
by which sluice takes a submission from a claimed worktree only from that
submitter (`a-worktree-names-its-one-submitter`).

## Requirements

### Requirement: A submitter claims a worktree by its socket

`sluice host` SHALL take a claim of a worktree, naming the worktree, its
branch and the socket of the submitter, only when the process that sent
the claim is the process that the kernel reports serving that socket, to
a connection that `sluice host` opens to it. Otherwise it SHALL refuse
the claim, naming the socket and why, and record nothing.

#### Scenario: The submitter claims

- **WHEN** a process that serves the socket `S` sends `sluice host` a claim of the worktree `W` on the branch `change/x` for `S`
- **THEN** `sluice host` answers that the claim is taken, and a submission from `W` is checked against `S`

#### Scenario: A process that does not serve the socket

- **WHEN** a process sends a claim of `W` for the socket `S`, and another process serves `S`
- **THEN** `sluice host` refuses the claim, saying that the sender does not serve `S`, and `W` submits as it did before

#### Scenario: A socket that no process serves

- **WHEN** a process sends a claim of `W` for a socket path that no process serves
- **THEN** `sluice host` refuses the claim, saying that no process serves that socket, and records nothing

### Requirement: A claimed worktree takes a submission only from its submitter

A submission from a claimed worktree SHALL be taken only when the process
that sent it is the process that the kernel reports serving the claim's
socket when the submission comes. However the submit is spelled or run,
by `sluice submit`, `wt submit` or a script, a process that does not
serve the socket SHALL submit nothing.

#### Scenario: The submitter submits

- **WHEN** the process that serves `S` sends a submit of `W` to `main`
- **THEN** the submission is queued as any other

#### Scenario: An agent in the worktree submits

- **WHEN** an agent runs `sluice submit main --no-wait` in `W`, claimed for `S`
- **THEN** nothing is submitted, and the command is refused

#### Scenario: A script submits

- **WHEN** a script in `W` runs `sluice submit main`, or `wt submit main` runs in `W`
- **THEN** nothing is submitted, and the command is refused

#### Scenario: The submitter is not running

- **WHEN** `W` is claimed for `S`, no process serves `S`, and a submit of `W` comes
- **THEN** nothing is submitted, and the refusal says that no process serves `S`

### Requirement: A submission naming a claimed worktree or branch is checked alike

A submit that names a claimed worktree with `--worktree`, from any
folder, or names a claimed worktree's branch with `--head`, SHALL be
checked as a submit from that worktree is. A submit of several
worktrees in which one is refused SHALL queue none of them.

#### Scenario: Named from another folder

- **WHEN** an agent in the main checkout runs `sluice submit main --worktree W`, and `W` is claimed for `S`
- **THEN** nothing is submitted, and the command is refused

#### Scenario: The claimed branch by name

- **WHEN** an agent runs `sluice submit main --head change/x` in a worktree no submitter claims, and `W`'s claim names `change/x`
- **THEN** nothing is submitted, and the command is refused

#### Scenario: Several worktrees, one claimed

- **WHEN** `sluice submit main --worktree A --worktree W` runs, and only `W` is claimed
- **THEN** neither is queued, and the refusal names `W`

### Requirement: The refusal says who submits the branch

A refused submit SHALL name the worktree, its branch and the
submitter's socket, and SHALL say that only that submitter submits this
branch and that nothing was submitted. It SHALL exit `7`. Under
`--json` its error document SHALL be of kind `claimed`, with no `next`
and a `submitter` naming the socket, the worktree and the branch.

#### Scenario: The text

- **WHEN** an agent runs `sluice submit main` in `W`, on `change/x`, claimed for `S`
- **THEN** it exits `7`, and its output names `W`, `change/x` and `S`, says that only the submitter at `S` submits `change/x`, and says that nothing was submitted

#### Scenario: The JSON

- **WHEN** an agent runs `sluice submit main --json` in `W`, claimed for `S`
- **THEN** it exits `7`, and `error.kind` is `claimed`, `error.next` is empty, and `error.submitter` holds `S`, `W` and `change/x`

### Requirement: A read stays open in a claimed worktree

`sluice submit --check` and `sluice submit --status` SHALL be answered
in a claimed worktree for every caller, as before.

#### Scenario: A forecast in a claimed worktree

- **WHEN** an agent runs `sluice submit main --check` in `W`, claimed for `S`
- **THEN** it says whether the worktree would conflict, as it did before the claim

### Requirement: A worktree claimed for another socket is refused

A claim of a worktree that a claim for another socket holds SHALL be
refused, naming that socket. A claim for the socket that already holds
the worktree SHALL be taken, and SHALL name the branch it gives.

#### Scenario: Another socket

- **WHEN** `W` is claimed for `S`, and a process serving `T` claims `W` for `T`
- **THEN** the claim is refused naming `S`, and `W`'s claim stays `S`'s

#### Scenario: The same socket again

- **WHEN** `W` is claimed for `S` on `change/x`, and the process serving `S` claims `W` for `S` on `change/y`
- **THEN** the claim is taken, and the claim names `change/y`

### Requirement: Only the submitter releases its claim

`sluice host` SHALL end a claim on a release that names the worktree and
the claim's socket, only when the process that sent it is the process
that the kernel reports serving that socket. Once a claim ends, the
worktree SHALL submit as one that no submitter claims.

#### Scenario: The submitter releases

- **WHEN** the process serving `S` releases its claim of `W`
- **THEN** the release is taken, and `sluice submit main` in `W` submits as before

#### Scenario: Another process releases

- **WHEN** a process that does not serve `S` sends a release of `W`'s claim
- **THEN** the release is refused, and `W`'s claim stands

### Requirement: A claim whose worktree is gone is dropped

`sluice host` SHALL drop the claim of a worktree that no longer exists,
when it releases the worktrees that no longer exist, and SHALL record
the claim's end as its worktree's removal.

#### Scenario: The worktree is removed

- **WHEN** `W` is claimed for `S`, `W` is removed, and `sluice host` next releases removed worktrees
- **THEN** `W` has no claim, and a worktree made later at `W`'s path submits as one that no submitter claims

### Requirement: A worktree that no submitter claimed submits as before

A submission from a worktree that no claim names, in any repository,
SHALL be taken from any caller, as before this change.

#### Scenario: A person's own worktree

- **WHEN** a person runs `sluice submit main` in a worktree that no submitter claimed
- **THEN** the submission is queued as before, whatever process sent it

### Requirement: A claim is kept in sluice's store on every host and nowhere in the worktree

`sluice host` SHALL keep each claim as an event of sluice's store of the
host, `sluice_host`, which belongs to no drive and never syncs,
committed as each event of the store is, on every host. No drive's
store SHALL hold a claim's event. No file in the worktree and no setting
of git SHALL hold it. A claim SHALL stand while `sluice host` stops and
starts again.

#### Scenario: The host starts again

- **WHEN** `W` is claimed for `S`, and `sluice host` stops and starts again
- **THEN** a submission from `W` by a process that does not serve `S` is refused

#### Scenario: The worktree holds nothing of it

- **WHEN** `W` is claimed for `S`
- **THEN** no file under `W` and no setting that `git config --list` reads in `W` names `S` or the claim

#### Scenario: An attached host keeps its claims apart from every drive

- **WHEN** an account's `host.toml` names the drive `d1`, a submission that names `d1` and one that names no drive are written, and `W` is claimed for `S`, then released
- **THEN** the store of the host holds the `v5.WorktreeClaimed` and the `v5.WorktreeReleased` of `W`, and has no backend; and neither `sluice_d1` nor `sluice_local` holds an event of a claim

#### Scenario: A claim through the real sluice host

- **WHEN** through the real `sluice host`, the process serving `S` claims `W` on `change/x` for `S`; `sluice submit main --no-wait` and `sluice submit main --check` run in `W`; `sluice host` stops and starts again and `sluice submit main --no-wait` runs in `W` again; then the process serving `S` submits `W` to `main` and releases its claim
- **THEN** the claim and the release are taken; each `sluice submit main --no-wait` in `W` exits `7` and queues nothing; the `--check` answers as in a worktree no submitter claims; the submitter's submission is queued; the store of the host holds one `v5.WorktreeClaimed` of `W` for `S` on `change/x`, and one `v5.WorktreeReleased` of `W` for `S` naming `released`; and the store of `local` holds no event of a claim
