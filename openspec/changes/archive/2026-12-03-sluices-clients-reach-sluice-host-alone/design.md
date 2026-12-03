# Design

## Context

See proposal.md for why. The design this change builds is the research of
2026-11-20 in agentplot/blueprints,
`design/research/2026-11-20-concurrency-and-process-ownership.md`, and its
per-tool target. sluice's row there: the host process serves overview,
status and follow from what it holds, and its clients are `sluice`
commands and the herdr plugin's one follow per user. The accepted claims
that bind it are `one-resident-per-tool`,
`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`,
`reads-go-through-the-resident@69134e5825d7`,
`the-service-manager-starts-each-resident@d0e66e466414`,
`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`
and
`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process@654dbdd80fb0`.

The inventory at
`~/.local/state/boomdrive-unstick/reviews/sluice-command-programs.md`,
read on main at `028928cc`, lists each program that a client starts, with
its file and line, its trigger and its rate. The section "Every caller,
and what it becomes" below takes each of its rows in turn.

What main holds now:

- Each read, change, wait, watch and session command already goes over
  the socket (`src/main.rs`, `src/asks.rs`). These commands open no
  repository.
- The subscription serves many folders on one connection. It takes
  `add`, `remove` and `forecast` lines (`host_process/subscription.rs`).
  `sluice overview --json --watch --stdin` is its client for the herdr
  plugin.
- `sluice host` watches each repository it holds with
  notify-debouncer-full: the common folder for `packed-refs`, its
  `refs`, each linked worktree's `HEAD` and sluice's records
  (`host_process/watch.rs`). The minute's backstop reads a repository
  where the watch is refused.
- `sluice host` still starts git to read: five calls for a worktree's
  session and three for who collects outcomes
  (`profiles/worktrunk/mod.rs`); three to find a hooks folder
  (`protect.rs`, `located`); `git worktree list` and `git status
  --ignored` for a place (`profiles/places/worktrees.rs`); `git rev-list`
  and `git rev-parse` for the commit that landed a revision
  (`profiles/local_refs.rs`, `landed_by`); `git rev-parse` for a
  worktree's top and for a revision (`profiles/mod.rs`, `worktree_top`
  and `revision_in`); and `git ls-remote --get-url` with `git config
  --get-urlmatch` before each call to a remote
  (`profiles/pushed_refs/transport.rs`, `reached`).
- gix is at 0.89 with the features `basic` and `revision`.

The change `sluice-runs-on-the-residents-skeleton` lands first. It moves
`sluice host` onto `weir-resident`: its workers start through
`Children`, a command's children through `Direct`, and each seam to a
real program takes the skeleton's `Run`. It moves the starts of `sluice`
and `wt` in `wt-submit` onto `Direct`; this change takes the starts of
`sluice` and of `wt config show` away. The code stage reads each file
again at that change's landing, and works from the items this design
names, not from line numbers.

## Goals / Non-Goals

**Goals:**

- No client of `sluice host` starts git, `gh`, `wt` to read, a token
  command or another tool to read anything. Each read is an ask of
  `sluice host`, or a field of the one subscription.
- `sluice host` starts no git to read a worktree, a branch, a head or a
  remote's address.
- A read that changes reaches its client on the subscription when its
  file event comes, with the minute's backstop. No client polls sluice
  or git.
- A measure, before and after, of the processes started each minute on
  deneb under one agent's session.

**Non-Goals:**

- The resident's skeleton, as proposal.md says.
- A pool's job, `sluice supervise` and `sluice credential`, as
  proposal.md says.
- A check of a pattern: no lint list, no ban of `Command::new` and no
  count of programs in the gate.
- Transition code. A client and its `sluice host` are the same release.
  No request is kept for an older client, and no older form of a
  plugin's line is read.

## Decisions

### sluice host reads a worktree, a branch, a head and a remote's address with gix

Each read that `sluice host` makes through a git process today becomes a
read through gix, in its own process:

| Read | Today | With gix |
|---|---|---|
| A worktree's session: head, branch, files checked out, top, uncommitted paths | `rev-parse --verify HEAD`, `symbolic-ref -q --short HEAD`, `rev-parse --is-inside-work-tree`, `rev-parse --show-toplevel`, `status --porcelain=v1 -z --untracked-files=all` | `gix::discover` from the folder; `head_id`, `head_name`; `workdir`; `status` with untracked files |
| Who collects outcomes in a folder | `symbolic-ref`, `rev-parse --is-inside-work-tree`, `rev-parse --show-toplevel` | the same reads as the session, with no status |
| A worktree's top, from a folder | `rev-parse --show-toplevel` | `workdir` of the discovered repository |
| A revision named in a folder | `rev-parse --verify --quiet <rev>^{commit}` | `rev_parse_single`, peeled to a commit |
| A repository's hooks folder, and whether a worktree tracks it | `rev-parse --git-path hooks`, `rev-parse --git-common-dir`, `worktree list --porcelain` | `core.hooksPath` from the configuration, else `<common>/hooks`; the common folder; each worktree's base |
| A place's entry: its revision and its lock | `worktree list --porcelain -z` | the worktree proxies: `base`, `id`, the `HEAD` each holds, `lock_reason` |
| Whether a place is clean | `status --porcelain --untracked-files=all --ignored` | `status` with untracked and ignored files emitted |
| The commit that landed a revision | `rev-list --first-parent --ancestry-path`, `rev-parse <commit>^1` | a first-parent walk from the tip that stops at the revision |
| A remote's address as git reaches it, and a stored header for it | `ls-remote --get-url`, `config --get-urlmatch http.extraheader` | the remote's URL as gix's own remote rewrites it by `insteadOf` (`Repository::remote_at`); each address parsed by `gix::url::parse`, and the `http.<url>.extraHeader` sections ranked as git ranks a URL's matches, which gix does not give |

The workspace takes gix's feature `status`, which brings its directory
walk and its ignore rules. A status read gives the same entries, in the
same `XY path` form, that `dirty` parses from git today, so the session
document a submit writes does not change. Each read runs on the blocking
pool, through the core's seams, as the reads it replaces do.

Option not taken: keep git for these reads and cache their answers.
A cache still starts git at each change, and the reads that a worktree's
line needs come at every commit of every worktree followed.

### git stays a worker only where it reaches a remote or changes the repository

`sluice host` still starts git to fetch, to push and to list a remote's
refs (`ls-remote --refs`), to form a combination's tree (`merge-tree
--write-tree`), and to add, unlock, remove or prune a worktree. Each runs
as a worker of `sluice host`.

Options not taken:

- gix's own transport for `ls-remote` and fetch. Every call to a remote
  runs under one retry policy, one limit, sluice's credential helper and
  one process group (`every-call-to-a-remote-runs-under-one-retry-policy@eed044751088`).
  A second transport for one kind of call would split that. These calls
  run at a round or once a minute for each repository, not at a client's
  ask.
- gix's merge for the combination's tree. It writes objects, it is no
  read, and its conflict output must match git's paths exactly. It is
  for a later change if a measure shows `merge-tree` matters.

The brief names "a remote" among the reads. This design reads it as a
remote's address and its stored settings, which are on the host. A call
that reaches the remote's server stays git.

### A subscription follows a worktree

The subscription takes a new line from the client,
`{"worktree": "<folder>"}`, and `{"remove": "<folder>"}` ends it, as for
`add`. A folder's worktree and its documents are two follows. An `add` of
the folder, and a document that ends the folder, replace or end its
documents alone, and keep its worktree followed: the herdr plugin follows a
pane's worktree first and adds the worktree's top after. `remove` ends
both. `sluice host` sends a new kind of line:

```json
{"worktree": {"folder": "/w/a", "repository": "/r/.git", "top": "/w/a",
  "branch": "unit/a", "head": "3f1c…", "ahead": {"main": 2, "bolt/x": 0},
  "remotes": {"origin": "https://github.com/o/r.git"}}}
```

- `repository` is the common folder, absolute with no links; null for a
  folder in no repository, which then leaves the subscription. Only a
  folder that no folder up from it holds a repository in reads so.
- `set_up` says whether sluice serves the repository: the host's index
  lists it, or its records list a branch, or a revision the host holds
  has the policy, read with no remote asked. `sluice host` follows a
  folder only in a repository sluice serves. A folder in any other gets
  its one line with `set_up` false, which ends the follow, and the
  repository is noted nowhere and its remote asked nothing. herdr follows
  every pane's folder, so this keeps the host's index and its remote asks
  to sluice's repositories.
- `error`, present only where the last read failed, gives the failure's
  words, and the other fields stay as the last read that did not fail
  gave them. A read that fails ends no follow: `sluice host` reads again
  at the next event or its backstop, as a refused read ends no watch
  (`a-refused-read-ends-no-watch@ea8e09104f65`).
- `top` is the worktree's top; null in a bare repository or its git
  folder. `branch` is null for a detached head. `head` is null where the
  branch has no commit.
- `ahead` gives, for each branch that the repository's overview lists,
  how many commits of the head are not on that branch's revision as
  `sluice host` holds it.
- `remotes` gives each remote's address as it is configured, before any
  rewrite, as `git remote get-url` gives it.

`sluice host` reads the line when it is asked, and again on the file
events it already gets for the repository: its `refs`, `packed-refs` and
each linked worktree's `HEAD`. The watch adds the common folder's own
`HEAD`, for a main worktree, and its `config`, for the remotes. It also
reads the line again when a round moves a branch of the overview, since
`ahead` changes then. At the host process's one backstop, its edge's
tick once a minute (`IDLE_ASK`), it reads each followed worktree's line
once; a follow holds no timer of its own. It sends a line only where the read
differs from the last line sent on that connection. Lines of one
repository's worktrees share the repository's watch: a new follow adds
no watch where the repository is watched.

The line is no forecast. A forecast stays the reader's ask, on the
subscription or by `sluice submit --check`
(`a-forecast-goes-to-the-reader-that-can-act-and-sluice-keeps-none@45e677ba2813`).

Options not taken:

- The worktree's fields in the overview document. The overview is of a
  repository and is shared by its subscribers. A worktree is of one
  folder. Putting it there would send every subscriber each worktree's
  commits.
- The head and the count sent back with each forecast alone. The clients
  need the count before they ask a forecast, and the head's move to know
  when to ask.

### The watch command takes `worktree <folder>`

`sluice overview --json --watch --stdin` reads `worktree <folder>` on its
input, sends the ask, and prints each `worktree` line as it comes. It
already ends only when its input closes and it serves no folder, so a
client can give all its lines at the start and close its input.

### The client half of `main` moves into the library

`main`'s client functions, `read`, `change`, `watch`, `wait` and
`session`, move into the library as `asks::run`, which takes the parsed
command line and its writers and gives the exit. `main` calls it.
`wt-submit` calls it too, in its own process, for each `sluice` command
it ran before: `submit --status --json`, `submit`, `submit --no-wait`,
`wait` and `release --worktree`. Its `Tools` keep their shape: `sluice`
writes to the process's own output, `sluice_output` to a buffer, and
`release` writes its standard output to standard error, as now.

Options not taken:

- Requests of `wt-submit`'s own. They would say the same as `sluice
  submit` and `sluice wait` by a second path, which
  `wt-submit-is-sluice-submit-and-removes-the-worktree-on-landing@96ff9eeebca7`
  rules out: its output and exit are `sluice submit`'s.
- `sluice` started by path. That is what this change takes away.

### wt-submit reads worktrunk's setting from its file

`removes_on_landing` reads `[merge] remove` from
`$XDG_CONFIG_HOME/worktrunk/config.toml`, else
`~/.config/worktrunk/config.toml`, the user config file that `wt config
show` reads it from today. A missing file, a missing key or a file that
cannot be read means remove, as now.

Options not taken: `sluice host` reading the file, which gains nothing
for a setting of the client's own; `wt config show`, which starts `wt`.

### A worktree's release asks sluice host alone

`sluice release` of a worktree asks only a `sluice host` that answers,
as now. Where none answers, it prints `no sluice host answers: nothing
was released`, or with `--json` the release document with `released`
false and that reason, and exits 0. Its own path in the client goes: the
binding that `main` opens for it, the `Unasked` host process it uses,
and its fetch, its token and its `git rev-parse`. `sluice host` runs
`exec::release` as before.

Exit 0, because `sluice host` never ends idle while it holds a part of
the bound (`an-idle-host-process-ends@6928bb83d559`), so no host that
holds a place has ended; and a place whose working copy is gone is
released once and freed by the next `sluice host`
(`a-place-whose-working-copy-is-gone-is-released-once-and-freed@8f15fe78307a`).
So `wt submit` goes on to `wt remove` after it.

Options not taken:

- Exit 1. `wt submit` would then keep a landed worktree that nothing will
  release, and an agent's retry would meet the same answer.
- Start `sluice host` to release. The claim
  `a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process@654dbdd80fb0`
  forbids it for a release that frees nothing, and the client cannot
  know that it frees something without asking.

What is lost: on a bare install with no `sluice host` running, a worktree
that sluice holds nothing for does not run the default branch's release
command. The release command runs whenever a host answers, and under a
service manager a host always answers.

### The git hook's script starts sluice only to decide

The shim becomes:

```sh
#!/bin/sh
# sluice: refuses updates to branches sluice protects (docs: branch protection). Installed by sluice.
input=
while IFS= read -r line || [ -n "$line" ]; do
  input="$input$line
"
done
d=${0%/*}
case "$1 $input" in
prepared*" refs/heads/"*)
  if [ -x '<sluice>' ]; then
    printf '%s' "$input" | '<sluice>' hook reference-transaction "$1" || exit $?
  else
    echo "warning: sluice's branch protection is installed but <sluice> is missing" >&2
  fi
  ;;
esac
[ -x "$d/reference-transaction.pre-sluice" ] || exit 0
printf '%s' "$input" | "$d/reference-transaction.pre-sluice" "$@"
```

`read`, `printf`, `[`, `case` and the parameter expansion are the
shell's own. git runs a hook by its path, so `${0%/*}` is the hooks
folder. The shim starts `sluice` only where the prepared transaction
names a branch, `refs/heads/`, the one kind of ref the protection
judges: git 2.54 deletes `AUTO_MERGE` in a second transaction at each
commit, and a commit on a detached head names `HEAD` alone, and neither
can move a protected branch. One commit on a branch then starts three
shells for each transaction and one `sluice`, where it started three
shells, three `cat`, three `dirname` and three `sluice` for each. `sluice
host` puts the new shim in place at its first request in each
repository, as it puts back any shim whose text differs; no code is
added for the older shim.

`sluice hook` keeps its rule for other states: it reads its input and
decides nothing. Option not taken: skip `sluice` in the shim where
`SLUICE_HOST_PROCESS` is set. Whether that variable names a live host
is `sluice`'s to judge, from the pid and the start time.

### The Claude Code guard asks sluice host through `sluice guard`

`guard.sh` becomes a filter and a hand-over:

- It reads its input with `IFS= read -r -d ''`, the shell's own.
- It tests the raw input with `[[ =~ ]]` for `git` followed by `push`,
  `merge` or `update-ref`, or `gh` followed by `pr` and `merge`, in the
  loose form that also matches JSON escapes between the words. Any other
  Bash call exits 0 with no program started.
- On a match, where `command -v sluice` finds one, it runs `exec sluice
  guard` with the input on standard input. The shell becomes `sluice`,
  so the call is still one process.

`sluice guard` is a hidden command. It reads Claude Code's input, takes
`.cwd` and `.tool_input.command`, and sends a `guard` request with the
folder and the command. `sluice host` parses the command as `guard.sh`
parses it now: segments split on `;`, `&&`, `||` and `|`, leading
assignments, `cd`, `git -C`, git's own options, and the subcommands
`push`, `merge`, `update-ref` and `gh pr merge` with their arguments. It
resolves `HEAD` and a push with no refspec to the branch checked out in
the folder, with gix. It judges each destination against the patterns of
the policy committed at the folder's head, read with gix, as
`protected.sh` reads them now. For `gh pr merge`, it finds the base among
the open pull requests it holds for the repository, by number or by the
head branch; where it holds none, it refuses where the policy takes pull
requests on any branch, as the script does now when `gh` reads no base.
It answers the reason to refuse, or nothing. `sluice guard` prints the
`PreToolUse` deny document, or nothing, and exits 0. A request that
fails lets the call through, as the script does now with what it cannot
read.

### Each client's ask has a read deadline of its own

A client in another tool's way waits for `sluice host`'s answer for a
deadline of its own, short and named in the code, so a slow host never
stalls a push or a session's start. `sluice guard` waits `GUARD_WAIT`,
three seconds, for its judgment: past it, it says so on its standard
error and lets the call through, as it does where no host answers.
`sluice protect --list`, the session note's read, waits
`PROTECTED_WAIT`, three seconds: past it, it says so and exits 3, as
where no host answers, and the note says nothing. The deadline is the
connection's read timeout for the one answer, and a host that passes it
fails the ask as `Unanswered`, naming the host and the deadline.

The parser moves into Rust with its cases as unit tests: the cases that
`plugins/sluice/tests/hooks.sh` states today. The plugin's test keeps
the filter's cases and checks that a match reaches a `sluice` on its
`PATH` with the input whole.

Options not taken:

- Keep the parser in shell, with one `jq` and one `sluice` read for the
  patterns and the branch. Each candidate call would start two or three
  programs, and the parser would stay untested in Rust beside the
  protection it mirrors.
- `sluice guard` as the hook's command itself. Where sluice is not
  installed, each Bash call would fail with a hook error.
- A forge read of the pull request for each `gh pr merge`.
  `one-forge-read-per-repository-per-interval@b3b6757cea2d` forbids a
  forge read for each client request.

### The session start note takes the patterns from `sluice protect --list --json`

`sluice protect --list` is a new read form of `sluice protect`. In a
folder, `sluice host` answers the patterns of the policy committed at the
folder's head, `{"protected": [...], "pull_requests": [...]}`; without
`--json`, one pattern a line. `session-context.sh`:

- reads `.cwd` with one `jq`;
- looks for a `.git` in the folder or a folder above it, with the
  shell's own tests and parameter expansion, and says nothing outside a
  worktree;
- runs `sluice protect --list --json` once; a `sluice` that refuses
  `--list` is older than the plugin, and the note says so and names the
  setting-up-sluice skill;
- builds the note's list with the shell's own loops, and prints it with
  one `jq`.

`protected.sh` goes. `sluice --version`, `git show`, `sed`, `sort`,
`paste`, `grep`, `head` and `awk` go from the hook.

Option not taken: the patterns in the home view's document. The home
view reads the queue, the room and the session's submission, which the
note does not need.

### The board follows its worktree on its one subscription

The engine's `$.process.spawn` writes its `input` once and closes it. So
the board starts `sluice overview --json --watch --stdin` with the input
`add <cwd>` and `worktree <cwd>`, and reads its lines:

- An overview line, `{"folder", "overview"}`, is the document the board
  reads now.
- The worktree line gives `root` (the top), the head, `ahead` and the
  remotes. `follow` takes `root` and `origin` from it, in place of `git
  rev-parse --show-toplevel` and `git remote get-url origin`. A remote
  that a recent row names is looked up in `remotes`, in place of `git
  remote get-url <name>`.
- The forecast's key takes the head and `ahead` of the branch from the
  last worktree line, in place of `git rev-parse HEAD` and `git rev-list
  --count`. A new worktree line runs the same test as a new overview.
  The forecast itself stays `sluice submit <branch> --check --json`, one
  process at each change of its key, since the engine cannot write a
  later `forecast` line on the watch's input.
- `tailOf` reads the log with `$.fs.read` and keeps its last 20 lines. A
  log over the engine's 4 MiB limit shows its path and that it is too
  large to show.

`sluice --version`, `sluice inbox` and `sluice status` stay: each is
`sluice` itself, which asks `sluice host`.

Option not taken: a flag of the plain watch, `--worktree`, to follow the
folder's worktree. The `--stdin` form already follows many folders and
worktrees, and the herdr plugin speaks it.

### The herdr plugin follows each pane's worktree on its one subscription

- The watcher writes `worktree <folder>` on its source's input for each
  folder a pane is in, and `remove <folder>` when no pane is in it. The
  reader keeps each worktree line in `$state/worktrees/`, keyed by the
  folder, and marks the state dirty.
- `lib/panes.sh` takes `top` and `repo` from the kept worktree lines, in
  place of `git rev-parse --show-toplevel --git-common-dir`. A folder
  with no line yet has neither, and the next line fills it.
- `look` takes the popup's asked folders the same way, in place of
  `repo_of` and `top_of`. `repo_of` and `top_of` go from `common.sh`.
- `forecast.sh` takes the head and the count of the branch from the
  kept line, in place of `git rev-parse` and `git rev-list --count`. It
  compares the key before anything else, so an unchanged worktree costs
  one `jq` at most.
- The tick tests no head: `keep_head`, `heads_moved` and the stamps go.
  A head's move reaches the watcher as a worktree line.
- The segment starts no program. The watcher writes `segment/folders`,
  one line `<folder><tab><key>` for each folder a pane is in, and
  `segment/<key>`, the repository's line, each time a document of the
  repository changes and at each tick while the line shows a time under
  test. `segment.sh` reads both with `read`, picks the longest folder
  that holds its `$PWD`, and prints the line. `HERDR_PLUGIN_ROOT` and the
  state folder come from `$0` by parameter expansion.
- `status.sh` finds the pane folder's repository from `segment/folders`.

herdr 0.9.5's tab bar takes a `command` that it runs at an interval, a
`text`, a `datetime`, a `hostname` or `zoom`; it has no token the plugin
could set. So the segment stays a command that herdr runs every five
seconds. That interval is herdr's, and the command reads one file.

Option not taken: the segment's time from `date` at each run. That is a
program every five seconds; the watcher's tick keeps the time within a
tick.

### The setup commands are asks of sluice host

`sluice forge check`, `sluice init actions`, `sluice init codebuild` and
`sluice pool check` become requests, `forge-check`, `init` and
`pool-check`, that carry the folder, the parsed arguments and the
caller's `GH_TOKEN`, `GITHUB_TOKEN`, `AWS_PROFILE` and `AWS_REGION` where
set. `sluice host` runs each on its blocking pool and sends its output
and exit, as a session command's are sent.

- `forge check`: `sluice host` reads the branch checked out in the folder
  with gix, opens the app with the token it keeps, and takes the
  operator's token from the request alone. `operator_token`'s `gh auth
  token` goes. Each check that needs the operator's token and has none
  says to set `GH_TOKEN`.
- `init actions`: `sluice host` reads `refs/remotes/origin/HEAD` with
  gix in place of `git symbolic-ref`, and writes the workflow files and
  the policy in the working copy, as the command does now.
- `init codebuild` and `pool check`: `sluice host` builds the AWS
  configuration from the request's profile and region, given to the
  SDK's loader, never set in its own environment, which its other
  threads share.

`main` runs no forge check of its own and opens no repository for these
commands. It opens one only for `sluice job`.

Option not taken: these four in the client with gix. They would still
start a credential command, call the forge as a second client on the
host, and read the repository outside `sluice host`, which
`one-github-client-per-host@786dccccffe1` and
`residents-do-the-network-and-git-work@a2d68cf95ffe` rule out.

### The measure

The change is proven by the processes started each minute on deneb,
before and after, counted by one method. The measure needs a sluice
release that holds the change installed on deneb, so it runs after the
change lands, as a step of the plan after landing, and is no task of the
code.

It runs twice under one Claude Code session in a place of sluice's
repository, with the sluice, sluice-board and herdr plugins on: once
with the sluice release before this change and its plugins, once with
the release that holds it and its plugins. The session runs a fixed
script: five commits, a push of the branch after each, and twenty Bash
calls that are no push. Each run's `sluice host` is of the run's
release, with a state folder of its own, so deneb's own `sluice host`
serves nothing of it.

Count: `sudo eslogger exec fork` writes each `exec` and `fork` of the
host for the run's span. A script keeps the `exec` events whose process
descends from the session's `claude` process, from the run's `sluice
host`, or from the herdr server's segment and plugin runs, and counts
them by program and by minute. The result gives both runs' processes
started each minute, by program, says how they were counted, and holds
the counting script as a block of code. The change holds where the
second run's count is the lower and no client of it starts git, `gh` or
`wt`. `jq` stays a client's own: the session note starts it twice, and
the herdr watcher on each worktree line, document and look, so the
measure counts it beside every other program and holds no rule of its
own for it. The result is `measure.md` in the change's archived folder,
beside its design.

`eslogger` needs root, and deneb's agents run `sudo` with no password.
Where the system refuses `eslogger` its Endpoint Security client, the
measure stops and says so, rather than count another way.

## Every caller, and what it becomes

Each row of the inventory, in its order.

| Caller | Starts today | Becomes |
|---|---|---|
| Home view, `status`, `overview`, `inbox`, `previews`, `confirm`, `amend`, `withdraw`, `protect`, `branch`, `step`, `exec`, `equip`, `preview`, `wait`, `overview --watch`, `run`, `hand-over` | nothing but `sluice host` where none answers | as now |
| `submit`, every form | nothing; `sluice host` reads the worktree with five git calls | as now in the client; `sluice host` reads with gix |
| `submit --check` with several worktrees | nothing; opens the repository to refuse | refused before any repository is opened |
| `release` by name | nothing | as now |
| `release` of a worktree, a host answering | nothing | as now |
| `release` of a worktree, no host answering | gix, `git rev-parse`, `git fetch`, a token, the release command | says no host answers, frees nothing, exits 0 |
| `forge check` | `git symbolic-ref`, `gh auth token`, the credential command, the forge | an ask of `sluice host` |
| `init actions` | `git symbolic-ref` | an ask of `sluice host` |
| `init codebuild` | gix; AWS | an ask of `sluice host` |
| `pool check` | gix; AWS | an ask of `sluice host` |
| `job run`, `job sign`, `job record`, `job release` | git, checks, AWS | as now: a pool's machine has no `sluice host` |
| `supervise` | the run's checks and watch | as now: a worker of `sluice host` |
| `credential` | nothing | as now: git under a worker of `sluice host` runs it |
| `hook` | nothing; the shim starts `cat` and `dirname` in each state | the shim starts `sluice` in `prepared` alone |
| `wt-submit` | `sluice` one to five times, `wt config show` up to twice, `wt remove` | asks `sluice host` in its own process; reads worktrunk's file; starts `wt remove` alone |
| git hook shim | `sh`, `cat`, `dirname`, `sluice` in each of three states | `sh` in each state, `sluice` once |
| `guard.sh` on each Bash call | `bash`, `cat`, `jq` twice, `grep`; on a push `dirname`, git, `sed`, `sort`, `awk`; on `gh pr merge` `gh pr view` | `bash` alone; on a candidate the same process becomes `sluice guard` |
| `session-context.sh` | `bash`, `cat`, `jq`, `dirname`, `git show`, `sed`, `sort`, `paste`, `grep`, `head`, `sluice --version`, `awk`, `jq` | `bash`, `jq` twice, `sluice protect --list --json` once |
| `sluice-board` at start | `sluice overview --json --watch`, `sluice --version`, `git rev-parse --show-toplevel`, `git remote get-url origin`, `sluice inbox` | `sluice overview --json --watch --stdin`, `sluice --version`, `sluice inbox` |
| `sluice-board` on each overview | `git remote get-url` for a new remote, `git rev-parse HEAD`, `git rev-list --count`, `sluice submit --check`, `sluice inbox --new` | no git; `sluice submit --check` only when the key moves; `sluice inbox --new` as now |
| `sluice-board` when a failure is opened | `sluice status`, `tail` for each log | `sluice status`; the log read in process |
| herdr `watch.sh --ensure` at herdr's events | `sh`, `dirname`, `sed`, `mkdir`, `ln`, `mv`, `touch`, `ps` | as now: the plugin's own files, no read of sluice or git |
| herdr watcher, its source | one `sluice overview --json --watch --stdin` | as now, with `worktree` lines on its input |
| herdr watcher, its tick | `sleep`; heads tested by the shell | `sleep`; no head tested |
| herdr watcher, `tokens.sh` once a minute | `jq`, `herdr report-metadata` | as now: herdr's own |
| herdr watcher, panes read | `herdr pane list`, `git rev-parse` for each new folder | `herdr pane list`; no git |
| herdr forecast on each document | two git and about six `jq` for each worktree | no git; the key compared first |
| herdr segment every five seconds | `sh`, `dirname`, git, `basename`, `cksum`, `cut`, `date`, `jq` | `sh` alone |
| herdr popup, dashboard, jump, link on a key | herdr's CLI, `jq`, git in the popup | herdr's CLI and `jq`; no git |
| `sluice host` answering | git for each read in the table of gix reads | gix; git only to reach a remote or change the repository |

## Risks / Trade-offs

- [gix's status differs from git's in a corner: a submodule, a sparse
  checkout, an `assume-unchanged` file] → The session's `dirty` entries
  are compared with git's output in the tests of the gix reads, on a worktree with
  a change in the index, a change in the worktree, a rename, an
  untracked file and an ignored one.
- [gix's URL match for `http.<url>.extraHeader` differs from git's] →
  The test of the header covers an exact URL, a URL with a path prefix
  and a wildcard host, against git's own answer in the test.
- [`ahead` costs a walk for each branch at each commit of a followed
  worktree] → The walk stops at the branch's revision, and a line is read
  once per burst of events. A repository with many branches sluice lands
  on is rare.
- [A worktree line follows a folder whose repository `sluice host` does
  not otherwise hold] → The follow adds the repository's watch, which the
  follow's guard drops with its last follower.
- [`sluice guard` on a bare install starts `sluice host` for a push in a
  repository with no policy] → A client may start its own resident on a
  bare install. It ends idle at once, and the filter keeps every other
  Bash call free of programs.
- [The guard no longer refuses `gh pr merge` of a pull request that
  sluice does not hold, into a protected branch that takes no pull
  requests] → The forge's ruleset refuses that merge. The guard says why
  earlier only where sluice holds the request.
- [The setup commands run as `sluice host`'s user with the caller's
  AWS profile name] → `sluice host` runs as the same user, and reads the
  same profiles. The request carries the profile's name, not its
  credentials.
- [A release with no host answering runs no release command] → The section on the release says
  what is lost, and why a host that holds a place always answers.

## Migration Plan

- Code waits until `sluice-runs-on-the-residents-skeleton` lands on
  main. The orchestrator then runs this change's code stage on the new
  main.
- A deploy puts the new `sluice` and its plugins in place together, from
  sluice's flake (`plugins-come-from-the-tools-flake@78305fd0bae0`).
  `sluice host` puts the new shim in place at its first request in each
  repository. The herdr watcher starts afresh with the plugin, and the
  board with the session.
- An older plugin against the new `sluice`: an older guard script still
  runs git and works, an older board still runs `sluice overview --json
  --watch`, which stays. No code is kept for them; the deploy replaces
  them.
- Rollback is the earlier release of sluice and its plugins together.
