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

The round that lands on `<base>` SHALL then submit `<base>` by name to
each branch that follows it and that the host holds, at the revision
the landing made: a take. A take SHALL be recorded as a submission by
name of `<base>`: `from.head` and `from.worktree` `<base>`, `from.agent`
`<base>`, `from.host` the host that landed, its head the landing's
revision.

#### Scenario: A landing on main is taken into a bolt

- **WHEN** `bolt/x` follows `main` and holds a landing of its own that `main` lacks, and submission 4 lands on `main` at revision `R`
- **THEN** `sluice status bolt/x --json` lists a queued submission whose head is `R` and whose `from` is `{"agent": "main", "worktree": "main", "head": "main", "host": <this host>}`

#### Scenario: Two following branches each take the landing

- **WHEN** `bolt/x` and `bolt/y` follow `main`, each with a landing of its own, and a submission lands on `main` at `R`
- **THEN** each of `bolt/x` and `bolt/y` holds one queued take of `R`

#### Scenario: A removed branch takes nothing

- **WHEN** `bolt/x` followed `main` and was removed with `sluice branch delete bolt/x --into main`, and a submission then lands on `main`
- **THEN** `bolt/x`'s records gain no submission

### Requirement: A take is owed until it is written

The write that records a landing on `<base>` SHALL record in
`<base>`'s records each take the landing owes. A take SHALL leave
`<base>`'s records once it is written to its branch's records. A round
of `<base>` that finds a take owed SHALL write it before it forms
anything, once, so a round that stopped between the two writes leaves
no take unmade and none made twice.

#### Scenario: A round that stopped before its take

- **WHEN** a round lands on `main` at `R`, `bolt/x` follows `main`, and the round stops after its write of the landing and before its write of the take
- **THEN** the next round of `main` writes the take of `R` into `bolt/x`'s records, and `bolt/x` holds exactly one take of `R`

### Requirement: A take asks no remote

Making a take SHALL ask no remote: its head is the revision the landing
made, and the branch's revision is the last landing its records hold. A
round of the following branch whose only new combination or landing is
a take's SHALL ask no remote: it forms the take on the branch as the
host holds it, and pushes the take's landing leased on that revision.

#### Scenario: A take formed and landed with no ask

- **WHEN** `main` and `bolt/x` are kept on `origin`, `bolt/x` follows `main` and holds a landing of its own, a submission lands on `main`, and the rounds of `bolt/x` then form its take, pass its checks and land it
- **THEN** `origin` was asked only by `main`'s landing, and `bolt/x` was pushed once, from the revision its records held before the take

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

### Requirement: No take is made into a branch its base already holds

No take SHALL be made into a branch whose revision the base's new
revision contains, since the branch holds no work the base lacks.

#### Scenario: A bolt that landed into main

- **WHEN** `bolt/x` landed into `main`, and another submission then lands on `main`
- **THEN** `bolt/x` gains no take, and `sluice branch delete bolt/x --into main` deletes it

#### Scenario: A bolt with no landing of its own

- **WHEN** `bolt/x` was made from `main` and nothing has landed on it, and a submission lands on `main`
- **THEN** `bolt/x` gains no take

### Requirement: A take waits while its branch is submitted to its base

A take SHALL wait, formed into no combination, while a submission of
its own branch's work to the base, by name or from a worktree on the
branch, is in the base's queue. When that submission lands, the take
SHALL be withdrawn `by` `landing`. When it leaves the queue any other
way, the take SHALL be formed.

#### Scenario: The bolt lands into main while its take waits

- **WHEN** submission 9, `bolt/x` by name, is under test on `main`, submission 8 lands on `main` ahead of it, and then 9 lands
- **THEN** `bolt/x`'s take of 8's landing waited, formed into no combination, and was withdrawn `by` `landing` when 9 landed, and `bolt/x` was not moved

#### Scenario: The bolt is blamed on main

- **WHEN** submission 9, `bolt/x` by name, is blamed on `main` while `bolt/x`'s take of `main` waits
- **THEN** the next round of `bolt/x` forms the take

### Requirement: A round withdraws the takes its base holds a landing of

A round of a branch that follows a base SHALL withdraw each take of the
base still queued or waiting `by` `landing` where the base's revision
holds a landing of the branch: its last landing, or the revision its
operator last accepted, where that is the revision every read of the
branch must contain. The revision sluice made the branch at is no
landing of it, and SHALL withdraw no take, though the base holds it.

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
combination's runs do, and wait for room where the bound is reached.

#### Scenario: A take at the host's bound

- **WHEN** the host has no room for a run, and `bolt/x` takes a landing on `main`
- **THEN** the take's combination is formed and its run waits for room, and the run starts once the host has room

### Requirement: The gate counts a landing's remote calls with takes on

Each branch's gate SHALL count, over the fakes, the remote calls of a
landing with takes on: no ask beyond the landing's own, one push for
each take that lands, and one ask for each refused lease. The host's
count under load SHALL hold a following branch, and the landing at its
end SHALL make no call beyond its own for the take.

#### Scenario: Three following branches

- **WHEN** `main`, `bolt/a`, `bolt/b` and `bolt/c` are kept on `origin`, each bolt follows `main` with a landing of its own, a submission lands on `main`, and each take then lands
- **THEN** the remote was asked only by `main`'s landing, and four pushes were made: `main`'s and one for each bolt

#### Scenario: One refused lease

- **WHEN** the same holds, and `bolt/b` was moved on `origin` before its take's push
- **THEN** one more ask was made, and `bolt/b`'s take landed with one more push

#### Scenario: Under load

- **WHEN** the host's count under load runs with a bolt that follows `main` and holds a landing of its own, and its runs end
- **THEN** the landing on `main` and the bolt's take make no fetch beyond the landing's own
