---
name: using-sluice
description: Land work through sluice, the merge queue for agents in worktrees. Use in a repository with a `.config/sluice.toml` when work is to be submitted, landed, merged or queued, or when a sluice submission failed, conflicted or seems stuck. Covers `sluice submit` and `wt submit`, waiting on or checking a submission, reading a failure's blamed tests and logs, `sluice exec` for tests in the worktree, a dev server or stack kept up in the worktree (in place of `wt step tether`), and `sluice preview`, `previews` and `release`.
---

# Using sluice

sluice is the only way onto a branch that `.config/sluice.toml` names under
`[branches."<pattern>"]`. You never merge into such a branch and never push
to it. You **submit** your worktree's head; sluice tests it combined with
everything queued ahead of it and lands it only if that combination passes.

## The rules

- **Never** `git merge`, `git push`, `git update-ref` or `gh pr merge` onto a
  branch sluice manages. Local updates are refused by sluice's git hook,
  which asks sluice's host process and refuses the update where it does
  not answer within ten seconds; pushes are refused by the forge's
  ruleset. Under Claude Code, the plugin's guard refuses such a command
  before it runs: it hands it to `sluice guard`, and sluice's host
  process judges it. Submit instead.
- Commit everything first. A worktree holding modified, staged or untracked
  files is refused (exit 2), naming each path.
- Submit from your own worktree, on your own branch. A detached HEAD is
  refused.
- Submitting again from the same worktree replaces your earlier submission.
- A branch whose policy requires a task the task runner keeps out of CI
  (moon's `runInCI: false`) can never pass, so every submission to it is
  refused (exit 2), naming the task and the policy's line. Let the task run
  in CI in your worktree, or drop it from the branch's policy in the same
  submission, and submit again; if neither is your change to make, tell the
  user.
- A submission whose own tree fails the settings check is refused (exit 2):
  its policy doesn't parse, no longer names the branch, or requires a check
  that no task gives, or it breaks one of sluice's rules for a release, whose
  name ends the line. Each line names the file and line, the gate, the check
  and why. Add the task or stop requiring the check, in the same work, and
  submit again; where it says to take the branch in, merge the branch first.
  See [references/submit.md](references/submit.md).
- In a worktree a submitter claimed, the session's note names the
  submitter's socket and the worktree's branch. There you commit your work,
  and the submitter submits it: never submit it yourself, by any command or
  script. sluice refuses any other submission from that worktree, or one
  that names it or its branch from elsewhere, and exits `7`: nothing was
  submitted.

Which branches sluice manages: `sluice overview` lists the branches with a
queue; the policy's `[branches."<pattern>"]` tables are the whole list.

## Submit

```sh
sluice submit --check main      # would it conflict? writes nothing
sluice submit --check main --head feature/x   # the same for a branch no worktree holds
sluice submit main --head feature/x --no-wait --json   # submit that branch itself, by name
sluice submit main              # submit, wait, exit with the outcome
wt submit main                  # the same under worktrunk; removes the worktree on landing
sluice submit main --subject "Batch review cards"   # one line saying what lands
```

`--subject` titles the pull request a submit opens, on a branch that takes
pull requests, and names the landing commit on any branch. Give a
Conventional Commit, such as `feat: batch review cards`, where the landing is
to read as a feature or a fix: by default it is the commit's first line whole.
Any other subject follows the submission's number,
`chore(land): #12 Batch review cards`. Without `--subject`, a pull request is
titled by your branch, and work submitted with none is named by the first line
of its last commit.

`--head` without `--check` submits a branch sluice lands on, such as a
feature branch, by name, in place of your worktree's head. `feature/x`
stands for the project's own branch here: name the branch as its policy
and its remote name it. It runs anywhere in the repository, a bare clone's
git directory included, and reads nothing of the folder it runs in. It
submits the branch as its policy holds it, the remote's revision where
the policy names a remote, and pushes nothing. `--check --head` on the
same branch forecasts the revision it would send. A branch no
`[branches]` table names, the target itself and a missing branch are
refused (exit 2); `--head` with `--worktree` or `--status` exits `64`.

Its record names the branch as both `from.worktree` and `from.head`, with
no `path` and no `session`. Its outcome goes to no session: no notice, and
no `sluice inbox` collects it anywhere. Read it with `sluice wait <id>`,
or from `sluice status main --all --json`: the submission whose
`from.head` is the branch, with its `notice`, `failed` or `conflict`, and
`tested.on`. When it fails, land a fix on the branch, then submit it by
name again. A worktree that has checked out the branch submits the same
work, so each withdraws the other's earlier submission: submit a branch
one way at a time. On a branch that takes pull requests, it opens or
updates the pull request from the branch, pushing nothing.

Exit codes: `0` landed, whatever failed after the landing (what failed is
on stderr, after `sluice: after the landing:`), `1` failed (this
submission was blamed), `2` a conflict or a refusal, `3` sluice itself
failed and the submission has not landed, or it could not read the forge
for five minutes and whether it landed is not known (the cause is on
stderr), `4` withdrawn, `5` still waiting (`sluice wait --timeout` ran out),
`7` refused in a claimed worktree (only its submitter submits it),
`130` stopped with Ctrl-C (the submission stays queued).

A waiting submit or `sluice wait` reads again through a forge's 5xx
answers, a pause apart, for five minutes. Past them it says `could not read
#12: sluice wait 12` and exits `3`; under `--json`, the error document with
that command in `next`. That is no outcome: never take it for a failure.
Run the command it names, which reads the submission's record again.

A submit whose push got no answer exits `3` with an error of kind
`unanswered`, with the `ref` and the `head` that the remote may hold. That
is no refusal: run the same submit again, which makes nothing twice. A push
that the remote refused is of kind `internal`, in the remote's words.

sluice's own host process moves the queue: a submit tells it of the
submission, starting it where none runs, and it ends once the host's
queues are empty. Nothing needs to be installed or kept running for it,
though a machine that runs queues for other hosts may keep `sluice daemon`
running. A verdict
takes from a minute to most of an hour, and an agent whose submission
holds its session hears nothing meanwhile: no message, no word from the
user. So an agent submits with `--no-wait` and waits with `sluice wait`,
which follows the host process, in its harness's background:

```sh
sluice submit main --no-wait --json        # {"id":12,"branch":"main","ahead":[...],"wait":"sluice wait 12 --branch main"}
sluice wait 12 --branch main --timeout 9m --json   # its `wait`, in the background, again for as long as it exits 5
sluice wait main --timeout 9m --json       # this worktree's last submission to main
sluice wait main --pull-request 41 --timeout 9m --json   # a pull request's answer's `wait`, from any folder
```

Start each `sluice wait` as a background command (in Claude Code, the Bash
tool's `run_in_background`): it brings you back when it exits, and a
message or the user reaches you while it runs. Start it again the same way
for as long as it exits `5`. Only where your harness runs nothing in the
background, run it in the foreground, its timeout a minute under your tool
call's limit, and end no turn while the submission is undecided. A
waiting `sluice submit main` is for a person at a terminal or a script,
which nothing else needs to reach.

Under worktrunk, one command submits and waits, started the same way:

```sh
wt submit main --timeout 9m --json         # in the background, again for as long as it exits 5
```

Its first run submits, as `sluice submit main --no-wait` does, with that
answer on stderr, then follows the submission as `sluice wait main` does,
with the same output, record and exits. Run again, it submits nothing
where the worktree's submission stands: queued, under test or landed, of
the revision a submit from the worktree would send now, or its pull
request open and ready there. That revision is `sends` in `sluice submit
main --status --json`. It follows that submission, and once it lands it
releases the worktree and removes it, at once when it had already landed.
`sluice wait` removes nothing, so never wait with it and then remove the
landed worktree by hand. `wt submit main --no-wait --json` run again
answers with what stands, as `wt submit main --status --json` prints it,
and submits nothing. Only a new head submits again: where a submission
stands, `--after` or `--priority` exits `64` and names `sluice amend
<id>`. `--timeout` with `--no-wait`, `--check` or `--status` exits `64`
too. A new commit, or a submission that was blamed, conflicted or was
withdrawn, is submitted again.

Each `sluice wait --json` prints the submission's record however it ends:
read its `state` and the exit. Exit `5` leaves it `queued`, `waiting`, `testing`, `passed` or
`landing`; run the same command again. On a branch that takes pull
requests, a wait that ends with exit `5` before sluice queued the pull
request here prints the pull request's document, not a record: run the
command in its `wait`, `sluice wait main --pull-request 41`, which
follows that pull request from any folder. Never search `sluice status <branch>`'s
listing for `landed` or `failed`: a decided submission leaves that listing,
and a loop waiting for it there never ends. `sluice status 12 --json` reads
the record once without waiting, with `notice`, the inbox's one line, once
it has landed, failed or conflicts; `sluice submit main --status` reads this worktree's last
submission or its pull request.

A session that starts again, after a restart or on another host, runs
`sluice inbox` once to collect the outcomes of its submissions, in place
of keeping a `sluice wait` for each. It hands over every outcome still
owed to this worktree, on any branch, a landing, a blame or a conflict,
each printed as its notice, the line a round types into the session's
pane, then what `sluice wait <id>` prints, which for a check that failed
on this computer ends with its last lines, then the line naming its key,
`12:landed`, `13:failed` or `14:conflict`. Act on each outcome, then
confirm it with `sluice confirm <key>`. An outcome stays owed until it
is confirmed: the notice typed into the pane, a wait that reported it
and every `sluice inbox` hand it over and confirm nothing, so the next
`sluice inbox` hands over again whatever was not confirmed. Confirming
an outcome also confirms this worktree's earlier outcomes in its store,
whatever their branch, since it moves the worktree's position there. So confirm each one after
you act on it, in the order the inbox gives them, never a later one
first. With nothing
owed it prints nothing and exits `0` (`{"outcomes":[]}` under `--json`).
It exits `3` when a branch's records or a store could not be read,
after handing over the rest. An outcome nobody confirms expires after a week, and is
still owed: `sluice inbox` says so, and `sluice status <branch>` shows it.

```sh
sluice inbox                              # once, when the session starts again
sluice confirm 12:landed                  # once you have acted on #12's landing
sluice inbox --json                       # {"outcomes":[...]}, each the submission's record and its delivery
```

A tool that keeps its own position in a store of its own, such as flume
host, reads the outcomes of one drive's store with `sluice outcomes
--drive <id> --after <number> --json` in place of the inbox, the drive
`local` where it names none. It gives every outcome of the repository in
that store past the number, in the store's order, and `position`, one
number, which the tool saves with what it does with them and gives back
as `--after` next time.
It records nothing and holds no position for its reader, so a session
in a worktree uses `sluice inbox` and `sluice confirm`.

Several worktrees whose heads must go in together, such as a set of
approved feature branches, are submitted as one act: `sluice submit main --worktree
../a --worktree ../b`, with one `--subject` per `--worktree`, in their
order, or none. sluice queues all of them, in that order, or none,
and forms no combination on any of them until every one is queued. Once
queued, each is its own submission: blamed, withdrawn and waited on
(`sluice wait <id>`) alone. See [references/submit.md](references/submit.md).
A submit's answer gives its `wait`, the command that follows it from any
folder, with the branch named: `sluice wait 12 --branch main`. A number
more than one branch holds names the submission the worktree you run in
submitted, where it submitted that number on one of those branches alone.
Elsewhere, `sluice wait`, `status`, `amend` and `withdraw` refuse it,
naming each branch, and `--branch <branch>` names the one you mean, as
`sluice wait 26 --branch main`.

A `--no-wait` submission moves with nobody waiting on it: sluice's host
process, which the submit told, runs its rounds. `sluice wait` follows it,
and `sluice step main` asks the host process for one round of the branch.
Do not submit again to move it: a second submit from the same worktree
replaces the first. On a pull-request branch, `--no-wait --json`
answers `{"id","branch","ahead","pull_request","wait"}` when sluice queued
the pull request at once, its conditions holding, and otherwise
`{"pull_request","branch","state","wait"}`, `state` what the pull request
waits for. Either way, `wait` is the command to start in the background,
`sluice wait main --pull-request 41`, again for as long as it exits `5`.
It follows the pull request by its number from any folder of the
repository, and, once sluice queues it, its submission, whose record it
prints under `--json` from then on. Where another host leads the
branch, and so takes its pull requests in, that document,
and the wait's until it ends, also gives `taken_in_by`, `{"host"}`, the
host that leads the branch, and `queue`, where that host holds the pull
request: `submission` and `state` once it is taken in,
what is `ahead` of it in that host's order, and `waits_for`, what it lacks
before it is taken in, or taken in again. `queue.submission` is the
number on the host that takes the request in, never one to hand to
`sluice wait`: on this host that number may name another submission, or
none. The wait ends as the pull request lands or is sent back there;
don't submit again to move it.

A submission that sits at `queued` while another is testing is waiting its
turn. `sluice status <branch>` says `testing N at once (up to M)`. N is one
on a branch with `batch = true`, which tests one run at a time. It also drops
after failures, halving for each blamed submission and climbing back one per
pass. The host's allocation of cores and memory (`[runs] cores` and
`memory`) is shared by every branch, every `sluice exec` and every preview
together, every repository's on the host, each counting its cost against
it: another repository's queue can hold yours back while the host is
full. Submitting again fixes none of
these. If unrelated
submissions keep failing the same check, read its log for a cause in the
tests or the host, such as two runs writing the same directory, and tell the
user.

### A branch whose queue is on the remote

When the policy has `[signers]`, a branch with a `remote` keeps its queue on
the remote, shared by every host that submits to it. There, a `--no-wait`
submission goes on without you: push it and you may stop, close the laptop
or end the session. Another host, or a machine that keeps `sluice daemon`
running, lands it, and `sluice status <id>` reads the outcome from the remote
whenever you look.

- `sluice step <branch>` printing `elsewhere` means another host runs the
  branch's queue: nothing is wrong, and stepping again does not help.
- A failure names its system when the branch requires more than one:
  `failed: cli:build (macos-arm64)`. Reproduce it on a host of that system,
  or read its log; `sluice exec` here runs this host's system only.
- A result counts only when a host the branch trusts signed it. If your
  host has no `[signing]` key, or the branch does not trust your host's
  signer (as `main` often does not trust agents' hosts), your runs do not
  decide it; the branch's own executors run the checks.
- `sluice status <branch>` saying the remote could not be reached shows the
  queue as last fetched; it moves on when the remote is back.

On a branch with `[branches."<pattern>".pull_requests]`, `submit` pushes your
branch and opens or updates its pull request instead, titled by `--subject`
or by your branch's name; the pull request joins
the queue once its reviews and checks hold. See
[references/submit.md](references/submit.md).

## Agents you start in worktrees

A background agent you start to work in a worktree, with the Agent tool's
`isolation: "worktree"` or in one you made, knows only the prompt you give
it. Tell it there to commit its work when it is done and submit it through
sluice from that worktree, with `sluice submit <branch>` naming the branch
it lands on, waiting as above (`--no-wait --json`, then `sluice wait <id>
--timeout 9m --json`, or the answer's `wait` on a branch that takes pull
requests, or under worktrunk `wt submit <branch> --timeout 9m --json`, in
its background, again for as long as it exits `5`), and to report the
outcome to you. The rest of the prompt is yours, written for
the work.

Work left committed in a worktree whose agent has ended is submitted by an
agent you start in that worktree, told the same. It is the one that can
fix a failure or a conflict there. Never ask the user to run `sluice
submit`, in that worktree or any other.

A way on that sluice prints, such as `the agent working in fix-a fixes it
there and submits again`, is for the agent it names: tell that agent, or
start one in that worktree, and never hand it to the user.

## When it fails

Read what sluice printed, then the log it names. `failed: <task>` means
your submission broke that test **in combination with what was ahead of
it**; sluice has already checked the entries ahead passed on their own.

1. Open the log path printed after `log of <task>:` (also
   `failed[].log` in `sluice status <id> --json`). When it doesn't say
   why, open the one after `log of the run:` (`run_logs[].log`): what the
   whole run printed, the task runner's own lines included. `no log of
   the run` means what the run printed was gone before sluice read it.
2. Reproduce in your worktree with `sluice exec <branch> -- <command>`, the
   repository's own command for the failed test alone, under the same
   limits. If `sluice exec` itself goes wrong, find out why
   and tell the user; don't route around it.
3. Fix, commit, submit again.

A **conflict** names the paths and the submission it conflicts with. Run
`sluice refresh <branch>` first, so this host's copy of the target branch
holds what landed; then merge or rebase it into your worktree
(`origin/<branch>` for a branch on a remote), resolve, commit, submit
again. Don't wait for the submission to find it: `sluice exec` says
`would conflict: …` before it runs, and when told your work would conflict
(by the board, or a forecast), merge the branch in then, while it is small. Details and every state: [references/verdicts.md](references/verdicts.md).

## Seeing the queue

```sh
sluice overview                 # every branch: depth, what is testing, latest landings and blames
sluice overview --json          # sluice/overview@1, for scripts
sluice status main              # one branch's queue; --all for every submission it has had
sluice refresh main             # main as its remote holds it now, fetched by sluice host
```

sluice host is the one fetcher of the repository on this host. Where you
need a branch as its remote holds it now, run `sluice refresh <branch>`,
never `git fetch`: refreshes within 10 seconds of a fetch share it, and
while the remote refuses, it prints the copy, its age and the remote's words
and exits 3.

A submission's `from.path` is the worktree it came from: filter
`branches[].submissions[]` on your worktree's path to find yours.

## Tests while you work: `sluice exec`

Pick the form by what you want from the run:

1. **While iterating**, run the targets you touched through sluice:

   ```sh
   sluice exec main -- moon run catalog:test     # or: -- npm test
   ```

   It covers uncommitted edits, uses moon's cache, records nothing, and is
   the fast loop. Going through `sluice exec` rather than straight to moon
   counts its cost against the host's allocation with every repository's
   queue, waits while the host is full, and gives your worktree
   ports no other worktree holds. Run suites this way, so the sessions on
   one host take turns rather than all running at once.
2. **Before you end**, run the quick checks of each project you changed, and
   of no other: its format, its lint and its type check, and the tests of
   what you changed, each as
   `sluice exec <branch> -- <the repository's own command>`. A formatter runs
   by itself. The merge queue runs every check that the merge requires, so
   never run `sluice exec <branch>` with no command after it, unless your
   task is to verify a change.
3. **When your task is to verify a change**, to get the gate's own verdict
   early: with the work committed, run

   ```sh
   sluice exec main
   ```

   It runs the branch's required tasks that your own changes affect since
   your worktree left the branch, your uncommitted files included, with
   the tasks that depend on them. What the branch landed since is not
   yours. That is the whole gate: every task your change does not touch
   has the same key (the task plus a hash of its inputs) it passed under
   when the tip landed, so you do not need to run everything. A task
   sluice passed on the same files is replayed from moon's cache, and a
   replay sluice holds no pass for runs again in the same command, so what
   it says is what the gate would read. Commit first: only a run of a
   clean worktree is recorded.
4. **Whether that run saves the submission any work** depends on the
   branch's `trust` in `.config/sluice.toml`. It is recorded, as an `open`
   run, only when the worktree holds exactly its head. A submission reuses
   it only when the branch trusts `"open"` and has not moved since. Without
   `"open"` (sluice's own `main`, for one) it is feedback only, and the
   submission runs the affected tasks again.

Name targets as `project:task` or a single tag, `#task-tag`.

sluice's host process runs the tests, the command and the equip steps,
and `sluice exec` prints their output as it comes. Ctrl-C on `sluice
exec`, or the command killed, ends its run, and the run ends if sluice's
host process stops; nothing of `sluice exec` runs on without it.

`waiting: the host is drained; sluice undrain opens it` means that whoever
runs this host closed it to new checks before a restart. Nothing is wrong
with your work. Leave the command running: your check starts by itself once
the host opens, and where a service manager keeps sluice's host process, the
command waits through the restart too. A submission made meanwhile is
queued, and starts the same way. Never run `sluice undrain` unless the user
asks for it: it starts checks that the restart would then end.

`sluice release` ends what your runs left up and frees the ports; release
before removing a worktree by hand (`sluice exec <branch> --release` runs
and releases in one go). See [references/exec.md](references/exec.md).

When runs wait while the host is full, or a heavy check slows the host,
read `sluice costs <branch>`: each check of the gate with the cost it
takes on this host, what `[costs]` declares cut to the host's
allocation, or the even share, beside the cores, peak
memory and wall time its last results on this host used. A host that
hides its processes' environments, as macOS does, measures no check
under moon and says so; read it on a Linux host. What it shows decides
nothing: a run counts at its declared cost.

## A slow check at a landed revision: `sluice check`

Some checks are too slow for a gate, such as an end-to-end suite. To have
one run at a revision the branch has landed, ask for it by its task or
tag, by a commit or a tag of git's:

```sh
sluice check v0.42.0 --check '#check-e2e'                       # ask, and see where it stands
sluice check v0.42.0 --check '#check-e2e' --wait --timeout 9m   # follow it; 5 while it goes on
sluice check v0.42.0 --check '#check-e2e' --status              # where it stands, asking for nothing
sluice check 4f1c9ae --check cli:build --again --wait           # run it once more, though it passed
```

- It is for landed revisions only. For work in your worktree, use
  `sluice exec`; sluice refuses a revision the branch does not hold, exit
  `2`. `--branch <branch>` names the branch where it is not the default.
- Ask only when the check is wanted: nothing takes an ask back. Asking
  again joins a run under way and is answered from a pass; it runs a
  failed check again, so read `why` and the log first.
- `--wait` exits `0` when every check passed, `1` when one failed, and `5`
  when `--timeout` ran out, the checks still going. `--json` gives one
  document for a tool, whose keys are in
  <https://agentplot.github.io/sluice/reference/commands/#sluice-check>.
- To only know where a check stands, use `--status`: it starts nothing
  and exits `0` wherever the check stands. `not asked` means no result of
  it counts there and no ask for it stands. A tag nobody asked for there
  reads so even where its tasks passed, so name the tasks. It asks no
  remote: where it refuses a tag, name the commit. `passed over` means the
  branch's `after_merge` list ran at an older commit and then at the newer
  one it names, so read the check there.
- A branch's table can name checks in `after_merge`: sluice asks for them
  itself after each merge, so don't ask for them again. `sluice status
  <branch>` shows where they stand, and each that failed until it passes at a
  newer commit. A failure there blames no submission and undoes no merge. Tell
  the user, or fix it as work of its own.
- `--again` is for one case: a release refuses a landed commit because a
  check's files or its signed result are gone, and names this command. Run it
  as the refusal gives it. The check runs once more and pushes its files. The
  next landing names the new result, so the release goes by that one.
  Never use it to turn a failed check into a pass: no merge and no plain ask
  reads its result.
- `waiting` comes with why. One that says no machine may run it needs the
  policy or a machine changed, so tell the user rather than ask again.

## Servers in your worktree

A dev server or stack you keep up while you work is started by
`sluice exec <branch> -- <script>`, which brings it up on your ports, hands
it off and exits, and stopped by `sluice release`; never by
`wt step tether` or a worktrunk hook. Your worktree gets ports and
`SLUICE_PLACE` but no `SLUICE_NAME_<NAME>`, which only a preview gets:
default each name, `${SLUICE_NAME_WEB:-web-$SLUICE_PLACE}`. See
[references/servers.md](references/servers.md).

## Previews

`sluice preview <branch> <revision>` brings up a revision the branch has
**landed** on the repository's own stack, at addresses a person opens, until
`sluice release <preview>`. Queued heads and combinations under test are
refused. See [references/previews.md](references/previews.md).

## Branches

A branch sluice lands on, such as a feature branch, is made and deleted by
sluice, never pushed or deleted by hand:

```sh
sluice branch create <branch> --from main   # at main's revision, on its remote if the policy names one
sluice branch delete <branch>               # once it has landed into main and nothing is queued on it
```

Name a new branch as the project names its branches: read `git branch -r`,
the policy's `[branches."<pattern>"]` tables and any CONTRIBUTING file
first, and pick a name the policy's patterns match. The names in this
skill, such as `feature/x`, are placeholders, not a scheme to adopt.

Where `create` is refused because an ended piece of work still holds the
name, the refusal gives the command that frees it, `sluice branch set-aside
<branch>`: it moves the old branch to `ended/<branch>`, with every commit
kept. A submit refused because another host leads the branch is no fault of
your work: submit on that host, or tell the operator, whose
`sluice branch lead <branch> --from <host>` moves the lead.

Each refusal says why; `--into <branch>` names another branch it
landed into, and `--json` gives the revision made or deleted.

## Amend and withdraw

```sh
me="${SLUICE_AGENT:-$(git branch --show-current)}"
sluice amend 14 --after 12 --as "$me"     # land after #12
sluice amend 14 --priority 1 --as "$me"   # higher goes first; the default is 0
sluice withdraw 14 --as "$me"
```

`--as` must match the agent recorded on the submission (`from.agent`):
`SLUICE_AGENT` when it was set at submit, else the branch name. A
submission's order is fixed once it is under test.

A withdrawal that answers `asked to withdraw #14` is not done yet: the
submission is landing, or another host leads the branch. It can still land,
so run `sluice wait 14`, which tells its end.
