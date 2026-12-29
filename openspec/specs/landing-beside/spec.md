# landing-beside Specification

## Purpose
A submission whose work no required check reads lands at once beside
the queue, with nothing run, and the combinations under test keep their
results and land with it (140, S68; record 0075; rule core.39).

## Requirements

### Requirement: Work no required check reads lands at the first round

A queued submission in no combination, whose after-submissions have
landed, SHALL land at the first round that reads it, with nothing run,
when the task runner's affected reading, under the gate at the branch's
current revision, names no required check between that revision and the
revision with the work, nor between each combination formed and not
landed, as it would land now, and that combination with the work.

#### Scenario: Docs beside two code submissions under test

- **WHEN** two code submissions are under test together on the branch
  and a session submits a change to a file no required check reads
- **THEN** the next round lands it, starts no run and takes no checkout,
  and the combination under test is still under test

#### Scenario: Read at the branch's revision

- **WHEN** a submission changes a file a required check reads
- **THEN** it takes the queue as before and carries no `beside`

#### Scenario: Mixed work

- **WHEN** a submission changes a docs file and a file a required check
  reads
- **THEN** it takes the queue whole and nothing of it lands beside

### Requirement: What never lands beside

A submission SHALL take the queue when its work changes the branch's
`.config/sluice.toml` or a setting the task runner names as its own (its
configuration, the toolchain), when the tree it makes fails the settings
check, when the branch's revision is covered by no result, or by one
whose words and revision the branch's state does not name, when that
revision has no trailer for a required check that makes files, or when the
runner reads every check as affected, as the command runner does.

#### Scenario: The policy

- **WHEN** a submission changes only `.config/sluice.toml`
- **THEN** it takes the queue

#### Scenario: A revision no result covers

- **WHEN** the branch was moved by something other than sluice and a
  submission changes only docs
- **THEN** it takes the queue

#### Scenario: State that names no covering result

- **WHEN** the branch's records say its revision is covered, naming no
  result, and a submission changes only docs
- **THEN** it takes the queue and lands through it, and the next docs
  submission after that landing lands beside, covered by the result at
  that landing

#### Scenario: A runner that reads every check

- **WHEN** the branch's runner is the command runner
- **THEN** no submission lands beside the queue

#### Scenario: A missing trailer

- **WHEN** `main` pushes its runs' files, its newest commit has no trailer
  for `cli:build`, and a submission changes only docs
- **THEN** it takes the queue, and the next docs submission after its
  landing lands beside

#### Scenario: The reading fails

- **WHEN** the task runner cannot answer its affected reading
- **THEN** the submission takes the queue and the round goes on

#### Scenario: A tree that fails the settings check

- **WHEN** a submission that no required check reads breaks the workflow
  a pool of the policy names
- **THEN** it takes the queue

### Requirement: A landing covers its revision only under the gate its result was judged by

A landing through the queue SHALL leave the branch's revision covered by
its result only where the revision it landed onto carries the same gate,
and the result's runs hold a result for every check on every system that
gate requires. Any other such landing SHALL leave the revision covered
by no result
(`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`).

#### Scenario: A landing that changes the gate

- **WHEN** a submission that adds a check to the branch's `require`
  lands, and a session then submits a change only to docs
- **THEN** the docs take the queue, the revision covered by no result

#### Scenario: The combination behind a landing that changed the gate

- **WHEN** the combination formed behind that landing, before it
  landed, lands in turn with its run of the added check, and a session
  then submits a change only to docs
- **THEN** the docs land beside, covered by that combination's result
  (`a_combination_behind_a_landing_that_adds_a_check_runs_it_before_it_lands`
  in `crates/sluice-conformance/tests/conformance/verdicts.rs`)

### Requirement: A combination under test keeps its result and lands with the work

A combination formed before a landing beside SHALL keep its runs, keys
and result, never be formed or tested again for that work, and land
from the revision the landing beside made, one commit per submission,
its tree the tested tree with the work landed beside it.

#### Scenario: The combination lands carrying the docs

- **WHEN** docs land beside a combination under test, and the
  combination passes
- **THEN** it lands with no run started again, its first commit's
  parent is the docs' landing and its tree holds both the docs and the
  code

#### Scenario: Two landings beside in a row

- **WHEN** two docs submissions land beside one combination under test
- **THEN** the combination lands carrying both

#### Scenario: A combination named on the new revision

- **WHEN** a combination formed before a landing beside is shown
- **THEN** it is named as the revision the landing made extended by its
  submissions

### Requirement: Work that waits says which submission it waits behind

A submission whose work a formed combination's checks would read, or
that does not merge cleanly with the work of a submission ahead of it,
SHALL take the queue, and `sluice status` and a waiting submit SHALL say
"waits behind #<n>: its checks read this change" or "conflicts with
#<n>'s work"; its JSON SHALL carry `beside: {behind: <n>, why: "read"}`
or `why: "conflict"`.

#### Scenario: A combination's checks would read it

- **WHEN** a combination under test adds a check that reads the docs,
  and a session submits a docs change
- **THEN** the docs submission takes the queue, behind that
  combination's newest submission, with `why: "read"`

#### Scenario: A conflict with a submission ahead

- **WHEN** a docs submission edits a file the second submission under
  test also edits
- **THEN** it waits behind that submission with `why: "conflict"`, and
  is formed on that submission's work as any submission is, a conflict
  found there removing it as a conflict

### Requirement: A group's leading heads land beside in order

Of several heads submitted as one act, the leading heads that each
qualify SHALL land beside the queue in the act's order; from the first
that does not, every head SHALL take the queue.

#### Scenario: Two docs heads

- **WHEN** a group submit gives two heads, each changing only docs
- **THEN** both land beside the queue in one round, in the act's order

#### Scenario: Docs after code

- **WHEN** a group submit gives a code head, then a docs head
- **THEN** both take the queue

### Requirement: Landing beside is a landing

A landing beside SHALL move the branch only from the revision read,
on a branch on its remote by a leased push, made only by the instance
advancing the branch; a move refused SHALL be reported and the
submission read again at the next round. No signer is asked.

#### Scenario: The branch moved before the landing

- **WHEN** the branch moves between the round's decision and its
  landing beside
- **THEN** the landing is refused and recorded, and the submission is
  queued and read again

### Requirement: The outcome says it landed beside the queue

The outcome of a landing beside SHALL be `landed`, delivered as any
outcome is; `sluice submit`, `sluice wait` and the notice SHALL say
"landed as <rev> beside the queue: no required check reads its
changes", and their JSON SHALL carry `beside: true`. A pull request's
`sluice` check SHALL succeed, titled "landed as <rev> beside the queue".

#### Scenario: The waiting submit's words

- **WHEN** a waiting submit's submission lands beside the queue
- **THEN** it prints "landed as <rev> beside the queue: no required
  check reads its changes" and exits 0

#### Scenario: JSON

- **WHEN** `sluice wait <id> --json` reports a submission landed beside
  the queue
- **THEN** its document has `"state": "landed"` and `"beside": true`

#### Scenario: The notice

- **WHEN** the outcome is pushed to its session
- **THEN** the notice reads "[sluice] #<id> landed on <branch> as <rev>
  beside the queue: no required check reads its changes."

### Requirement: A landing beside's result reads as passed with nothing run

A landing beside's commit SHALL carry `Sluice-Submission`,
`Sluice-From` and `Sluice-Judged-At` as any landing's does and no
`Sluice-Tested`, and its `Sluice-Result` SHALL open with `passed (0 run,
0 replayed) beside the queue: no required check reads its changes`. A
landing through the queue SHALL carry `Sluice-Tested` too (23, 140; record 0083).

#### Scenario: A reader of the head reads it as passed

- **WHEN** `git log -1 --format='%(trailers:key=Sluice-Result,valueonly)'`
  reads the branch's head after a landing beside
- **THEN** it prints one line whose first word is `passed`, and
  `%(trailers:key=Sluice-Tested,valueonly)` prints nothing

#### Scenario: A combination lands after a landing beside

- **WHEN** docs land beside a combination under test, and the
  combination then passes and lands as `M`
- **THEN** `M`'s commit carries `Sluice-Tested` naming its combination
  and its own `passed` result, as before

### Requirement: A landing beside names the result that covers it

After those words, a landing beside's `Sluice-Result` SHALL say `;
covered by the result at <revision>, <words>`, where `<revision>` is, in
full, the branch's revision that the result covering the branch's
revision landed as, and `<words>` is that landing's own `Sluice-Result`.
A landing beside after a landing beside SHALL name the same covering
result (23, 70, 140; record 0083).

#### Scenario: Docs landed beside after a tested landing

- **WHEN** a code submission lands through the queue as `L`, its
  `Sluice-Result` `passed (2 run, 0 replayed)`, and a session then
  submits a change to a file no required check reads, which lands beside
  the queue
- **THEN** the docs' landing commit has no `Sluice-Tested`, and its
  `Sluice-Result` is `passed (0 run, 0 replayed) beside the queue: no
  required check reads its changes; covered by the result at <L in
  full>, passed (2 run, 0 replayed)`

#### Scenario: Two landings beside in a row

- **WHEN** two docs submissions land beside the queue one after the
  other on a branch whose last landing through the queue is `L`
- **THEN** both landing commits are covered by the result at `L`, and
  the second's `Sluice-Result` names no revision of the first, which its
  `Sluice-Judged-At` names where they landed in two pushes

#### Scenario: Covered by a combination that landed after a landing beside

- **WHEN** docs land beside a combination under test, the combination
  then passes and lands as `M`, and another docs submission then lands
  beside
- **THEN** the later docs' commit is covered by the result at `M`, with
  `M`'s own words

### Requirement: A request landed beside names the result that covers it

A pull request's `sluice` check's summary and its report SHALL say the
request landed beside the queue with no check run because no required
check reads its changes, and name the result that covers it, by its
revision and its words, as the landing commit does. The report SHALL be
the check's text and the request's one comment, as any result's report
is, with no row; no check per required check SHALL be posted for it
(118).

#### Scenario: The request's check names the covering result

- **WHEN** a pull request's submission lands beside the queue on `main`
  as `D`, covered by the result at `L`, `passed (141 run, 0 replayed)`
- **THEN** its `sluice` check succeeds, titled "landed as <D short>
  beside the queue", with the summary "Landed on main as `<D short>`
  beside the queue, with no check run: no required check reads its
  changes. Covered by the result at `<L short>`, passed (141 run, 0
  replayed).", its text and the request's comment are the report, whose
  head reads "sluice: landed on main as <D short> with no check run: no
  required check reads its changes" followed by "Covered by the result
  at `<L short>`, passed (141 run, 0 replayed).", `<L short>` linked to
  its commit, with no row, and no check is posted on its head for any
  required check

#### Scenario: A request's earlier report is brought up to date

- **WHEN** a request whose earlier head was blamed, its report comment
  saying so, gets a new head that changes only docs, and that head
  lands beside the queue
- **THEN** the same comment is edited to the landing beside's report,
  and no second comment is posted

### Requirement: Work lands beside a manual branch only once approved

On a branch whose policy is `"manual"`, a submission whose work no
required check reads SHALL land beside the queue only once as many
approvals that the gate counts as it asks for name its head. Until then
it SHALL wait, as every submission to that branch waits, and land
nothing.

#### Scenario: Docs on a manual branch with no approval

- **WHEN** `main`'s policy is `"manual"` and a session submits a change
  to a file no required check reads, with no approval of its head
- **THEN** the next round lands nothing of it, starts no run, and
  `sluice status main` says it waits for an approval of its head

#### Scenario: Docs on a manual branch once approved

- **WHEN** that submission's head is approved by one of `main`'s
  approvers
- **THEN** the next round lands it beside the queue, with nothing run

#### Scenario: Docs on a branch that asks for two approvals

- **WHEN** `main` writes `approvals = 2` and the head of a submission
  that no required check reads is approved by one of `main`'s approvers
- **THEN** the next round lands nothing of it, and once a second of
  `main`'s approvers approves its head, the round after lands it beside
  the queue, with nothing run

### Requirement: A combination stands while git fails for a while

Where git fails to merge the work landed beside a combination with it, the
combination SHALL stand with its runs, land nothing, and be tried again at
each round. Once git has failed so for ten minutes, the combination SHALL be
formed again. A conflict SHALL have it formed again at once.

#### Scenario: A disk that is full for a moment

- **WHEN** work landed beside a combination under test, and git fails to
  merge the two for less than ten minutes
- **THEN** the combination lands with the runs that it has
  (`a_combination_stands_while_git_fails_for_a_while` in
  `crates/sluice-conformance/tests/conformance/beside.rs`)
