# Design

## Context

This change builds item 5 of
`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`, and
the setting of the clone root that item 1 gives sluice's host settings.
See proposal.md for why.

What stands on the bolt this change is cut from:

- Each repository and remote has one `Fetcher`
  (`crates/sluice/src/profiles/fetches.rs`). `PushedRefs::ask`
  (`pushed_refs.rs`) makes the one fetch an act needs, of every branch and
  sluice's refs, through it. The fetcher keeps the age of the copy in
  `<common>/sluice-fetched/<remote>.json`, and `fetches::copies` reads it
  with no process.
- `PushedRefs::open_as(path, remote, identity, retry policy, programs)`
  opens a repository's remote with no sluice policy of its own, so a
  clone that sluice serves no branch of can be asked through it.
  `profiles::forge_app` gives sluice's identity on GitHub from the
  host's settings, which a binding of the queue and `sluice refresh`
  reach each remote as.
- `sluice refresh` is an act: `crate::refresh` asks each remote of the
  repository, or a branch's, through its one fetcher, over the
  repository's branches bound for it, and `host_process/refresh.rs`
  answers it on sluice host's socket.
- The host's settings are `Instance` (`crates/sluice/src/instance.rs`),
  read from `ConfigForm`, which refuses an unknown field. The host process
  takes a change of the file up between passes (`host_settings.rs`), and
  a daemon starts afresh in place for it.
- A worktree that ran `sluice exec <branch>` is a session's place, held
  until its release: `SessionPlace` (`crates/sluice-seams/src/lib.rs`)
  names its worktree and `branch`, and keeps its `last_result`, which
  `Checkout::ran` writes (`profiles/places.rs`) and `worktree_json`
  (`crates/sluice/src/lib.rs`) lists in `sluice status --json`'s
  `worktrees[]` and the overview's `sessions[]`
  (`a-sessions-place-keeps-its-last-runs-result@d60ccf10476a`).
- `LocalRefs::form` (`profiles/local_refs.rs`) merges a head onto a
  revision with `git merge-tree --write-tree`, and gives the tree or the
  paths in conflict.
- flume host reads its clone root from `[host] clones`, an absolute path
  or one led by `~`, and finds the clone of `<owner>/<name>` only as a
  bare repository at `<root>/<owner>/<name>/<name>.git`
  (`flume-hosts-clone-is-the-hosts-one-clone-of-a-repository@687b55780d3a`;
  flume's `crates/flume/src/host/clones.rs`).

This change uses only what the bolt holds already: the fetcher's `ask`,
the age kept in `sluice-fetched`, and `forge_app`.

## Goals / Non-Goals

**Goals:**

- Two settings, each off unless the host sets it, that are the only
  asks of a remote on a schedule.
- Each of their fetches goes through the repository's one fetcher, so
  every bound on an act's fetch holds for them.
- A worktree with work learns that its head no longer merges with its
  branch from the listings it already reads.

**Non-Goals:**

- No change to when an act fetches, to the floor or to the wait.
- No new event in sluice's store, and no change to the claim.
- No pack or prune of a clone.

## Decisions

### D1. The settings: `[clones]` and `[conflicts]`

```toml
[clones]
root = "~/.local/share/boomdrive/repositories"
refresh = true          # default: false
refresh_interval = "5m" # default: 5m; 1m at least

[conflicts]
early_check = true          # default: false
early_check_interval = "5m" # default: 5m; 1m at least
```

`[clones] root` takes what flume host's `[host] clones` takes, read the
same way, so one value on a host's configuration sets both: an absolute
path, or `~` or a path under `~/`, read at the home. Any other string,
or a value that is no string, is refused naming `[clones] root`, in
words close to flume's. `Instance` gains `clones: Clones { root:
Option<PathBuf>, refresh: Option<Duration> }` and `early_check:
Option<Duration>`, where an interval is `Some` only where the switch is
on, so no caller reads a switch apart from its interval. Each interval
is read with `sluice_core::policy::parse_duration`, refused under one
minute. `refresh = true` with no root is refused naming both keys, as
`[telemetry] send = true` with no collector is.

Names say what each is to the host's keeper. `clones` is the word flume
uses for the same folder, and `refresh` and `early_check` are the
decision's own words. Each duration is an `_interval`.

*Alternatives.* A `[host]` table as flume's: every table of sluice's
file is the host's, so the word adds nothing. A `[fetches]` table that
names the mechanism: the keeper turns on a refresh and a check, not
fetches. A table whose presence turns the refresh on: a boolean says
"on" where a reader looks for it.

### D2. An interval is one minute or more

The decision gives the default, 5 minutes, and no least. One minute is
the least here. An interval of seconds across many clones would bring
back the burst the decision ends, and the wait of a round on another
host already asks once a minute. This is a rule of this change, cheap
to change later, and it is proposed to Boom as a claim (task 1.4).

*Alternative.* The floor, 10 seconds, as the least: a refresh of thirty
clones would then start three fetches a second.

### D3. The refresh of the copies: one timer, its clones spread across the interval

A task on the host process's edge holds the timer of the refresh of the
copies, in `host_process/clones.rs`, named for the `[clones]` it
follows. `host_process/refresh.rs` answers `sluice refresh`, an act; the
two share the fetcher, which owns every fetch, and `forge_app`, which
owns sluice's identity, and nothing else. `sluice refresh` binds the
repository's branches, while most clones under the root are of
repositories sluice serves no branch of, so the refresh of the copies
opens each remote alone. At the
start of each interval it lists the clones under the root, each bare
repository at `<root>/<owner>/<name>/<name>.git` as flume's
`clone_of` finds one, sorted by `<owner>/<name>`. With `n` clones and
interval `I`, it asks clone `k` at `k·I/n` after the interval's start.
The list is read again at each interval's start, so a clone made or
removed counts from the next.

Each ask is a core call on the blocking pool, as the upkeep's steps are.
For each remote the clone's config names, it reads the copy's age with
`fetches::copies`, and makes no call where an act's answered fetch began
within the interval: one other than the fetch its own last ask left,
which began one interval before. Otherwise it opens the remote with
`PushedRefs::open_as`, reaching it as sluice's identity on that forge
where the host has one (`forge_app`), as a round reaches it, and calls
`ask`. So the
floor, the wait after a refusal, the hold of the remote host and the
bound on fetches at one time hold for it, and the copy's age moves.

The refresh touches nothing under the root but through git's fetch, and
makes no clone. A clone that a fetch cannot open is logged once for
its cause, as a worker that cannot start is, and the next clone is
asked on time.

The timer reads its settings from the host process's settings at each
interval's start. A change taken up starts the next interval from the
change, so a refresh turned on asks within one interval.

The refresh and the check run while sluice host runs, and keep no
idle host process running: the host process's end when idle stays as
`host-process` states it. A host that turns either on keeps `sluice
daemon` running under its service manager
(`the-service-manager-starts-each-resident@9df5246047d7`), as the
module's `services.sluice.daemon.enable` does. The site's page of the
host's settings says so.

*Alternatives.* All clones at each interval's start: the burst the
decision rules out. A random offset per clone: no test could count it
on a paused clock. A refresh that keeps an idle host process running: a
second way to keep sluice host up beside the daemon, against the rule
that the service manager starts each resident.

### D4. The early check: a held worktree against its branch

The check's own timer runs at each interval, one repository after
another, over the repositories the host's index lists. For each, it
reads the session places (`Checkout::session_places`). A place
qualifies where its worktree exists and its head, read from the
worktree's `HEAD` with gix, is not contained in the branch's revision
as the host's copy holds it (`Branch::held`, `Branch::contains`).

Where a repository has such a place, the check asks the branch's
remote once, unless an act's answered fetch of it began within the
interval, by the same `ask` a round makes. A branch in this host's own refs needs
no ask. It then reads the branch's revision again and, for each place,
merges the head onto it with a new seam method, `Branch::merges(onto,
head) -> Merges { Clean, Conflict { paths } }`, which runs `git
merge-tree --write-tree` as `form` does and makes no commit. A fake
gives it from its own trees.

The result is kept with the place's held state, as `last_result` is,
by a new `Checkout::checked(name, Option<&BaseCheck>)`, where `BaseCheck`
is `{at, branch, onto, head, merges, paths}`. A check that finds what the
last found keeps the last, `at` and all, and writes nothing. A place with
no work, or
whose worktree is gone, has `None` written. The release removes the
place's state, and its check with it. `worktree_json` gives it as
`base_check`, and `sluice status`'s line says `no longer merges with
<branch> at <onto, short>: <paths>` where `merges` is false. A finding
that changed wakes the repository's readers as a file event does
(`Tasks::event`), so a watch prints it.

Why a session's place: it is sluice's own record of a worktree with work
and the branch that worktree checks against. A flume place's agent
checks its changes with `sluice exec <base>`, the command the merge
queue's profile gives it
(`an-agent-checks-its-places-changes-with-the-merge-queues-own-command@5c0b0b65bb7f`),
so a place whose agent has checked its work is a session's place. No
other tool changes, and no store event does.

*Alternatives.* The claim names the place's base: flume's claim gives
the worktree, its branch and flume host's socket, and no base. A base
would need a new version of the `WorktreeClaimed` event, which `weir
schema gen` writes, and a change of flume's claim. It can follow this
change and add places that have not run `sluice exec`. The base guessed
from the branches the overview lists: two branches at one revision, a
bolt just cut from main, leave it ambiguous. A forecast, `sluice submit
--check`: it forms behind every queued submission, which is the
submit's question, not whether the worktree merges with its branch.

### D5. The check decides nothing

No round, gate, submission, replay or forecast reads `base_check`, as
none reads `last_result`. A submit still forms its candidate after its
own fetch, and finds a conflict there whatever the check said.

### D6. The module writes the new tables

`nix/modules/options.nix` declares `clones` and `conflicts` as `unset`
tables of `unset` keys: `root` a string, `refresh` and `early_check`
booleans, each interval a string. The module asserts nothing of the
root, since sluice refuses a root it does not take at its read, as it
refuses `key` beside `credential`. `nix/tests/files/every.toml` gains
both tables, and `the_modules_file_is_read_as_written` reads them.

### D7. The count

The count's tests use the paused tokio clock and the fake transport's
count of calls, as the tests the count runs already do, and drive the
host process's own refresh and check tasks, never a stand-in. Their
names join `cli:count`'s filter in `crates/sluice/moon.yml`. Where a
sibling change also adds names, the later one to land keeps both sets.

### D8. `reader-tick`'s rule of acts

`reader-tick`'s "sluice host asks a remote only for an act" names the
acts, a refresh among them, and no ask on a schedule. This change
modifies it to name the refresh of the copies and the early check as
the only asks of a remote on a schedule, each where the host's settings
turn it on, as the decision's "no host fetches on a schedule, unless its
settings turn on the refresh of the copies" has it, and adds a
requirement for each. The acts stay as the bolt words them. The
change's specs say "the refresh of the copies" wherever a bare
"refresh" would read as `sluice refresh`.

*Alternative.* The rule left as it stands, with the two requirements
beside it: the spec would then say both that only an act asks a remote
and that two timers ask it.

## Risks / Trade-offs

- [A short interval across many clones asks GitHub often] → one minute
  at least, the spread, the floor, and the host's bound on fetches at
  one time.
- [A worktree that never ran `sluice exec` is not checked] → the site
  says which worktrees the check reads. A claim that names the base can
  add them later (D4).
- [No sluice host runs, so no refresh] → the site says that a host that
  turns either on keeps `sluice daemon` running.
- [The check's merge writes tree objects to the clone] → no ref names
  them, and git's collection removes them. The pack and prune of the
  clone is sluice host's in a later change.
- [An agent commits between the check's read of its head and the
  listing] → `base_check.head` names the head it checked, and the next
  interval checks again.
- [An older sluice reads a file that holds `[clones]`] → it refuses the
  file, and its host process keeps the settings it holds, saying so
  once. The module and the package come from one flake, so a host that
  uses the module gets both at once.

## Migration Plan

Nothing moves: both settings are off unless a host sets them. A host
turns them on by its file or the module, and its host process takes
the change up. Turning them off stops both at the next interval's
start. A rollback to a sluice before this one refuses a file with
either table, so the host removes them first.
