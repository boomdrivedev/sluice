# following-branches Specification

## Purpose
Keeps each branch that sluice made from another current with that base:
after each landing on the base, sluice takes it into each branch that
follows it, through that branch's own queue and gate, with no agent and
no call to a remote beyond the landing's own
(`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

## Requirements

### Requirement: A branch sluice makes from another follows it

`sluice branch create <branch> --from <base>` SHALL record `<base>` in
`<branch>`'s records as the branch it was made from, and `<branch>`
SHALL then follow `<base>`. A branch made again from another base SHALL
follow that one. `sluice status <branch> --json` SHALL give `follows`,
`<base>`, for a branch that follows one, and no `follows` for any other
branch.

#### Scenario: A bolt made from main follows main

- **WHEN** `sluice branch create bolt/x --from main` runs and `sluice status bolt/x --json` then runs
- **THEN** the status document gives `"follows": "main"`

#### Scenario: A branch sluice never made follows nothing

- **WHEN** `sluice status main --json` runs on a repository whose `main` sluice did not make
- **THEN** the status document gives no `follows`

#### Scenario: Made again from another base

- **WHEN** `bolt/x` was made from `main`, removed into `main`, and made again with `sluice branch create bolt/x --from release`
- **THEN** `sluice status bolt/x --json` gives `"follows": "release"`

### Requirement: A branch's policy can say it follows no base

`follow_base = false` in the `[branches."<pattern>"]` table that gives
a branch its gate, in the policy at the branch's current revision,
SHALL make the branch follow no base: no take is made into it and its
status gives no `follows`. A table with no `follow_base` SHALL follow
its base. A `follow_base` that is not a boolean SHALL be refused as any
key of the table that holds a wrong type is.

#### Scenario: A bolt whose policy opts out

- **WHEN** `bolt/x` was made from `main`, the policy at `bolt/x`'s revision gives `[branches."bolt/*"]` `follow_base = false`, and a submission lands on `main`
- **THEN** `bolt/x`'s records hold no new submission, and `sluice status bolt/x --json` gives no `follows`

#### Scenario: A wrong type is refused

- **WHEN** the policy gives `[branches."bolt/*"]` `follow_base = "no"`
- **THEN** sluice refuses the policy, naming `follow_base` and its line

### Requirement: Each landing on a base is taken into each branch that follows it

A landing on `<base>` SHALL wake each branch that follows it, and that
branch's own round, on the host that leads it, SHALL submit `<base>` to
the branch by name at the revision the landing made: a take. A landing
SHALL write in no branch but its own. A take SHALL be recorded as a
submission by name of `<base>`: `from.head` and `from.worktree`
`<base>`, `from.agent` `<base>`, `from.host` the host that made the
take, its head the landing's revision, its policy `auto`.

#### Scenario: A landing on main is taken into a bolt

- **WHEN** `bolt/x` follows `main` and holds a landing of its own that
  `main` lacks, and submission 4 lands on `main` at revision `R`
- **THEN** `sluice status bolt/x --json` lists a queued submission whose
  head is `R` and whose `from` is `{"agent": "main", "worktree": "main",
  "head": "main", "host": <this host>}`

#### Scenario: Two following branches each take the landing

- **WHEN** `bolt/x` and `bolt/y` follow `main`, each with a landing of
  its own, and a submission lands on `main` at `R`
- **THEN** each of `bolt/x` and `bolt/y` holds one queued take of `R`

#### Scenario: A removed branch takes nothing

- **WHEN** `bolt/x` followed `main` and was removed with `sluice branch
  delete bolt/x --into main`, and a submission then lands on `main`
- **THEN** `bolt/x`'s records gain no submission

### Requirement: A take asks no remote where the clone holds the landing

Making a take SHALL ask no remote where the clone holds the revision
that the landing made, and SHALL fetch the base once where it does not.
A round of the following branch whose only new combination or landing is
a take's SHALL ask no remote: it forms the take on the branch as the
host holds it, and pushes the take's landing leased on that revision.

#### Scenario: A take formed and landed with no ask

- **WHEN** `main` and `bolt/x` are kept on `origin`, `bolt/x` follows
  `main` and holds a landing of its own, a submission lands on `main`,
  and the rounds of `bolt/x` on the same clone then form its take, pass
  its checks and land it
- **THEN** `origin` was asked only by `main`'s landing, and `bolt/x` was
  pushed once, from the revision its records held before the take

### Requirement: A take whose lease is refused asks once and forms again

Where the push of a take's landing is refused because the remote holds
the branch at another revision, the round SHALL ask the branch's remote
once, put the take back in the queue, and form it again on the branch
as that ask brought it. A revision that lacks the branch's last landing
SHALL hold the branch, as any read of it does.

#### Scenario: A person pushed to the bolt

- **WHEN** a person pushed `bolt/x` on `origin` to `S`, which holds `bolt/x`'s last landing, and the push of `bolt/x`'s take is refused
- **THEN** the round asks `origin` once, the take is formed again on `S`, and it lands with a push leased on `S`

### Requirement: A take goes through its branch's own queue and gate

A take SHALL be formed in its branch's queue behind the submissions
queued there before it, run the checks its branch's policy requires,
and land only on a result that lets it, as any submission. No agent
SHALL be told of it, and nothing of it SHALL be delivered.

#### Scenario: The bolt's own gate judges the take

- **WHEN** the policy at `bolt/x`'s revision requires `#gate` for `bolt/*` and `main`'s requires `#check-static`, and `bolt/x` takes a landing on `main`
- **THEN** the take's combination runs `#gate`, and it lands on `bolt/x` only once `#gate` passes

### Requirement: A branch holds one take under test and one waiting

A branch SHALL hold at most one take of its base under test and at most
one waiting. A take SHALL be formed into no combination while another
take of the same base is ahead of it in the branch's queue. A new take
SHALL withdraw the waiting take `by` `resubmission` and SHALL leave the
take under test as it is.

#### Scenario: A third landing replaces the waiting take

- **WHEN** take 5 of `main` at `R1` is under test on `bolt/x`, `main` lands at `R2` and then at `R3`
- **THEN** the take of `R2` is withdrawn `by` `resubmission`, the take of `R3` waits, formed into no combination, and take 5 stays under test

#### Scenario: The waiting take is formed once the one ahead leaves

- **WHEN** take 5 lands on `bolt/x` while the take of `R3` waits
- **THEN** the next round of `bolt/x` forms the take of `R3` on take 5's landing

### Requirement: A branch whose work its base holds is over

A branch SHALL be over for its base where the base's revision contains
the branch's last landing of its own, or the revision its operator
accepted since, each commit of the branch that the base lacks is the
landing of a take of that base made after it, and merging the branch
into the base changes no file. sluice SHALL read it from its records and
from git, asking no remote. A branch that has landed nothing of its own
since sluice made it SHALL NOT be over.

#### Scenario: Two merge bases

- **WHEN** `main` took `bolt/x`'s landing in while `bolt/x`'s take of `main` was under test, and that take then landed on `bolt/x`
- **THEN** `bolt/x` is over for `main`, though it differs from each of their two merge bases

#### Scenario: Made again

- **WHEN** `bolt/x` was removed once over, was made again from `main`, and holds a take of `main` and no landing of its own
- **THEN** `bolt/x` is not over, and it follows `main`

### Requirement: No take is made into a branch whose work its base holds

No take SHALL be made into a branch whose revision the base's new
revision contains, nor into a branch that is over for the base, since
neither holds work the base lacks.

#### Scenario: A bolt that landed into main

- **WHEN** `bolt/x` landed into `main`, and another submission then lands on `main`
- **THEN** `bolt/x` gains no take, and `sluice branch delete bolt/x --into main` deletes it

#### Scenario: A take landed on the bolt after the bolt landed

- **WHEN** `main` holds `bolt/x`'s last landing of its own, a take of `main` then landed on `bolt/x`, and another submission lands on `main`
- **THEN** `bolt/x` gains no take, and `sluice branch delete bolt/x --into main` deletes it

#### Scenario: A commit of the bolt's own beside its takes

- **WHEN** the same holds, a person then pushed to `bolt/x` a commit `main` lacks, and another submission lands on `main`
- **THEN** `bolt/x` holds a take of that landing, and `sluice branch delete bolt/x --into main` exits 2 saying `bolt/x` has not landed into `main`

#### Scenario: A bolt with no landing of its own

- **WHEN** `bolt/x` was made from `main` and nothing has landed on it, and a submission lands on `main`
- **THEN** `bolt/x` gains no take

### Requirement: A take asked for into a branch that is over is refused

A submission by name of `<base>` to a branch that follows `<base>` and is
over for it SHALL be refused, exiting `2` and writing nothing. The
refusal SHALL say that the branch is over, that `<base>` holds all of its
work, and the command that makes a new branch from `<base>`. A submission
delivered again under the id of one that the branch's records hold SHALL
be given back as that one.

#### Scenario: The base submitted by name to a branch that is over

- **WHEN** `bolt/x` landed work of its own, `main` holds all of it, and `sluice submit bolt/x --head main` runs
- **THEN** it exits `2` saying `refused: bolt/x is over: main holds all of its work. Make a new branch from main: sluice branch create <branch> --from main`, and `bolt/x`'s records gain no submission

#### Scenario: The way on from a branch that is over

- **WHEN** the same submit runs with `--json`
- **THEN** its error document's `next` is `["sluice branch create <branch> --from main"]`

#### Scenario: Work of its own since

- **WHEN** another submission then lands on `bolt/x`, which `main` lacks, and `sluice submit bolt/x --head main` runs
- **THEN** the take is queued on `bolt/x`

### Requirement: A take waits while its branch is submitted to its base

A take SHALL wait, formed into no combination and landed neither in the
chain nor beside it, while a submission of its own branch to the base,
by name, from a worktree on the branch or by a pull request opened from
it, is in the base's queue. A take under test when that submission is
made SHALL go back to waiting. When that submission lands, the take
SHALL be withdrawn `by` `landing`. When it leaves the queue any other
way, the take SHALL be formed.

#### Scenario: The bolt lands into main while its take waits

- **WHEN** submission 9, `bolt/x` by name, is under test on `main`, submission 8 lands on `main` ahead of it, and then 9 lands
- **THEN** `bolt/x`'s take of 8's landing waited, formed into no combination, and was withdrawn `by` `landing` when 9 landed, and `bolt/x` was not moved

#### Scenario: The bolt is blamed on main

- **WHEN** submission 9, `bolt/x` by name, is blamed on `main` while `bolt/x`'s take of `main` waits
- **THEN** the next round of `bolt/x` forms the take

#### Scenario: The bolt is submitted by its pull request

- **WHEN** `main` takes pull requests, the one from `bolt/x` is under test on `main` as submission 9, and submission 8 lands on `main`
- **THEN** `bolt/x`'s take of 8's landing waits, whether or not a check of `bolt/x` reads it, `bolt/x` is not moved, 9 stays in the queue, and its pull request stays ready

#### Scenario: A pull request submitted while a take is open

- **WHEN** a take of `main` is queued or under test on `bolt/x`, and the pull request from `bolt/x` into `main` meets its conditions
- **THEN** the pull request is taken into `main`'s queue, and the next round of `bolt/x` leaves the take `waiting`, formed into no combination

### Requirement: A take that waits holds no other entry back

A take that waits while its branch is submitted to its base SHALL hold
no other entry of the branch back.

#### Scenario: Other work lands beside a take that waits

- **WHEN** `bolt/x`'s take of `main` waits behind the pull request from `bolt/x`, and work that no check of `bolt/x` reads and that conflicts with the take is submitted to `bolt/x`
- **THEN** the next round of `bolt/x` lands that work beside, and the take goes on waiting

### Requirement: A round withdraws the takes of a branch that is over

A round of a branch that follows a base SHALL withdraw each take of the
base still queued or waiting `by` `landing` where the branch is over for
the base. The revision sluice made the branch at is no landing of it,
and SHALL withdraw no take, though the base holds it.

#### Scenario: The bolt's landing reached main while another step held the bolt

- **WHEN** `bolt/x` holds a landing of its own and a take of `main` that waits, and submission 9, `bolt/x` by name, lands on `main` while another step holds `bolt/x`
- **THEN** the next round of `bolt/x` withdraws the take `by` `landing`

#### Scenario: A take into a bolt with no landing of its own

- **WHEN** `bolt/x` was made from `main` and nothing has landed on it, `main` moves on, and `main` is then submitted to `bolt/x` by name
- **THEN** the take is not withdrawn, and it is formed and lands on `bolt/x`

### Requirement: A take's outcome is its branch's own work

A take that conflicts, or whose combination is blamed, SHALL stay in
its branch's records as that branch's own conflicting or blamed
submission, as a submission by name's outcome stays: delivered to no
one, handed over by no inbox, and given by `sluice status`.

#### Scenario: A take that conflicts

- **WHEN** `bolt/x`'s take of `main` conflicts on `src/lib.rs`
- **THEN** `sluice status bolt/x --all --json` gives the take as `conflict` with the path `src/lib.rs`, its records hold no delivery of it, and `sluice inbox --json` hands over nothing of it

### Requirement: A take's runs are under the host's bound

A take's runs SHALL take room under the host's bound as any
combination's runs do, and wait for room where the bound is reached. A
take that sluice made and nobody waits for SHALL go last
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: A take at the host's bound

- **WHEN** the host has no room for a run, and `bolt/x` takes a landing on `main`
- **THEN** the take's combination is formed and its run waits for room, and the run starts once the host has room

### Requirement: The gate counts a landing's remote calls with takes on

Each branch's gate SHALL count, over the fakes, the remote calls of a
landing with takes on: no ask beyond the landing's own on the clone that
landed, one push for each take that lands, and one ask for each refused
lease. The host's count under load SHALL hold a following branch, and
the landing at its end SHALL make no call beyond its own for the take.

#### Scenario: Three following branches

- **WHEN** `main`, `bolt/a`, `bolt/b` and `bolt/c` are kept on `origin`,
  each bolt follows `main` with a landing of its own, a submission lands
  on `main`, and each take then lands
- **THEN** the remote was asked only by `main`'s landing, and four
  pushes were made: `main`'s and one for each bolt

#### Scenario: One refused lease

- **WHEN** the same holds, and `bolt/b` was moved on `origin` before its
  take's push
- **THEN** one more ask was made, and `bolt/b`'s take landed with one
  more push

#### Scenario: Under load

- **WHEN** the host's count under load runs with a bolt that follows
  `main` and holds a landing of its own, and its runs end
- **THEN** the landing on `main` and the bolt's take make no fetch
  beyond the landing's own

### Requirement: A resubmission the take waits behind is taken

Where the branch's own submission to `<base>` is in `<base>`'s queue, a
submission of the branch that replaces it SHALL be taken as any
resubmission is, whatever takes of `<base>` the branch holds: those
takes wait behind the branch's own submission, and SHALL go on waiting
behind the one that replaces it.

#### Scenario: A new head while the take waits

- **WHEN** submission 9, `bolt/x` by name, is under test on `main`, `bolt/x`'s take of `main` waits behind it, and `sluice submit main --head bolt/x` runs at a new revision of `bolt/x`
- **THEN** the submission is taken, 9 is withdrawn `by` `resubmission`, and the next round of `bolt/x` leaves the take `waiting`, formed into no combination

### Requirement: A stopped round leaves no take unmade

A round of a branch that follows a base SHALL read its base's last
landing from the base's records, and make the take that it lacks, once.
So a stop at any moment SHALL leave no take unmade and none made twice.

#### Scenario: A stop before the take

- **WHEN** a landing on `main` at `R` stands, `bolt/x` follows `main`,
  and `sluice host` stops before `bolt/x` holds its take
- **THEN** the next round of `bolt/x` makes the take of `R`, and
  `bolt/x` holds exactly one take of `R`
  (`a_take_is_made_once_by_its_own_branchs_round` in
  `crates/sluice-core/src/step.rs`)

### Requirement: A branch's own submission to its base is refused while a take of that base is under test

A submission to `<base>` whose work is a branch that follows `<base>`,
by name or from a worktree on the branch, SHALL be refused, exiting `2`
and writing nothing, while a take of `<base>` into the branch is under
test: from its run's start until it lands, is blamed, conflicts or is
withdrawn. The refusal SHALL name the take by number and state, and say
that the submission is taken once the take is decided
(`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).

#### Scenario: By name while the take is under test

- **WHEN** `bolt/x` follows `main`, take 5 of `main` is `testing` on `bolt/x` with its run started, and `sluice submit main --head bolt/x` runs
- **THEN** it exits `2` saying `refused: bolt/x takes main in as #5, testing: a submission of bolt/x to main is taken once #5 is decided`, and `main`'s records gain no submission

#### Scenario: From a worktree on the branch while the take is under test

- **WHEN** take 5 of `main` is `testing` on `bolt/x`, and `sluice submit main` runs in a worktree on `bolt/x`
- **THEN** it exits `2`, its refusal names `#5` as `testing`, and `main`'s records gain no submission

#### Scenario: The way on

- **WHEN** `sluice submit main --head bolt/x --json` runs while take 5 of `main` is under test on `bolt/x`
- **THEN** it exits `2` and prints `{"error":{"kind":"refused","message":"bolt/x takes main in as #5, testing: a submission of bolt/x to main is taken once #5 is decided","next":["sluice wait 5 --branch bolt/x","sluice status bolt/x"],"takes":[{"number":5,"state":"testing"}]}}`

#### Scenario: Taken once the take is decided

- **WHEN** take 5 of `main` lands on `bolt/x`, or conflicts there, and `sluice submit main --head bolt/x` then runs
- **THEN** the submission is taken into `main`'s queue

#### Scenario: A group that names a worktree on the branch

- **WHEN** take 5 of `main` is under test on `bolt/x`, and one `sluice submit main` names a worktree on `bolt/x` and a worktree on `unit/a`
- **THEN** the act exits `2`, its refusal names the worktree on `bolt/x` with `#5`, and `main`'s records gain no submission

#### Scenario: A branch that follows no base

- **WHEN** the policy at `bolt/x`'s revision gives `[branches."bolt/*"]` `follow_base = false`, `bolt/x` holds a queued submission by name of `main`, and `sluice submit main --head bolt/x` runs
- **THEN** the submission is taken into `main`'s queue

### Requirement: The refusal for a take under test lists the take in a field

Under `--json`, a submission refused for a take under test SHALL give in
`error.takes` each such take's `number`, and its `state` in the word that
`sluice status` gives it. In an act of several, each SHALL also name its
`worktree`. No other refusal SHALL have `error.takes`. The refusal's
`kind` and exit code SHALL stay those of any refusal, and a caller on the
host's socket SHALL get the same document.

#### Scenario: From a worktree and by name

- **WHEN** take 5 of `main` is `testing` on `bolt/x`, and `bolt/x` is
  submitted to `main` with `--json`, by name or from a worktree on it
- **THEN** `error.takes` is `[{"number":5,"state":"testing"}]`
  (`a_submit_while_its_take_is_open_names_the_take` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: One act of several

- **WHEN** take 5 of `main` is `testing` on `bolt/x`, and one submit to
  `main` with `--json` names worktrees on `bolt/x` and on `unit/c`
- **THEN** `error.takes` holds take 5 alone, its `worktree` the one on
  `bolt/x`

#### Scenario: A refusal of another sort

- **WHEN** a submit to `main` with `--json` names a branch that does not
  exist
- **THEN** its error is of kind `refused` and has no `takes`

### Requirement: A take that only waits for room refuses no submission

A submission of a branch to its base, by name or from a worktree on the
branch, SHALL be taken while a take of the base into the branch is queued,
waits or is formed with no run of it started. The take SHALL then wait
behind the submission.

#### Scenario: The take is queued

- **WHEN** `bolt/x` follows `main`, take 5 of `main` is queued on `bolt/x`,
  and `sluice submit main --head bolt/x` runs
- **THEN** the submission is taken into `main`'s queue, and the next round
  of `bolt/x` leaves take 5 `waiting`, formed into no combination
  (`a_branch_is_taken_at_its_base_while_its_take_is_queued` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: The take is formed and the host is full

- **WHEN** take 5 is formed into a combination that waits for room, on a
  branch with signers or without, and `bolt/x` is submitted to `main`
- **THEN** the submission is taken, and the next round of `bolt/x` drops
  the combination and starts no run of it
  (`a_take_that_waits_for_room_refuses_no_submission` in
  `crates/sluice-core/src/step.rs`)
