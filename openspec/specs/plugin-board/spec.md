# plugin-board Specification

## Purpose
The queue shown inside a Claude Code session, and a session told its own
submissions' outcomes.

## Requirements

### Requirement: The band shows the queue

In a repository with records, the board SHALL show one line above the
prompt per branch with a queue: how many submissions it holds, each
combination under test named as the branch plus its submissions with its
elapsed time against its limit, the submissions in no combination under test
as waiting, and the latest landing or blame; and SHALL show nothing while no
branch has a queue.

#### Scenario: Testing

- **WHEN** the overview shows `main` with 3 submissions, `main + #12 + #13`
  testing for 130 s of a 900 s limit, and #14 in no combination under test
- **THEN** the band reads
  `sluice main · 3 submissions · testing main+#12+#13 2m10s/15m · #14 waiting`
  followed by the latest landing or blame

### Requirement: The pane opens on /sluice

`/sluice` SHALL open a pane listing, per branch, how many submissions it
holds and how many combinations are under test; under TESTING each
combination under test with its targets and elapsed time and the
combinations formed and not running; under QUEUED the submissions with
their states; and under RECENT recent landings and blames with their log
paths.

#### Scenario: Opened

- **WHEN** the user runs `/sluice`
- **THEN** a pane opens with those sections for every branch

#### Scenario: Headed as the herdr popup is

- **WHEN** the pane shows `main` testing `#12 + #13` with `#14` queued and a
  recent blame
- **THEN** the pane shows the headings TESTING, QUEUED and RECENT, in that
  order, above those lines

### Requirement: QUEUED rows link their pull requests

Each QUEUED submission from a pull request SHALL be linked to it on
GitHub when the branch's remote, or `origin` when the overview names no
remote for the branch, is there.

#### Scenario: A pull request's submission

- **WHEN** `origin` is `git@github.com:agentplot/sluice.git` and #14 came
  from `pull/41`
- **THEN** #14's row links `PR 41` to
  `https://github.com/agentplot/sluice/pull/41`

#### Scenario: A branch that lands on another remote

- **WHEN** `main`'s remote is `upstream`, `upstream` is
  `https://github.com/agentplot/sluice.git`, `origin` is a fork on
  GitHub, and #14 came from `pull/41`
- **THEN** #14's row links `PR 41` to
  `https://github.com/agentplot/sluice/pull/41`

### Requirement: The band counts a combination's tasks

A combination under test whose tasks are recorded SHALL show in the band
how many have ended of how many and a ten-cell bar of the same, never the
tasks themselves.

#### Scenario: Testing with tasks

- **WHEN** `main + #12 + #13` has 3 of its 5 tasks ended
- **THEN** its part of the band reads
  `testing main+#12+#13 3/5 ▓▓▓▓▓▓░░░░ 2m10s/15m`

### Requirement: The pane lists a combination's tasks

A combination under test whose tasks are recorded SHALL show in the pane
how many have ended of how many with the bar, and, once its row is
pressed, below it one line per task: ended tasks in the order they ended,
then running ones, then waiting ones, each marked `✓` passed or replayed,
`✗` failed, `…` running or `·` waiting, with an ended task's time and a
running task's time since it started. The list SHALL be folded until the
row is pressed, and a second press SHALL fold it.

#### Scenario: Tasks

- **WHEN** a combination's tasks are `sluice:test` passed in 108 s,
  `sluice:e2e` running for 72 s and `core:test` waiting, and the user
  presses the combination's row
- **THEN** the pane lists `✓ sluice:test 1m48s`, `… sluice:e2e running
  1m12s` and `· core:test waiting`, in that order, under the combination

#### Scenario: Folded

- **WHEN** the pane opens on a combination with recorded tasks
- **THEN** it shows the combination's count and bar and none of its
  tasks, and a press then a second press of its row shows the tasks and
  hides them again

### Requirement: The board tells the host's user of a session's outcome

A submission is the session's when its `from.path` is the session's
worktree, or the session's own `sluice submit` or `wt submit` printed its
number or its pull request. When an overview shows a landing, blame or
conflict of one of the session's submissions that the overview before it
did not show, the board SHALL raise a toast, and SHALL raise the host's
notification for a blame.

#### Scenario: Blamed, told to the host's user

- **WHEN** the session's submission #13 is blamed for `cli:test`
- **THEN** a toast says `sluice: #13 was blamed`, and the host's
  notification is raised

#### Scenario: Another session's outcome

- **WHEN** an overview shows submission #20, not the session's, landed
- **THEN** the board raises no toast and runs no `sluice inbox`

### Requirement: A session's outcome is delivered in sluice's words

While waking is on, once the board has raised the toast for one of the
session's outcomes, it SHALL collect the session's outcomes that no way
has handed over yet by `sluice inbox --new` run in the session's
worktree, and SHALL start a turn whose text is what sluice printed, as
printed, and no turn when sluice printed nothing. The turn SHALL hold
none of the board's own words.

#### Scenario: Blamed while idle

- **WHEN** the session's submission #13 is blamed for `cli:test` outside
  any multiplexer, and `sluice inbox --new` prints `[sluice] #13 failed
  on main: cli:test. sluice wait 13 shows why.` followed by the lines
  `sluice wait 13` prints and the line naming `sluice confirm
  13:failed`
- **THEN** a toast says `sluice: #13 was blamed`, and one turn starts
  whose text is exactly what `sluice inbox --new` printed

#### Scenario: Under a multiplexer the notice has come

- **WHEN** the session's submission #13 lands, the round has pushed the
  notice into the session's pane, and `sluice inbox --new` prints
  nothing
- **THEN** a toast says `sluice: #13 landed on main`, and no turn starts

### Requirement: The toast is no delivery to the session

The toast and the notification are the host's user's and SHALL NOT be
taken as a delivery to the session.

#### Scenario: Toasted, still pending

- **WHEN** a toast has said `sluice: #13 was blamed` and the
  notification was raised, and `sluice inbox` then prints #13's notice
- **THEN** a turn starts whose text is what `sluice inbox` printed, and
  #13's outcome is not counted delivered by the toast

### Requirement: The band says when checks hold the queue back

The band and the status line SHALL add `· held back by 1 agent's
checks`, or `· held back by N agents' checks`, for each branch the
overview gives `held_by_checks`, N that number: the band on that
branch's line, the status line once. They SHALL say nothing of agents'
checks for a branch the overview gives none, SHALL test no room of their
own, and SHALL never show a check as a submission.

#### Scenario: Held back

- **WHEN** `main` has 2 combinations under test of a window of 3 and #14
  waiting, and the overview gives `main` `held_by_checks: 1`
- **THEN** `main`'s band line ends `· held back by 1 agent's checks`, and
  the status line ends with it once

#### Scenario: Held back with runs to spare

- **WHEN** `room` counts two runs of a `max` of 3, a combination's run
  holding eight of twelve cores and an agent's checks one, and the
  overview gives `main` `held_by_checks: 1`
- **THEN** `main`'s band line ends `· held back by 1 agent's checks`

#### Scenario: Room to spare

- **WHEN** an agent's checks are running, `room` counts three runs of a
  `max` of 3, and the overview gives no branch `held_by_checks`
- **THEN** the band and the status line say nothing of checks

### Requirement: The pane lists agents' checks

The pane SHALL show, after the branches, a CHECKING section with one row
per entry of `sessions[]` with a `run`, or with a `last_result` that
ended in the last 15 minutes: the worktree's name, `→` and the branch its
checks are held to, then for a run going its count of ended tasks, the
ten-cell bar and the time since it started, or its command when it runs
one. The section SHALL never be headed or worded as testing.

#### Scenario: A check under way

- **WHEN** worktree `fix-cards` runs its checks against `main`, 3 of 8
  tasks ended, for 70 s
- **THEN** CHECKING lists `fix-cards → main 3/8 ▓▓▓░░░░░░░ 1m10s`

### Requirement: A finished check says what it is worth

A finished check's row SHALL read `N passed · reused when submitted` when
its `last_result.reused` is true, `N passed · not kept: uncommitted
changes` when a run of the checks was not recorded, `N passed` otherwise,
or `F of N failed`, counting its `last_result.tasks`.

#### Scenario: A finished check

- **WHEN** `fix-cards`'s run ended 2 minutes ago, 14 tasks passed, and
  `last_result.reused` is true
- **THEN** its row reads `fix-cards → main 14 passed · reused when
  submitted`

#### Scenario: Not kept

- **WHEN** `fix-cards`'s run passed 14 tasks with a file unstaged
- **THEN** its row reads `fix-cards → main 14 passed · not kept:
  uncommitted changes`

### Requirement: The pane shows the host's room

Under CHECKING the pane SHALL show the host line in the words `sluice
status` gives it, from the overview's `room`: `host: C of A cores and M
of N held`, then `Q queue`, `S agent(s)`, `waiting: ...` while runs wait
for room, and `an agent's next` where the next contested run is an
agent's, leaving out a part that is zero, while any run holds room or
waits. It SHALL give no count of runs against `[runs] max`.

#### Scenario: The host line

- **WHEN** `room` counts three runs of the queue holding eight cores and
  12 GiB and one agent's checks holding one core, of an allocation of
  twelve cores and 48 GiB
- **THEN** the pane shows `host: 9 of 12 cores and 12G of 48G held · 3
  queue · 1 agent`

#### Scenario: A wait and an agent's turn

- **WHEN** the same room has one agent's checks waiting and the next
  contested run is an agent's
- **THEN** the pane shows `host: 9 of 12 cores and 12G of 48G held · 3
  queue · 1 agent · waiting: 1 agent · an agent's next`

#### Scenario: Memory not declared

- **WHEN** `room` counts two agents' checks holding two of twelve cores
  and no memory, of an allocation of 48 GiB
- **THEN** the pane shows `host: 2 of 12 cores held, memory not declared
  · 2 agents`, and no `0B of 48G`

### Requirement: The branches keep the overview's order

The band and the pane SHALL list branches in the order of the overview's
`branches[]`, and SHALL name no branch in their code. When the session
has `SLUICE_BRANCH`, the band and the pane SHALL show that branch first;
the pane SHALL show it even when it has nothing queued and no recent
event, leave it out of the count of branches with nothing queued, and,
when the overview does not list it, show one line, `<branch> · no
records`.

#### Scenario: The policy's order

- **WHEN** the overview lists `release` before `main`
- **THEN** the pane shows `release`'s section above `main`'s, and the
  count of branches with nothing queued is as before

#### Scenario: The named branch first

- **WHEN** the overview lists `release`, an idle `bolt/a`, then `main`,
  and the session has `SLUICE_BRANCH=bolt/a`
- **THEN** the pane shows `bolt/a`'s section, then `release`'s, then
  `main`'s, and no count of branches with nothing queued

### Requirement: The status line follows SLUICE_BRANCH

When the session was started with `SLUICE_BRANCH` naming a branch and has
no active submission of its own, the status line SHALL read `sluice: `
followed by that branch's state in the words of the herdr plugin's pane
token. The board SHALL name no orchestrator in its code.

#### Scenario: A named branch

- **WHEN** the session has `SLUICE_BRANCH=release` and no submission, and
  `release` has `#12` under test with 3 of 8 tasks ended, three
  submissions in no combination under test, and two agents' checks held
  to it
- **THEN** the status line is
  `sluice: release · 3 queued · #12 testing 3/8 · 2 checking`

#### Scenario: Its own submission first

- **WHEN** the session has `SLUICE_BRANCH=release` and its worktree made
  `#13`, under test
- **THEN** the status line says `yours #13 testing`, as without the
  variable

#### Scenario: No records

- **WHEN** the session has `SLUICE_BRANCH=hotfix` and the overview does
  not list `hotfix`
- **THEN** the status line is `sluice: hotfix · no records`

### Requirement: The board forecasts the session's worktree

When the session's worktree has commits ahead of its branch and no
submission of its own waiting or under test, the board SHALL run `sluice
submit <branch> --check --json` in it, the branch being its latest
submission's, else its `sessions[]` entry's, else the only branch. It
SHALL forecast again only when the head, the branch's `at` or the other
submissions waiting change, and never while `forecast` is false or
`SLUICE_FORECAST` is `0`.

#### Scenario: Nothing moved

- **WHEN** a new overview arrives with the same head, `at` and
  submissions waiting on the branch
- **THEN** no forecast runs

#### Scenario: Off

- **WHEN** the session was started with `SLUICE_FORECAST=0`
- **THEN** no forecast runs

### Requirement: A session is told when its work comes to conflict

When a forecast finds a conflict the board has not told of, it SHALL raise
a toast and, while waking is on, start a turn naming the files, what they
are contested with (the submissions, or what the branch has landed), and
telling the agent to merge the branch into its worktree now. Each
conflict SHALL be told once, a reload of the mod included.

#### Scenario: main lands a change to the same lines

- **WHEN** the session's worktree is 4 commits ahead of `main`, `main`
  lands a change to `docs/builds.md`, and the forecast now says `{paths:
  ["docs/builds.md"], with: []}`
- **THEN** one turn starts: `[sluice] Your work would conflict with what
  main has landed, in docs/builds.md. Merge main into your worktree now
  and resolve it while it is small (check with sluice submit --check
  main).`

#### Scenario: Already in conflict when the session starts

- **WHEN** the first forecast after the session starts finds a conflict
- **THEN** a toast says so and no turn starts, as for an outcome from
  before the session started

#### Scenario: A queued submission

- **WHEN** the forecast says the work conflicts in `docs/builds.md` with
  `#217` from `bolt/runner`
- **THEN** the turn names `#217 (bolt/runner)` in place of what main has
  landed

### Requirement: A session is told when its conflict clears

When a forecast finds no conflict after one the board told of, with the
head unchanged, the board SHALL start a turn saying the work no longer
conflicts, adding that the session's latest submission can be submitted
again when it had been removed for a conflict. It SHALL say nothing of a
clear after the head moved.

#### Scenario: The submission ahead fails

- **WHEN** the board told of a conflict with `#217`, `#217` then fails,
  and the head has not moved
- **THEN** one turn starts: `[sluice] Your work no longer conflicts with
  main or anything queued.`, adding `#220 can be submitted again: sluice
  submit main` when the session's `#220` had been removed for the
  conflict

#### Scenario: The agent merged

- **WHEN** the board told of a conflict, and the agent merges `main` and
  commits
- **THEN** no turn starts

### Requirement: The pane closes in either layout

With full-screen mode off, `/sluice` SHALL open the pane asking for the keyboard and to close on Esc. A pane seated above the prompt SHALL show a `close` button, pressed by `x` or Enter, that closes it; a docked pane SHALL show none of the board's. With full-screen mode on, `/sluice` SHALL open the pane closing on Esc without asking for the keyboard. In both layouts, `/sluice` run while the pane is open SHALL close it.

#### Scenario: Full-screen off

- **WHEN** the user runs `/sluice` with full-screen mode off
- **THEN** the pane opens asking for the keyboard and to close on Esc, and shows a `close` button

#### Scenario: The close button

- **WHEN** the pane is open above the prompt and the user presses its `close` button
- **THEN** the pane closes

#### Scenario: Full-screen on

- **WHEN** the user runs `/sluice` with full-screen mode on
- **THEN** the pane opens docked, closing on Esc, without asking for the keyboard, and shows no `close` button of the board's

#### Scenario: /sluice again

- **WHEN** the pane is open in either layout and the user runs `/sluice`
- **THEN** the pane closes and the reply reads `sluice's pane is closed.`

### Requirement: The reply to /sluice says how to close the pane

The text `/sluice` returns when it opens the pane SHALL say how to close it in the layout it opened in: with full-screen mode off, `sluice's queue is open above the prompt. Esc, its close button or /sluice again closes it.`; with full-screen mode on, `sluice's queue is open in a pane. Its close mark or /sluice again closes it.`

#### Scenario: Opened above the prompt

- **WHEN** the user runs `/sluice` with full-screen mode off
- **THEN** the reply reads `sluice's queue is open above the prompt. Esc, its close button or /sluice again closes it.`

#### Scenario: Opened docked

- **WHEN** the user runs `/sluice` with full-screen mode on and the terminal 200 columns wide
- **THEN** the reply reads `sluice's queue is open in a pane. Its close mark or /sluice again closes it.`

### Requirement: A pane with no records says how a submission gets there

When sluice's overview names no branch and the session names none with `SLUICE_BRANCH`, the pane SHALL say, under the repository and host line, `Nothing submitted yet.` and, on the next line, `When an agent in a worktree runs sluice submit <branch>, its submission shows here until it lands.`

#### Scenario: A repository set up with nothing submitted

- **WHEN** `sluice overview --json` lists no branches and the user runs `/sluice`
- **THEN** the pane shows `Nothing submitted yet.` and `When an agent in a worktree runs sluice submit <branch>, its submission shows here until it lands.`, and not `No branch has a queue.`

#### Scenario: Branches with records but no queue

- **WHEN** the overview lists `main` with nothing queued and no event in the last quarter hour
- **THEN** the pane shows `No branch has a queue.` as before

### Requirement: A pane that could not read sluice says why and what to do

When the board has no overview because its watch could not be started, ended without printing one, or printed only an error document, and the host's sluice is not one with no watch, the pane SHALL say `sluice could not be read here:`, then the reason, then `Ask Claude to set sluice up in this repository.` The band SHALL stay silent meanwhile, but for an error document's line.

#### Scenario: sluice not installed

- **WHEN** `sluice` cannot be started in the session and the user runs `/sluice`
- **THEN** the pane shows `sluice could not be read here: the sluice command was not found` and `Ask Claude to set sluice up in this repository.`

#### Scenario: The watch prints only its failure

- **WHEN** the session's watch stays open and prints `{"error":{"kind":"internal","message":"no policy on main","next":[]}}` as its first line
- **THEN** the pane shows `sluice could not be read here: no policy on main` and `Ask Claude to set sluice up in this repository.`, and the band reads `sluice: no policy on main`

### Requirement: The pane's reason is the first thing the watch gave

The reason a pane that could not read sluice gives SHALL be `the sluice command was not found` when the watch could not be started, else the message of the error document it printed, else the first line of what sluice wrote to stderr, else its exit code.

#### Scenario: The overview fails

- **WHEN** `sluice overview --json --watch` exits 3 having written `sluice: not a git repository` to stderr
- **THEN** the pane shows `sluice could not be read here: sluice: not a git repository` and `Ask Claude to set sluice up in this repository.`

### Requirement: A CHECKING row opens its tasks

Each CHECKING row SHALL be a button that, pressed, shows under it the
check's tasks as a combination's list shows them, from the run going or,
for a finished check, the run that ended; and a second press SHALL fold
it. A check that runs a command SHALL say it has no tasks instead.

#### Scenario: A check under way

- **WHEN** `fix-cards`'s checks run against `main` with 3 of 8 tasks
  ended and the user presses its row
- **THEN** its eight tasks show under the row, marked and ordered as a
  combination's are

#### Scenario: A command check

- **WHEN** `e2e-stack` runs `sluice exec main -- make e2e` and the user
  presses its row
- **THEN** the row opens to `runs make e2e · no tasks`

### Requirement: A RECENT conflict opens in place

Each RECENT conflict SHALL be a button that, pressed, shows under it the
files in conflict; what is in the way, each submission its `with` names
with the worktree it came from, or what the branch has landed when it
names none; and the next step. It SHALL be built from the log line and
the overview alone, with no command run, and a second press SHALL fold
it.

#### Scenario: A conflict with a queued submission

- **WHEN** #218 conflicted on `main` in `docs/builds.md` with #217 from
  `bolt/runner`, and the user presses its row
- **THEN** the row opens to `files: docs/builds.md`, `in the way: #217
  (bolt/runner)` and `next: take main into the worktree, resolve and
  commit, then sluice submit main`, and no command ran

#### Scenario: A conflict with what the branch landed

- **WHEN** #218's conflict names no submission
- **THEN** its opened row reads `in the way: what main has landed`

### Requirement: The session's forecast conflict is a row

While the board's forecast of the session's worktree finds a conflict,
the pane SHALL show under that branch the row `⚠ your work would
conflict · <files>`, which opens and folds on a press to the view a
RECENT conflict opens to; and SHALL show no such row once a forecast
finds none. The row SHALL survive a reload of the mod.

#### Scenario: Forecast to conflict

- **WHEN** the forecast says the work conflicts on `main` in
  `docs/builds.md` with `#217` from `bolt/runner`, and the user presses
  the row under `main`
- **THEN** it opens to `files: docs/builds.md`, `in the way: #217
  (bolt/runner)` and the next step for `main`

#### Scenario: Cleared

- **WHEN** a later forecast finds no conflict
- **THEN** the row is gone

### Requirement: An opened flaky failure shows both runs

In an opened blame or `log of` row, a failed check whose failure is
flaky SHALL show this run's outcome, time and host, its log and the log's
last lines; then the run it contradicts, with its outcome, time, host,
branch and short combination, its log and the log's last lines, or `its
log was not kept`. A time or host the record lacks SHALL be left out.

#### Scenario: Passed here, failed before

- **WHEN** `cli:test` passed at 19:42 on `devbox` and is read as failed
  for a fail recorded at 19:10 on `mac-studio` for `main` at `4f1c2aa`,
  with both logs kept, and the user opens the row
- **THEN** it shows `this run: passed 19:42 on devbox` with its log and
  tail, then `the run it contradicts: failed 19:10 on mac-studio · main
  4f1c2aa` with its log and tail

#### Scenario: The other log was not kept

- **WHEN** the contradicting run's log was not kept
- **THEN** its part reads `its log was not kept` under its outcome line

#### Scenario: A log it cannot read

- **WHEN** this run's log no longer exists
- **THEN** its part shows the path and why it could not be read, and the
  contradicting run's part still shows

#### Scenario: A record from before times and hosts

- **WHEN** the flaky failure has no `at` or `host`
- **THEN** the lines read `this run: passed` and `the run it contradicts:
  failed · main 4f1c2aa`

### Requirement: The pane lists previews

When the overview lists previews, the pane SHALL show a PREVIEWS section
with one row per preview: its name, `branch@` and its short revision,
its state, then each address as `label: <address>`, the address a link.
A preview with no addresses SHALL show its row without them.

#### Scenario: A preview that is up

- **WHEN** a preview `preview/4f1c2aa0e1b2` of `main` at `4f1c2aa` is up
  with `web` at `https://web-4f1c2aa.example.test`
- **THEN** PREVIEWS shows `preview/4f1c2aa0e1b2  main@4f1c2aa  up  web:
  https://web-4f1c2aa.example.test`, the address linked to itself

#### Scenario: No addresses

- **WHEN** a preview's policy names no addresses
- **THEN** its row shows its name, `branch@rev7` and state and no link

### Requirement: A landing links its commit

A RECENT landing SHALL link its short commit to `<repository>/commit/<to>`
when the branch's remote resolves to a repository on GitHub, and SHALL
draw it as plain text when the branch names no remote or its remote is
not on GitHub.

#### Scenario: On GitHub

- **WHEN** `main`'s remote is `origin`, at
  `git@github.com:agentplot/sluice.git`, and #11 landed as `9ecc34a1b2`
- **THEN** the row's `9ecc34a` links to
  `https://github.com/agentplot/sluice/commit/9ecc34a1b2`

#### Scenario: No remote, or off GitHub

- **WHEN** the branch names no remote, or its remote is
  `https://git.example.test/sluice.git`
- **THEN** the row's `9ecc34a` is plain text

### Requirement: RECENT rows link their pull requests

Each RECENT landing, blame and conflict SHALL add `· PR <n>`, linked to
the pull request, for each of its own submissions that came from
`pull/<n>`, at the branch's remote, or at `origin` when the overview
names no remote for the branch, when that repository is on GitHub; and
nothing for a submission from a worktree, or when the repository is not
on GitHub. A blamed row's links SHALL sit beside its button.

#### Scenario: A landing of two submissions

- **WHEN** #11 from `pull/41` and #12 from `unit/a` landed together on
  `main`, on GitHub
- **THEN** the row ends `· PR 41`, linked to
  `https://github.com/agentplot/sluice/pull/41`, and names no pull
  request for #12

#### Scenario: A blamed pull request

- **WHEN** #9 from `pull/40` was blamed
- **THEN** `· PR 40` is linked beside the blamed row, and pressing the
  row still opens its failed tests

#### Scenario: A sluice older than where submissions came from

- **WHEN** the overview gives no worktree for a recent line's submission
- **THEN** its row names no pull request

### Requirement: A remote surface draws only https links

On a remote surface, the board's links whose address is not `https:`
SHALL draw as their plain text, as the engine draws them; the board
SHALL draw every known address as a link on every surface.

#### Scenario: A preview on localhost, on desktop

- **WHEN** a preview's `web` address is `http://localhost:4001` and the
  pane is drawn on desktop
- **THEN** `web: http://localhost:4001` shows as plain text, and on the
  terminal the same address is a link

### Requirement: A press only reads

Pressing any row of the pane SHALL run nothing but reads: `sluice status
<id> --branch <branch> --json` for a blamed submission's failed tests,
`<branch>` the branch whose RECENT row was pressed, and `tail` for a
log's last lines. Rows drawn from the overview or the forecast SHALL run
nothing at all, and no press SHALL withdraw, set aside or release
anything.

#### Scenario: Every row pressed

- **WHEN** the user presses each combination, CHECKING row, conflict,
  forecast conflict, blame and `log of` row in turn
- **THEN** the only commands run are `sluice status` and `tail`

#### Scenario: A blame whose number another branch holds

- **WHEN** #9 was blamed on `main`, `bolt/a` holds a #9 too, and the
  user presses `main`'s blamed row
- **THEN** the board runs `sluice status 9 --branch main --json` and
  opens `main`'s #9's failed tests

### Requirement: The pane shows a branch's held places

The `/sluice` pane SHALL show under a branch's heading, headed RELEASE
FAILED, each checkout, worktree and preview of that branch held because
its release failed and tried no more, in the herdr popup's words: its
name, how many times it failed, the last line of what failed, and the
command to release it, with `--accept-failure` to free it without, on
its host when another's. No row SHALL run a release (123, 26).

#### Scenario: A held checkout

- **WHEN** the overview shows `main` with `sluice/try/main/48` held after
  four failed releases ending `usage: scripts/preview up`
- **THEN** under `main`'s heading the pane shows RELEASE FAILED, then
  `✗ sluice/try/main/48 held · failed 4 times · usage: scripts/preview up`,
  then `sluice release sluice/try/main/48 · --accept-failure frees it
  without`

#### Scenario: An idle branch with a held place

- **WHEN** `main` has nothing queued, no recent event and a held preview
- **THEN** the pane shows `main`'s block with the preview under RELEASE
  FAILED

#### Scenario: Still being tried

- **WHEN** a checkout's release has failed once and is not yet stopped
- **THEN** the pane shows no RELEASE FAILED row for it

#### Scenario: An older sluice

- **WHEN** the overview has no `held_checkouts` and no `release_failed`
- **THEN** the pane shows no RELEASE FAILED heading and draws as before

### Requirement: The band and the status line count held places

The band's line for a branch with held places SHALL end with `N held:
release failed`, and a branch with held places and nothing queued SHALL
get its line. The status line SHALL end with the repository's count in
the same words, and SHALL be shown for it with nothing queued (123).

#### Scenario: The band

- **WHEN** `main` has 3 submissions and one held checkout
- **THEN** the band's line for `main` ends `· 1 held: release failed`

#### Scenario: The status line with nothing queued

- **WHEN** nothing is queued, the session has no submission, and one
  worktree is held
- **THEN** the status line is `sluice: 1 held: release failed`

#### Scenario: The status line beside the session's own

- **WHEN** the session's `#13` is under test and one checkout is held
- **THEN** the status line ends `yours #13 testing · 1 held: release
  failed`

### Requirement: The board reads the queue only through its watch

The board SHALL read the overview only through `sluice overview --json
--watch --stdin`, one at a time, from the session's start for the
session's life, and SHALL start the watch again whenever it ends or can't
be started, but for a watch whose last line said the repository has no
sluice. It SHALL never run `sluice
overview --json`, at the session's start, on `/sluice` or on a timer: the
first overview a watch prints is the board's first queue.

#### Scenario: The first queue comes from the watch

- **WHEN** the session starts and its watch prints `main` with #3 queued
- **THEN** the band shows `main`'s line with #3 waiting, and no
  `sluice overview --json` has run

#### Scenario: The watch ends

- **WHEN** the session's watch prints `main` with #13 queued and ends,
  and the next watch prints `main` with #13 landed
- **THEN** the board starts a second `sluice overview --json --watch
  --stdin`, the session is told #13 landed on `main`, and no `sluice
  overview --json` runs

#### Scenario: One watch at a time

- **WHEN** the board's watch is open and the user runs `/sluice` twice
- **THEN** one `sluice overview --json --watch --stdin` is running, and
  no other is started until it ends

### Requirement: The board keeps its last overview while no watch is open

While no watch is open, the band, the pane and the status line SHALL
keep the last overview read, unless the host's sluice has no watch or the
last watch said the repository has no sluice. An outcome of the session's
decided meanwhile SHALL be raised and collected, as a new outcome is,
once a watch prints an overview that holds it and the last overview read
did not.

#### Scenario: The watch can't be started

- **WHEN** the session's watch printed `main` with #3 queued and ended,
  and every later `sluice overview --json --watch` fails to start
- **THEN** the board keeps trying the watch, runs no `sluice overview
  --json` in between, and the band still shows `main` with #3 queued

#### Scenario: Landed while no watch was open

- **WHEN** the session's watch printed `main` with the session's #13
  queued and ended, and the next watch prints `main` with #13 landed
- **THEN** the board runs `sluice inbox --new` once, and starts a turn
  with what it printed, if anything

### Requirement: The wait before the next watch grows

The board SHALL wait before starting its watch again: 1 second the first
time, then twice the last wait each time, never more than 60 seconds. A
watch that was open for at least 60 seconds before it ended SHALL be
followed by a 1-second wait again.

#### Scenario: Watches that keep failing

- **WHEN** every `sluice overview --json --watch` fails to start
- **THEN** the board starts the next one 1, 2, 4, 8, 16 and 32 seconds
  after each failure, and every 60 seconds after that

#### Scenario: A watch killed mid-session

- **WHEN** the session's watch has been open for 10 minutes and ends
- **THEN** the board starts the next watch 1 second after it ended

#### Scenario: A watch that ran a while after waits had grown

- **WHEN** the board's watches have failed until it waits 60 seconds,
  and the next watch stays open for 10 minutes and then ends
- **THEN** the board starts the next watch 1 second after that one ended

### Requirement: The band says when the board can't follow this sluice

When a watch ends because the host's sluice has no watch, refusing `overview` as an unrecognized subcommand or `--watch` as an unexpected argument, the band SHALL show one line, `can't follow <version>: it has no watch; the board needs sluice 0.12 or later`, where `<version>` is the first line `sluice --version` printed, or `this sluice` when it printed none. The pane SHALL show that line and `Ask Claude to upgrade sluice.`, and the status line nothing.

#### Scenario: An older sluice on the host

- **WHEN** the session starts where `sluice overview --json --watch`
  exits 2 having written `error: unrecognized subcommand 'overview'` to
  stderr, and `sluice --version` prints `sluice 0.11.2`
- **THEN** the band reads
  `can't follow sluice 0.11.2: it has no watch; the board needs sluice 0.12 or later`,
  `/sluice` opens a pane showing that line and
  `Ask Claude to upgrade sluice.`, the status line is empty, and no
  `sluice overview --json` runs

#### Scenario: No version to name

- **WHEN** the watch exits having written
  `error: unexpected argument '--watch' found` to stderr, and
  `sluice --version` fails
- **THEN** the band reads
  `can't follow this sluice: it has no watch; the board needs sluice 0.12 or later`

#### Scenario: The host's sluice replaced by one with no watch

- **WHEN** the session's watch printed `main` with #3 queued and ended,
  and the next watch is refused as having no watch
- **THEN** the band shows the can't-follow line in place of `main`'s
  line, the pane shows it in place of `main`'s section, and the status
  line is empty

#### Scenario: The host's sluice upgraded

- **WHEN** the band shows the can't-follow line and a later watch prints
  `main` with #3 queued
- **THEN** the band shows `main`'s line in place of the can't-follow
  line, and the status line follows the queue again

### Requirement: /sluice starts the watch when the board has no queue

While the board has no overview and no watch is open, each `/sluice` that opens the pane SHALL start the next `sluice overview --json --watch` at once, without waiting out the wait before it, and SHALL run no `sluice overview --json`. While a watch is open it SHALL start none. When the watch prints an overview the board SHALL show and follow the queue from then on; when it ends without one, the pane SHALL say why.

#### Scenario: sluice set up during the session

- **WHEN** the session started where the watch failed, and later, with
  sluice set up, the user runs `/sluice` and the watch it starts lists
  `main` with #3 queued
- **THEN** the pane shows `main`'s section with #3 under QUEUED, the band
  shows `main`'s line, and no `sluice overview --json` ran

#### Scenario: Still failing

- **WHEN** the session started where `sluice` could not be started and it
  still cannot when the user runs `/sluice`
- **THEN** the pane shows
  `sluice could not be read here: the sluice command was not found`

#### Scenario: A watch already open

- **WHEN** the board's watch is open and has printed no overview yet, and
  the user runs `/sluice`
- **THEN** no second watch is started

### Requirement: A session in a repository with no sluice shows nothing of sluice's

When the watch prints an overview with `"set_up": false`, the board SHALL
drop any queue, error or reason it held. The band and the status line
SHALL show nothing, no forecast SHALL run, and no turn or toast SHALL be
given. Once that watch ends, the board SHALL start no further watch until
the user runs `/sluice` (129).

#### Scenario: A session starts where sluice isn't set up

- **WHEN** the session starts and its watch prints an overview with
  `branches` `[]` and `"set_up": false` and exits 0
- **THEN** the band and the status line are empty, and ten minutes on no
  further `sluice overview --json --watch` has been started and no
  `sluice overview --json` has run

#### Scenario: A queue the board showed gives way

- **WHEN** the board shows `main` with #3 queued, and a later watch prints
  an overview with `"set_up": false`
- **THEN** the band and the status line are empty, and `main`'s line is
  gone

### Requirement: /sluice in a repository with no sluice says so

While the last watch said the repository has no sluice, each `/sluice`
that opens the pane SHALL start one watch at once. While it reads, the
pane SHALL say `Reading sluice…`. When that watch also says the
repository has no sluice, the pane SHALL say `sluice isn't set up in this
repository.` and `Ask Claude to set sluice up in this repository.`, and
the band SHALL stay empty. When it prints any other overview, the board
SHALL show and follow the queue from then on.

#### Scenario: Still not set up

- **WHEN** the session's first watch said the repository has no sluice,
  and the watch `/sluice` starts says so too
- **THEN** the pane shows `sluice isn't set up in this repository.` and
  `Ask Claude to set sluice up in this repository.`, the band is empty,
  and no further watch is started until the next `/sluice`

#### Scenario: Set up during the session

- **WHEN** the session's first watch said the repository has no sluice,
  sluice is then set up, and the watch `/sluice` starts prints `main`
  with #3 queued
- **THEN** the pane shows `main`'s section with #3 under QUEUED, the band
  shows `main`'s line, and when that watch ends the board starts the
  next one after its wait

### Requirement: The board keeps no list of what it delivered

The board SHALL keep no record of its own of which outcomes it handed
over: what a session is owed, and what no way has handed it yet, SHALL
be sluice's to say, through `sluice inbox` and `sluice inbox --new`. A
reload of the mod is a first overview, and SHALL start a turn only for
what sluice still holds owed to the session, which its agent has not
confirmed.

#### Scenario: A reload after a turn

- **WHEN** the board started a turn for #13's blame, the agent ran
  `sluice confirm 13:failed`, the mod is reloaded, and `sluice inbox`
  now prints nothing
- **THEN** no turn starts

#### Scenario: A reload after a turn the agent did not confirm

- **WHEN** the board started a turn for #13's blame, nobody confirmed
  it, the mod is reloaded, and `sluice inbox` prints #13's blame again
- **THEN** one turn starts whose text is what `sluice inbox` printed

### Requirement: The board collects at its first overview

While waking is on, the board SHALL run `sluice inbox` in the session's
worktree when it takes its first overview: at the session's start, after
a reload of the mod, and after a watch said the repository has no
sluice, so a session is handed again what it never confirmed. It SHALL
start a turn with what sluice printed, and raise no toast for outcomes
from before that overview.

#### Scenario: A session restarted after its submission landed

- **WHEN** the session starts, its first overview shows #13 landed, and
  `sluice inbox` prints `[sluice] #13 landed on main as abc1234.`,
  `passed · landed as abc1234` and the line naming `sluice confirm
  13:landed`
- **THEN** one turn starts whose text is those three lines, and no toast
  is raised for #13

#### Scenario: Nothing pending at the start

- **WHEN** the session starts and `sluice inbox` prints nothing
- **THEN** no turn starts

### Requirement: The board collects nothing while waking is off

With waking off, the board SHALL NOT run `sluice inbox`, so an outcome
it would have delivered stays pending in sluice's records for another
carrier. It SHALL still raise the toast.

#### Scenario: Waking off

- **WHEN** waking is off and the session's #13 is blamed
- **THEN** a toast says `sluice: #13 was blamed`, no `sluice inbox`
  runs, and no turn starts

### Requirement: The board collects once at a time

The board SHALL run at most one `sluice inbox` at a time. When a collect
is wanted while one runs, the board SHALL run one more once it ends,
however many were wanted meanwhile.

#### Scenario: Two outcomes while collecting

- **WHEN** the board is running `sluice inbox` for #13, and two
  overviews come meanwhile, each showing another of the session's
  outcomes
- **THEN** one more `sluice inbox` runs after the first ends

### Requirement: A collect sluice refuses is a toast in sluice's words

When `sluice inbox` exits 3 having printed some outcomes, the board
SHALL start the turn with what it printed and raise a toast holding the
first line it wrote to its error output. When it exits otherwise than 0
or 3, or cannot be started, the board SHALL start no turn and SHALL
raise a toast `sluice: couldn't collect this session's outcomes:
<words>`, the words the first line of its error output, or how it
exited where it wrote none.

#### Scenario: One branch could not be read

- **WHEN** `sluice inbox` prints #13's landing, writes `sluice: could
  not read bolt/x's records: it is gone` to its error output, and exits 3
- **THEN** one turn starts with #13's landing, and a toast says `sluice:
  could not read bolt/x's records: it is gone`

#### Scenario: A sluice with no inbox

- **WHEN** `sluice inbox` exits 2 having written `error: unrecognized
  subcommand 'inbox'`
- **THEN** no turn starts, and a toast says `sluice: couldn't collect
  this session's outcomes: error: unrecognized subcommand 'inbox'`

### Requirement: The board runs with a sluice that hands over by --new

The board's `.claude-plugin/sluice.json` SHALL name as `from` the first
sluice release that has `sluice inbox --new` and `sluice confirm`, so a
host whose sluice is older is told, once a session, that the board needs
that release, and the board collects nothing there.

#### Scenario: A host on the release before

- **WHEN** the host's `sluice --version` prints the release before
  `from`
- **THEN** the board says it needs sluice `from` or later, which has
  `sluice inbox`, runs no `sluice inbox`, and starts no turn

### Requirement: The board follows its worktree on its watch

The board SHALL start its watch with the input `add <folder>` and `worktree <folder>`, for the session's folder, and keep the worktree's line that the watch prints. (`one-subscription-per-plugin@57eb4dfbd366`)

#### Scenario: The watch's input

- **WHEN** a session starts in `/w/a`
- **THEN** its watch is `sluice overview --json --watch --stdin`, given `add /w/a` and `worktree /w/a` as its input

### Requirement: The board runs no git

The board SHALL take the session's worktree top, its head, its commits ahead of each branch and its remotes' addresses from the worktree's line on its watch. Its forecast's head and count SHALL come from that line. It SHALL start no git. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A commit forecasts again

- **WHEN** the worktree's line comes with a new head, 3 commits ahead of `main`, and no submission of the session's waits
- **THEN** one `sluice submit main --check --json` runs, and no git runs

#### Scenario: A session with no git

- **WHEN** a session starts in a worktree of a repository with sluice's records, and the worktree commits twice
- **THEN** the band shows the queue, the session's remote links point at `origin`'s pull requests, and each commit is forecast once

### Requirement: The board reads a log's last lines itself

When the user opens a failed check, the board SHALL read the last 20 lines of each log in its own process, and start no `tail`. A log over 4 MiB SHALL show its path and that it is too large to show.

#### Scenario: An opened failure

- **WHEN** the user opens a blamed row whose failed check's log holds 30 lines
- **THEN** the pane shows the log's last 20 lines, and no `tail` is started

### Requirement: The board reads a release only where sluice --version names one

The board SHALL read sluice's release from what `sluice --version`
printed only where the line is `sluice <x.y.z>`, as each release before
this change prints it. A line that names a revision, such as `sluice
revision <revision>, built by rustc 1.99.1 (…) for <target>`, SHALL name
no release, so the board SHALL run with that sluice and say nothing of
its release.

#### Scenario: A sluice that names its revision

- **WHEN** the host's `sluice --version` prints `sluice revision
  8d41b7c, built by rustc 1.99.1 (2026-11-01) for aarch64-apple-darwin`,
  and `.claude-plugin/sluice.json` names `from` `0.115.0` and `before`
  `1.0.0`
- **THEN** the board names no release of it, runs, and says nothing of
  sluice's release ("a sluice that names its revision" in
  `plugins/sluice-board/tests/board.test.ts`)

#### Scenario: A release before the range

- **WHEN** the host's `sluice --version` prints `sluice 0.114.0`
- **THEN** the board says it needs sluice `0.115.0` or later, as before

### Requirement: The pane shows each host's room alone

The pane SHALL give each host serving a remote a line of its own, in the
overview's order: `host <name> · C of A cores and M of N held` from its
`holds` and `allocation` in the host line's words, `host <name> ·
lapsed` for a host that has lapsed, and `host <name>` alone where its
sign of life gives no allocation. It SHALL sum no host's room with
another's, since a run fits on one host or waits, and SHALL read no
host's `room`.

#### Scenario: Two hosts and one lapsed

- **WHEN** host A's last sign of life gives an allocation of twelve cores
  and 48 GiB with eight cores and 12 GiB held, and host B, whose
  allocation is sixteen cores and 64 GiB, has lapsed
- **THEN** the pane shows `host A · 8 of 12 cores and 12G of 48G held`
  and `host B · lapsed`

#### Scenario: Two live hosts, never summed

- **WHEN** host A gives eight of twelve cores and 12 GiB of 48 GiB held,
  and host C four of sixteen cores and 8 GiB of 64 GiB
- **THEN** the pane shows `host A · 8 of 12 cores and 12G of 48G held`
  and `host C · 4 of 16 cores and 8G of 64G held`, and no line counts 12
  of 28 cores

#### Scenario: A host whose runs declare no memory

- **WHEN** host A's runs hold four of its twelve cores and no memory
- **THEN** the pane shows `host A · 4 of 12 cores held, memory not
  declared`

#### Scenario: Every host lapsed

- **WHEN** both hosts serving the remote have lapsed
- **THEN** the pane shows `host A · lapsed` and `host B · lapsed`

### Requirement: The pane shows what failed after a merge

The `/sluice` pane SHALL show under a branch's heading, headed FAILED AFTER
A MERGE, each check in `after_merge.failed` of that branch: its name, the short
commit it failed at and why, and beneath it the command that gives its log. A
branch with such a check SHALL be shown with nothing queued. No row SHALL run a
check.

#### Scenario: A failed check

- **WHEN** the overview gives `main` a failure of `#e2e` at `4f1c9ae`, whose `why` is `app:e2e failed`
- **THEN** under `main`'s heading the pane shows FAILED AFTER A MERGE, then `✗ #e2e at 4f1c9ae · app:e2e failed`, then `sluice status main has its log`

#### Scenario: An idle branch

- **WHEN** `main` has nothing queued, no recent event and such a failure
- **THEN** the pane shows `main` with that row

#### Scenario: Nothing failed

- **WHEN** `after_merge.failed` is empty, or an older sluice gives no `after_merge`
- **THEN** the pane shows no FAILED AFTER A MERGE heading, and draws as before
