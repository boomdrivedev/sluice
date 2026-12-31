# worktrunk-submit Specification

## Purpose
What `wt submit`, worktrunk's front door to sluice, does beyond `sluice submit`: it removes a landed worktree, it follows or answers with a standing submission when run again rather than submitting again, and it waits under its own `--timeout` (C.5, worktrunk; 25; 124; record 0065).

## Requirements

### Requirement: A submission stands at the revision a submit would send

A worktree's submission to a branch SHALL stand when it is the worktree's last submission to that branch, it is of the revision a submit from that worktree would send now, and it is queued, waiting, under test, passed, landing or landed. That revision SHALL be the worktree's head, or, in a worktree that has checked out a branch sluice lands on, the remote's revision of that branch (124). `wt submit` SHALL read it from sluice's status of the worktree.

#### Scenario: A worktree on a branch sluice lands on, its copy behind

- **WHEN** a worktree that has checked out `bolt/x`, which sluice lands on and keeps on `origin`, submitted `bolt/x` to `main` with `--no-wait` at origin's revision while this host's copy of `bolt/x` is behind it, and `wt submit main --timeout 9m --json` runs there with that submission still queued
- **THEN** no new submission is made, the first is not withdrawn, and the command follows it

### Requirement: A run that cannot read what stands submits nothing

Where sluice gives no answer `wt submit` can read of what stands, a run that would submit SHALL submit nothing and exit 3 with sluice's words, since a submit at the revision standing would withdraw it (67).

#### Scenario: sluice's answer cannot be read

- **WHEN** `sluice submit main --status --json` fails in the worktree with an error other than nothing submitted, and `wt submit main --timeout 9m` runs there
- **THEN** it exits 3 with sluice's words, and nothing is submitted or withdrawn

### Requirement: A run again follows a standing submission

Where a submission stands, `wt submit <branch>` SHALL submit nothing and withdraw nothing. It SHALL follow that submission as `sluice wait <branch>` does, with that wait's output and exits, and SHALL remove the worktree when it lands (C.5, worktrunk).

#### Scenario: Submitted without waiting, then run again

- **WHEN** an agent ran `wt submit main --no-wait --json` and got submission `<id>`, and then runs `wt submit main` in the same worktree with nothing committed since
- **THEN** no new submission is made, `<id>` is not withdrawn, the command runs rounds until `<id>` lands, prints `passed · landed as <rev>`, releases the worktree, removes it, and exits 0

#### Scenario: Already landed

- **WHEN** the worktree's submission `<id>` landed after a `--no-wait` submit, and `wt submit main` runs in that worktree
- **THEN** it runs no round, releases the worktree, removes it, and exits 0

#### Scenario: Landed, kept

- **WHEN** the worktree's submission `<id>` landed, and `wt submit main --no-remove` runs in that worktree
- **THEN** it exits 0, and the worktree stays and is not released

### Requirement: A no-wait run again answers with the standing submission

Where a submission stands, `wt submit <branch> --no-wait` SHALL submit nothing, withdraw nothing and remove nothing. It SHALL print what `wt submit <branch> --status` prints of that submission, under `--json` its record, and exit 0.

#### Scenario: Submitted twice without waiting

- **WHEN** an agent ran `wt submit main --no-wait --json` and got submission `<id>`, and runs `wt submit main --no-wait --json` again with nothing committed since
- **THEN** it exits 0 and prints the record of `<id>`, still queued, and `sluice status main` lists one submission from that worktree

#### Scenario: Landed, then a no-wait run again

- **WHEN** the worktree's submission `<id>` landed, and `wt submit main --no-wait --json` runs there
- **THEN** it exits 0, prints the record of `<id>` with `state` `landed`, and the worktree stays

### Requirement: Only a new head submits again where a submission stands

Where a submission stands, a `wt submit <branch>` that names `--after` or `--priority` SHALL submit nothing, exit 64, and say that the submission stands at this revision and that `sluice amend <id>` changes its place in the queue.

#### Scenario: Run again with --after

- **WHEN** a worktree's submission `<id>` is queued, and `wt submit main --no-wait --after 7` runs there with nothing committed since
- **THEN** it exits 64, `<id>` stays queued and is not withdrawn, and the message names `sluice amend <id>`

### Requirement: wt submit waits under its own time limit

`wt submit <branch> --timeout <duration>` SHALL wait at most that long, wherever it waits, following a standing submission or the one it makes. Once the limit passes with the submission undecided, it SHALL exit 5, print what `sluice wait <branch> --timeout <duration>` prints, the submission's record under `--json`, and remove nothing. `--timeout` takes what `sluice wait --timeout` takes, and is refused with exit 64 on a run that does not wait.

#### Scenario: Blamed while followed

- **WHEN** the standing submission is blamed for a failure while `wt submit main --timeout 9m` follows it
- **THEN** it exits 1 as `sluice wait` does, and the worktree stays

#### Scenario: With --no-wait

- **WHEN** `wt submit main --no-wait --timeout 9m` runs
- **THEN** it exits 64, saying `--timeout` is for a run that waits, and nothing is submitted

### Requirement: A first submit under a time limit submits and then waits

Where no submission stands, `wt submit <branch> --timeout <duration>` SHALL submit as `sluice submit <branch> --no-wait` does and then follow the new submission under that limit. Where that submit fails, it SHALL end with the submit's output and exit and wait for nothing. Under `--json`, its standard output SHALL be one document, the wait's.

#### Scenario: First submit under a time limit, then landed

- **WHEN** a worktree has never submitted to `main`, its check takes a minute, and the agent runs `wt submit main --timeout 2s --json`, then again once that exits
- **THEN** the first run makes one submission, exits 5 and prints only that submission's record with `state` `queued` or `testing`, the worktree stays, and a later run makes no new submission, exits 0 once it lands, and the worktree is gone

### Requirement: A new head, or a decided submission, is submitted again

`wt submit <branch>` SHALL submit as `sluice submit <branch>` does when the revision a submit from the worktree would send is not that of its last submission to the branch, or that submission failed, conflicted or was withdrawn, or the worktree has none (54, 67).

#### Scenario: A new commit

- **WHEN** a worktree's submission `<one>` is queued, the agent commits again, and `wt submit main --no-wait --json` runs
- **THEN** a new submission is made and `<one>` is withdrawn

#### Scenario: Blamed, the same head submitted again

- **WHEN** a worktree's submission was blamed, and `wt submit main` runs again with nothing committed since
- **THEN** a new submission of the same head is made and tested

### Requirement: A pull request stands while it is open and ready at the revision a submit would send
On a branch that takes pull requests, on every host (137), the worktree's
submission SHALL stand while its pull request is open, out of draft, offered
or approved, and at the revision a submit would send, taken in yet or not,
and once it landed there. `wt submit <branch>` run again SHALL follow it as
`sluice wait <branch>` does, and under `--no-wait` answer with it. A draft,
another head, one with no word, or one sent back SHALL be submitted.

#### Scenario: Waiting for a review, run again under a time limit

- **WHEN** an agent's `wt submit main --no-wait` opened pull request `<n>`, which waits for a review, and the agent runs `wt submit main --timeout 2s --json`
- **THEN** nothing is pushed and the pull request is not edited, the command exits 5, and it prints `pull_request` `<n>`, `branch` and `state` `waiting: needs 1 review`

#### Scenario: Waiting for a review, run again without waiting

- **WHEN** an agent's pull request `<n>` waits for a review, and the agent runs `wt submit main --no-wait --json` with nothing committed since
- **THEN** nothing is pushed and the pull request is not edited, the command exits 0, and it prints `pull_request` `<n>` with its `state`

#### Scenario: Sent back as a draft

- **WHEN** an agent's pull request was blamed and marked a draft, and the agent runs `wt submit main` with nothing committed since
- **THEN** the pull request is marked ready for review at that head, as a submit does

#### Scenario: Run again before the other host takes it in again

- **WHEN** a `wt submit main --no-wait` on host A marked `<n>` ready after B sent it back, B has not taken it in again, and the agent runs `wt submit main --timeout 2s --json` on A with nothing committed since
- **THEN** nothing is pushed and `<n>` is not marked again, the command exits 5, and it prints `pull_request` `<n>` with `state` `waiting to be taken in by b`

#### Scenario: Offered since the other host looked

- **WHEN** B's check on `<n>`, a request opened by hand, reads `waiting: needs a submit or an approval`, a `wt submit main --no-wait` on A offers that head, and the agent runs `wt submit main --no-wait --json` on A again before B's next pass
- **THEN** nothing is offered or pushed again, and it prints `pull_request` `<n>` with `state` `waiting to be taken in by b`

#### Scenario: Withdrawn where GitHub refuses the draft

- **WHEN** the submission of a request that `wt submit` opened was withdrawn, GitHub would not mark the request a draft, its check on the host that leads reads `waiting: the next submit`, and the agent runs `wt submit main --no-wait` there with nothing committed since
- **THEN** the head is offered again

#### Scenario: Held on the other host, and out of draft with no word

- **WHEN** B's check on `<n>`, a request that `wt submit` on A opened, reads `waiting: the next submit`, `<n>` is out of draft because GitHub refused the draft of a withdrawn request, or because a person marked a withdrawn request or a new head ready, and the agent runs `wt submit main --no-wait` on A with nothing committed since, before B's next pass
- **THEN** the head is offered again

#### Scenario: Opened by hand, then submitted

- **WHEN** a person opened a ready pull request from the worktree's branch, no submit offered its head, and an agent runs `wt submit main --no-wait` with nothing committed since
- **THEN** the head is offered in the agent's name, and the next round submits it once its conditions hold

### Requirement: A worktree is removed only on its own landing

`wt submit` SHALL remove a worktree only when sluice records the worktree's last submission to the branch as landed and of the revision a submit from the worktree would send now, after `sluice release` in it succeeded, and only where it waited, `--no-remove` is not given and worktrunk's `[merge] remove` is not false; a run that follows a submission SHALL remove on the same terms as a waiting submit (C.4; 25).

#### Scenario: A commit made while followed

- **WHEN** `wt submit main --timeout 9m` follows submission `<id>`, and the agent commits in the worktree before `<id>` lands
- **THEN** when `<id>` lands the command exits 0, says sluice records no landing of the worktree's head, and the worktree stays

### Requirement: A pull request sent back stands nowhere on any host

On a branch that takes pull requests, a pull request sent back, failed or in conflict, or held for the next submit, SHALL stand nowhere, as a failed submission does, whichever host sent it back (67, 120, 137); on a host that does not take the branch's requests in, sluice's check on its head SHALL say which.

#### Scenario: Sent back as a draft on another host

- **WHEN** host B takes main's pull requests in, B blamed the agent's pull request `<n>` and marked it a draft, its `sluice` check saying `waiting: the next submit` and GitHub keeping that check completed and failed, and the agent runs `wt submit main --no-wait --json` on host A with nothing committed since
- **THEN** `<n>` is marked ready for review at that head, the command exits 0 and prints `pull_request` `<n>` with `state` `waiting to be taken in by b`, and B's next pass takes `<n>` in again at that head

### Requirement: wt submit asks sluice host in its own process

`wt submit` SHALL ask `sluice host` on its socket, in its own process, each thing it asked by starting `sluice`: what stands, a submit, a wait and a release. Its output and its exit SHALL be those of the `sluice` command it asks as. It SHALL start no `sluice`. (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`, `wt-submit-is-sluice-submit-and-removes-the-worktree-on-landing@96ff9eeebca7`)

#### Scenario: A waiting submit that lands

- **WHEN** `sluice host` serves the repository, and `wt submit main --timeout 9m --json` runs in a worktree whose submission then lands
- **THEN** it prints what `sluice submit main --no-wait --json` and `sluice wait` print, exits 0, and removes the worktree

#### Scenario: A run again while the submission waits

- **WHEN** a submission of the worktree's head stands on `main`, and `wt submit main --timeout 9m` runs there and times out
- **THEN** it exits 5 as `sluice wait` does, and no `sluice` is started

### Requirement: wt submit reads worktrunk's setting from its file

`wt submit` SHALL read worktrunk's `[merge] remove` from worktrunk's user config file: `$XDG_CONFIG_HOME/worktrunk/config.toml`, else `~/.config/worktrunk/config.toml`. Where the file or the key is missing or cannot be read, it SHALL remove, as worktrunk does. It SHALL start no `wt` to read it.

#### Scenario: Removal turned off

- **WHEN** worktrunk's user config file holds `[merge]` with `remove = false`, and a waiting `wt submit main` lands
- **THEN** the worktree stays, and no `wt` is started

#### Scenario: No config file

- **WHEN** worktrunk's user config file does not exist, and a waiting `wt submit main` lands
- **THEN** the worktree is removed with `wt remove`, and no other `wt` is started
