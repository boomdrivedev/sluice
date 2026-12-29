# sluice-board

sluice's queue inside a Claude Code session.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="screenshots/board-dark.png">
  <img src="screenshots/board-light.png" alt="Claude Code with the sluice board's /sluice pane docked on the right: one combination under test at 3/5, pressed open to its tasks, three passed and two running; three submissions queued, this session's among them; a landing and a blame; an agent's check at 4/5; the band above the prompt and the status line below it." width="800">
</picture>

```
/plugin marketplace add boomdrivedev/sluice#v<version>
/plugin install sluice-board@sluice
```

Add the marketplace at the tag of the sluice you run, or of the newest
version where you run none yet, so the plugin and the binary are of one
tree.

- **Band** above the prompt, while a branch has a queue:
  `sluice main · 3 submissions · testing main+#12+#13 2m10s/15m · #14 waiting · last #11 landed as 9ecc34a`.
  While the overview fails, the band is its error on one line,
  `sluice: <message>`, until it reads again.
- **`/sluice`** opens a pane. With full-screen mode off it opens above the
  prompt holding the keyboard, and Esc, its `close` button (or `x`) or
  `/sluice` again closes it; with full-screen mode on it docks beside the
  transcript, leaving the keyboard with the prompt, and its close mark or
  `/sluice` again closes it. The pane shows each branch's combinations
  under test, its submissions with this session's
  marked and each pull request linked to GitHub, and recent landings,
  blames and conflicts with the blamed tests' logs (press one to copy its
  path). An opened failure shows each log's last 20 lines, which the board
  reads itself; a log over 4 MiB shows its path and `too large to show: over
  4 MiB`. A branch with nothing queued is left out once a quarter hour has
  passed since its last event. Branches come in the order the policy names
  them.
- **A combination's tasks** fold under its row, which keeps their count and
  a bar of the same. Press the row to list them: `✓ sluice:test 1m48s` for
  one that ended, `… sluice:e2e running 1m12s` for one still running. Press
  it again to fold them.
- **A conflict** opens on a press to its files, what is in the way and what
  to do next: `in the way: #217 (feature/runner)`, or `what main has landed`,
  then `next: take main into the worktree, resolve and commit, then sluice
  submit main`. Press it again to fold it. A RECENT conflict opens this
  way, and so does this session's own forecast conflict.
- **A flaky failure**, in an opened blame or `log of` row, shows both runs:
  `this run: passed 19:42 on devbox` with its log and last lines, then
  `the run it contradicts: failed 19:10 on mac-studio · main 4f1c2aa` with
  its log and last lines, or `its log was not kept`.
- **Links**, only where the address is known. A landing's commit links
  when the branch's remote is on GitHub. Each pull request on QUEUED and
  RECENT rows links, as `· PR 41`, at the branch's remote, or at origin
  when the policy names none. Each preview's addresses link too. A branch
  with no remote, or one elsewhere, shows its commit as plain text. On desktop, a link that is not
  `https:`, such as `http://localhost:4001`, shows as plain text.
- **PREVIEWS** lists each preview: its name, `main@4f1c2aa`, its state, and
  each address as `web: https://…`.
- **RELEASE FAILED**, first under a branch's heading: each checkout,
  worktree and preview of the branch whose release failed and that sluice
  tries no more, in red, with how many times it failed and the last line of
  what failed:
  `✗ sluice/try/main/48 held · failed 4 times · usage: scripts/preview up`.
  Beneath it, dimmed, the command that releases it:
  `sluice release sluice/try/main/48 · --accept-failure frees it without`.
  One another host made says `held on deneb`, and its command begins
  `on deneb:`. The words are the herdr popup's. A branch with one is shown
  even with nothing queued. The rows show the command and run nothing.
- **FAILED AFTER A MERGE**, next: each check of the branch's `after_merge`
  list that failed at a merged commit and hasn't passed since, in red, as
  `✗ #e2e at 4f1c9ae · app:e2e failed`, and beneath it, dimmed,
  `sluice status main has its log`. A branch with one is shown even with
  nothing queued. The words are the herdr popup's, and the rows run nothing.
  The band's line for the branch, and the status line, end
  `· 1 held: release failed`.
- **Agents' checks**: each `sluice exec` holds its cost of the host's
  allocation of cores and memory, the allocation combinations are tested
  in. When sluice says checks hold a queue back, the overview gives that
  branch `held_by_checks`, and the band's line for it ends `· held back by
  1 agent's checks`. The
  pane lists every check under CHECKING, apart from the queue:
  `fix-cards → main 3/8 ▓▓▓░░░░░░░ 1m10s` while it runs, and for a quarter
  hour after, what it is worth: `14 passed · reused when submitted` when
  the gate takes its passes for that commit, `not kept: uncommitted
  changes` when the checkout held more. Press a check's row to list its
  tasks as a combination's, from the run going or the one that ended, and
  again to fold them. A check that runs a command has none, and says so:
  `runs make e2e · no tasks`. Under them, the host line as `sluice status`
  gives it: `host: 9 of 12 cores and 12G of 48G held · 3 queue · 1 agent`,
  then what waits for room; `host: 2 of 12 cores held, memory not
  declared` where the runs hold no memory, since no check of them
  declares any. On a remote several hosts serve, each host gets a line
  of its own under the pane's last line, `host box · 8 of 12 cores and
  12G of 48G held` or `host mini · lapsed`, and no host's room is added
  to another's: a run fits on one host or waits.
- **Status line**: `sluice: 3 submissions · yours #13 testing`, with the
  same `· held back by 1 agent's checks` when checks hold the queue back; or
  the state of the branch named for the session
  ([below](#naming-a-sessions-branch)). It ends `· 1 held: release failed`
  while a checkout, worktree or preview is held because its release failed,
  and with nothing queued says that alone: `sluice: 1 held: release failed`.
- **Wake**: when one of this session's submissions lands, fails or
  conflicts, a toast. The board then collects with `sluice inbox --new`,
  which hands over only what nothing has handed the session yet, and
  starts a turn with sluice's words; where the outcome was handed over
  already, by the notice sluice typed into the session's pane or by a
  wait, it prints nothing and no turn starts. When the session starts, and
  after a reload of the board, it collects with `sluice inbox`, which
  hands over again every outcome the session's agent has not confirmed
  with `sluice confirm <key>`, so a session that restarted gets what it
  never acted on. The board keeps no list of what it handed over. Turn the
  collecting and the turn off with the `wake` option in `/config`: the
  outcome then stays owed for the session's own `sluice inbox` or a wait.
- **The sluice it runs with**: `.claude-plugin/sluice.json` names the
  releases, from the first with `sluice inbox --new` and `sluice confirm`
  (`from`) up to, not including, the first the board does not know
  (`before`). On its first
  queue the board asks `sluice --version`; where the host's sluice is
  outside them, it says so once in the session, in a toast naming both
  releases and whether sluice or the board is to be upgraded, and from
  then on shows nothing, collects nothing, starts no turn and runs no
  further watch; `/sluice` answers with the same words. So outcomes are
  handed over by `sluice inbox` alone, never by a board that keeps its own
  list. A sluice built with no release (`0.0.0`) is run with.
- **Forecast**: while this session's worktree has commits ahead of its
  branch and no submission of its own queued, the board runs `sluice
  submit <branch> --check --json` whenever the head, its count ahead of the
  branch, the branch or the submissions waiting on it move, as the watch's
  lines say them. When the work comes to conflict, a toast
  and a turn naming the files and what they are contested with, telling
  the session to merge the branch in now; when a conflict it told of
  clears with the head unchanged, because a submission ahead failed or
  left, a turn saying so. A conflict already there when the session starts
  is a toast alone. While the forecast finds a conflict, the pane shows it
  under its branch as `⚠ your work would conflict · docs/builds.md`, which
  opens as a RECENT conflict does. Turn it off with the `forecast` option in `/config`,
  or start the session with `SLUICE_FORECAST=0` where something else
  forecasts for it.

## What the board starts

The board starts nothing but `sluice`, which asks `sluice host`, and never
git:

- **`sluice overview --json --watch --stdin`**, its one subscription, from
  the session's start for its life, one at a time, given the input `add
  <folder>` and `worktree <folder>` for the session's folder. Its lines
  are the folder's queue, the overview document with `folder` in it, and
  the session's worktree, `{"worktree": {...}}`, printed at once and again
  at each commit, checkout, remote set, or landing that moves a branch it
  counts against. The board keeps the worktree's
  last line: its top is the session's worktree, to which `from.path`
  matches its submissions; its head and its count ahead of each branch are
  what the forecast rests on; and its remotes give each link's GitHub
  repository, origin's for pull requests. A remote's address is never
  kept, only the GitHub repository it names.
- **`sluice --version`** on its first queue, to check the release
  `.claude-plugin/sluice.json` names, and where a watch is refused for
  having none.
- **`sluice inbox`** at its first queue and **`sluice inbox --new`** on a
  new outcome of the session's, in the session's worktree.
- **`sluice submit <branch> --check --json`**, the forecast, once each time
  what it rests on moves.
- **`sluice status <id> --branch <branch> --json`** when a blamed row
  opens, for its failed tests.

The logs an opened failure shows are read in the board's own process.

It reads everything from that watch, from the session's start: the first
queue the watch prints is the board's first, and the board never runs a
one-shot `sluice overview`, which would read sluice's records in the
watch's place. When the watch
ends, or can't be started, the board starts it again, waiting a second
and then twice as long each time, up to a minute; a watch that stayed
open a minute or more is followed by a second's wait again. Nothing is
read in between: the band, the pane and the status line keep the last
queue read until a watch prints the next, and an outcome decided
meanwhile is asked for then.
Where sluice has records of no branch, the pane says nothing has
been submitted yet, and that a submission shows there from when an agent
in a worktree runs `sluice submit <branch>` until it lands. Where sluice
can't be read, because it isn't installed or its watch fails, the pane
says why, in sluice's own words where it gave any (the error the watch
printed, else the first line it wrote to its error output, else how it
exited), and to ask Claude to set sluice up in the repository. The band
and the status line stay silent meanwhile, but for the error's line in
the band. While the board has no queue, each `/sluice` that opens the
pane starts the next watch at once rather than waiting, so a session
that sets sluice up partway through shows the queue as soon as the pane
is opened.
Where sluice isn't set up in the repository, with no records and no
branch, the host's own or a remote's as last fetched, holding
`.config/sluice.toml`, the watch says so and ends. The board drops any
queue, error or reason it held: the band and the status line stay empty,
nothing is forecast or collected, and it starts no further watch. `/sluice`
reads once more, the pane saying `Reading sluice…` while it does, then
`sluice isn't set up in this repository.` and `Ask Claude to set sluice
up in this repository.` Where that watch finds sluice set up, the board
shows the queue and follows it from then on.
Where the host's sluice has no watch, one older than 0.12, the band says
the board can't follow it, naming the version sluice gives:
`can't follow sluice 0.11.2: it has no watch; the board needs sluice 0.12
or later`, or `this sluice` where it gives none. The pane shows the same
line and `Ask Claude to upgrade sluice.` in place of the queue, and the
status line is empty, even where the board showed a queue before. The
board keeps starting the watch as above, and `/sluice` starts it at
once, so once sluice is upgraded the next watch's queue takes the line's
place, and an outcome decided meanwhile is asked for then.
A submission is this session's when its
`from.path` is the session's worktree, or the session's own `sluice
submit` / `wt submit` printed its number or its pull request.

## Naming a session's branch

The status line follows the session's worktree. When several agents share
one checkout, each working for a different branch whose submissions come
from other worktrees, the checkout can't say which branch is whose.
Whatever starts the session names it in the session's environment:

```sh
SLUICE_BRANCH=release claude
```

With no submission of its own, the session's status line then shows that
branch: `sluice: release · 3 queued · #12 testing 3/8 · 2 checking`, its
submissions in no combination under test, its oldest combination under
test, and the agents' checks held to it; `release · nothing queued`, or
`release · no records` when sluice has no records of it. The band and the
pane show that branch first, and the pane shows it even with nothing
queued. The variable is read when the session starts. A preview's command
gets `SLUICE_BRANCH` too, the branch the preview was made from, so a
session started there follows that branch. In herdr, the pane token
`sluice_branch` does the same for the herdr plugin.

This is a mod: Claude Code's function-hooks API, early access. It is kept
apart from the `sluice` plugin's skills so a Claude Code release that changes
the API cannot take the skills with it.

## Checks

The board is the moon project `plugin-board`, whose check-fast tasks are
`engine-types` (`tests/engine-types.sh`: the types' release is the pinned
Claude Code's), `validate` (`claude plugin validate --strict`),
`typecheck` (`tsc -p`) and `test` (`claude plugin test`), with the Claude
Code and TypeScript `devenv.nix` pins, a scratch home (`plugins/claude.sh`)
and no network. `tsconfig.json` types the modules against `engine-types/`, the
declarations the pinned Claude Code lays beside a mod it loads, so the gate
and an editor read the same ones. The engine leaves a mod's own
`tsconfig.json` alone; what it lays in `.claude-plugin/types/` ignores
itself.

To move the pin: change the version and the checksums in `devenv.nix`,
start a session of that release with `claude --plugin-dir
plugins/sluice-board`, and copy `.claude-plugin/types/claude-code` and
`.claude-plugin/types/claude-code-tools` over `engine-types/`. The check
fails, naming both, while the pin and the types' release differ.
