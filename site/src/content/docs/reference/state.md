---
title: State
description: Where sluice keeps its state, and what a landing leaves in history.
sidebar:
  order: 3
---

Everything sluice decides is written to plain files before it is acted
on, in the repository's git directory, never committed and never pushed,
readable with plain tools whether or not sluice is running.

```
.git/sluice/
  results.jsonl        every test result of the repository, with its executor
  .next-id             the next submission's id
  .lock                held while an id is given or a branch's records are written
  feature/concurrent-units/
    version            57: bumped on every write, so two rounds never both write
    branch.json        the queue's own state, one document
    home.json          where the queue lives: open here, moving, or closed
                       with where it went
    submissions/14.json
                       a submission still in the queue, or blamed or conflicting
    .finished/12.json  a submission landed or withdrawn, moved here unchanged
                       once nothing still waits on it
    finished.jsonl     one line for each submission in .finished/: its id,
                       state and worktree
    log.jsonl          every submission, test run, result, blame and landing, in order
    lock               held by a round of this branch
  .logs/feature/concurrent-units/<candidate>/run.out
                       what each failed run printed, for the last 20 failed combinations
  .logs/feature/concurrent-units/<candidate>/<task>.log
                       beside it, what each failed test printed of its own; a
                       failed test that printed nothing of its own is named by run.out
  .logs/feature/concurrent-units/<asked>-<n>/
                       the same of a run that `sluice check` asked for, by its
                       ask's id and the run's number, for the last 20 such runs
  .refused/feature/concurrent-units.json
                       while this host's rounds can't read the branch's remote:
                       what they couldn't read, since when, for how many rounds,
                       and which of it the log holds yet
  .intake/main.json    while this host can't take in a branch's pull requests:
                       what its intake asked of GitHub and the words it was
                       refused with, since when, for how many intakes, and
                       which of it the log holds yet
  .places/<checkout>.json
                       a checkout's record: its kind, path, branch, the ports
                       it holds on the host, each name and its port, and, for
                       a worktree, when its last run started and how it ended
  .places/<checkout>/  a candidate's checkout, made for its run and removed after
  .previews/<preview>.json
                       a preview's record: its branch, revision, ports, names,
                       addresses, when it was made and its command's run; for a
                       failed preview, what its command printed and nothing held
  .previews/<preview>/ a preview's checkout, kept until it is released
  .runs/<checkout>/    a candidate's run, or a preview's command
  .runs/<worktree>/<n>/
                       each run an agent started in its worktree, numbered;
                       release/ beside them is where sluice release runs
  in each run directory:
    request.json       what to run, where, with which environment and limits
    lock               held by the run's supervisor for as long as the run is going
    pgid               the run's process group, so the whole of it can be ended
    out.log            what the run printed
    out.times          when out.log grew: its length and the time, at most once a second
    result.json        how the run ended, once it has
    release.log        what the release command printed
    released           written once the release command has run
    watch.out          under the sandbox, the sandbox's reports of what it
                       refused the run, kept from before the run starts
                       until a second after it ends
    watch.err          what the program that keeps them said
    watch.pgid         that program's process group, ended with the run
    watch-error        written when that program wasn't ready as the run
                       started: what it said and how it ended
```

A checkout's scratch, the [`SLUICE_TMP`](/reference/configuration/#environment)
its tests may write, is kept apart from every repository, in a directory
of the user's own under `/tmp`. Its path is the same short length for
every checkout of every repository on the host, whatever they are called
and wherever they are:

```
/tmp/sluice-<uid>/     the user's own; /private/tmp/sluice-<uid>/ on macOS
  <repository code>/   a short code made from where the repository's git
                       directory is, one for each repository on the host
    <code>/            a checkout's scratch, SLUICE_TMP, which its record names:
                       a short code made from the checkout's name; a worktree
                       keeps its own across runs
  fetching/
    1.lock … 4.lock    the host's 4 slots for reads of a remote, each held
                       by a fetch or a listing while its git runs
  fetch-holds/
    <remote host>.json a remote host, such as github.com, that refused a
                       fetch's sign-in or rate: when its hold ends, the
                       remote's words, and the repository and remote whose
                       fetch it refused
```

sluice makes `sluice-<uid>` and the repository's directory under it
readable, writable and searchable by the user alone. Where either is
already there as a link, a file, another user's directory or one others
may enter, sluice makes no checkout under it and changes nothing of it.
It says the directory's path and what is wrong with it, and makes it
again once you remove it.

sluice makes `fetching/` and `fetch-holds/` the same way. Every sluice
host process of the user takes a slot in `fetching/` for each fetch from
or listing of a remote, so no more than 4 run at one time. It reads a
hold in `fetch-holds/` before each, and asks the held host nothing until
the hold ends. Where the directory is wrong, sluice host keeps no hold
and takes no slot, and says why one time.

The host may empty `/tmp` when it restarts, or clean out what nobody
has touched for days. A checkout's next run then makes its scratch
again, empty, at the path its record names. The next round or `sluice
exec` on the host removes a directory under the repository's code that
no record names, and never looks at another repository's.

What belongs to the host and not to any repository is kept under
`$XDG_STATE_HOME/sluice` (default `~/.local/state/sluice`), shared by
every repository on the host and never pushed:

```
~/.local/state/sluice/
  forge/answers/<h>.json
                       GitHub's last answer at one address, with the ETag
                       and time it came with, so the next read asks GitHub
                       only whether it changed
  forge/pauses/<app>-<owner>-<allowance>.json
                       until when GitHub said the app's allowance of calls
                       is spent, in GitHub's words; the owner, the account
                       the repository is on, names the app's one
                       installation there, whether its token was minted
                       from the app's key or given by a credential command
  forge/requests/<owner>/<repository>/<branch>.json
                       when sluice last asked GitHub for the open pull
                       requests into the branch, and what it read and
                       posted of each, so that one that hasn't changed
                       isn't read again
  forge/requests/<owner>/<repository>/<branch>.lock
                       held while that file is written
  forge/requests/<owner>/<repository>/<branch>.moved
                       touched by a submit that opened, updated or marked
                       ready a pull request into the branch, so the next
                       round asks at once
  forge/follows/<owner>/<repository>/<branch>.json
                       on a host that doesn't keep the branch, which
                       takes its pull requests in, each one it follows:
                       one a submit on the host opened, updated or marked
                       ready, or one a wait or status asked about, with
                       what GitHub last said of it and of sluice's check
                       on its head, and when
  forge/follows/<owner>/<repository>/<branch>.lock
                       held while that file is written
  host/lock            held by sluice's host process for as long as it runs
  host/start.lock      held by a command starting the host process, and by
                       the process as it decides to end or hands over
  host/version         the host process's version, empty where its package
                       names none, the revision and the build it was made
                       from, its pid and when it started
  host/newest          the newest sluice that has run as the host process,
                       and its executable: a sluice older than it starts no
                       host process. A host process raises it and never
                       lowers it; one of no version writes it, naming no
                       version, only where it is absent or does not read
  host/drained         there only while the host is drained: when that was,
                       and, as the host process starts afresh or ends for
                       being idle or for a daemon, which boot of the machine
                       it was in. sluice drain writes it and sluice undrain
                       removes it. A host process that starts keeps the host
                       drained only where the file names this boot, and
                       removes it otherwise, as after a stop, a kill or a
                       restart of the machine
  host/log             what the host process says: its passes, the branches
                       it passed by, its warnings; the process before's kept
                       as host/log.1
  host/repositories    the repositories the host process finds again when it
                       starts: each repository's git directory, listed by the
                       first command of sluice's that found it has sluice,
                       and never because a drive registers it
  host/stores/sluice_<drive>/
                       each drive's store: what the host process wrote to
                       each branch's log for the submissions of that drive,
                       and each of their outcomes owed, every repository's,
                       kept by the host process alone; sluice_local for the
                       submissions that name no drive
  host/stores/sluice_host/
                       sluice's store of the host: each worktree's claim,
                       kept by the host process alone; it belongs to no
                       drive and never syncs
  ports/.lock          held while a port is held or let go
  ports/held/<port>    a port a checkout holds, naming the checkout's record
  running/.lock        held while a run is counted against the bound
  running/<run>.json   each run going on the host, every repository's:
                       a submission's or an agent's, its repository, its
                       checkout, where its output is, the process that
                       started it and when
  running/<run>.hold   held by the process that started the run until the
                       run is under way
  sessions/.lock       held while an agent's run's file is written
  sessions/<worktree>.json
                       each run an agent has going in its worktree: the
                       worktree, its branch, its process, when it started,
                       where its output is, the command it runs and how far
                       its tasks have got
```

sluice's host process answers commands on a socket in the user's own
short directory beside the checkouts' scratch, `/tmp/sluice-<uid>/` as
macOS resolves it, named `host-` and ten hex digits of the SHA-1 of the
state folder's resolved path, so each state folder has its own process
and the socket's path stays within the 104 bytes macOS allows. The
process removes a socket a process before it left, and its own as it
ends. One process runs for each user: a second one started while the
first holds `host/lock` ends at once. Removing `host/`, or the whole
state folder, ends the process at its next look.

sluice's host process runs every run on the host: a combination's tests,
an agent's `sluice exec`, a preview's command, `sluice equip`'s steps
and a worktree's release command. Each run is its child, in a process
group of its own, named in `host/children/` before it starts, and ends
when the host process stops, unless the host process starts afresh in
place, which keeps them. A run's checks are named there too, under the
host process. `sluice exec`, `sluice preview` and `sluice
equip` send their folder and their arguments, and print what the host
process sends as it comes; Ctrl-C on one ends its run, and a preview's
command stays up until its release. `sluice release` in a worktree is
sent the same way where a host process answers; where none does, it
frees what it reads of the state itself and starts none.

A checkout's name is written as one file name, each `/` of it as `%2F`
(or `+2F` for a directory a test works in), so a worktree's whole path
is one name. macOS and Linux allow a file name of 255 bytes, so a name
longer than 246 once written is cut short. It keeps its first 160
bytes, then `%~` (or `+~`) and 16 hex digits of the SHA-1 of the whole
name. Each record carries the whole path or revision it is for,
so nothing needs the file name read back.

A preview's record is kept apart from the other checkouts' so that a
sluice older than previews never reads one. A preview's command counts
in `running/` and is listed in `sessions/` while it runs, as an agent's
run is.

Every sluice on the host reads `forge/` before it calls GitHub. An
answer is used only when GitHub replies that it hasn't changed, and one
no read has used for a day is removed. A pause stops every sluice on
the host from calling GitHub until the time GitHub named. A branch's
file in `requests/` says when its pull requests were last asked for, so
a sluice started again asks nothing until `[forge] discovery` has passed
since any sluice on the host asked. A branch's file in `follows/` says
when each pull request in it was last read, so every sluice on the host
reads one at most once in a quarter of `[forge] discovery`. A request
leaves it once a wait or status has said it landed or closed, or once
this host takes it in. Nothing in `forge/` holds a token,
and any file in it may be removed at any time: sluice then asks GitHub
as if it had kept nothing.

A port is free again when the checkout whose record its file names is
gone, and a release lets go of each port its checkout's record names. A
checkout's ports are taken when it is made, or a worktree's at its first
run, and read from its record ever after, whatever its policy lists
later. Files `ports/<n>`, which an earlier sluice held, are read by
nothing and may be removed once no earlier sluice runs on the host.
A file in `running/` counts against the bound while its `.hold` is held
or its run is going. sluice's host process writes one for each run's
room from the count that chose the run to its start, and holds its
`.hold` until the run is under way; a file of a sluice from before the
host process counts the same, so the two count each other. One whose
run has ended, or whose starter stopped before the run began, holds
nothing: the next run that starts removes it. A file in `sessions/` is there while its agent's run is going, and
sluice's host process, which runs the `sluice exec`, rewrites it as each
task ends, for `sluice overview` to show; nothing that decides a result
reads it.

One process on the host reads a repository's queues: sluice's host
process, for each repository that it holds. It keeps each repository's
overview document in its own process, and writes no file of it. A
watch, a wait and `sluice run` follow it on a subscription of their
folder on its socket. A watch and a wait get the document at once, and
again each time it changes in a part other than its time. `sluice run`
gets each pass's report. A read of the queues that it couldn't make is
the document, as the error document `sluice overview --json` prints
when it fails, with the words the read was refused with. Where the
repository has no sluice, the document is the overview with `"set_up":
false`, and each watch ends on it. A wait reads its submission's
progress from the document, and asks the host process for its
submission's record once, when the submission leaves the queue. When
the host process stops, however it stops, each watch and wait reaches it
again at its next tick, starting it where none answers, and keeps the
last document until the new one comes. A status, a one-shot `sluice
overview`, `sluice` with no command, a forecast and `sluice inbox` read
no file: each sends its folder to the host process, which answers with
what the command prints, starting it where none answers
([one-shot reads](/reference/commands/#one-shot-reads)). A
submit, `sluice amend`, `sluice withdraw`, `sluice confirm`, `sluice
release` of a preview or a held checkout, `sluice branch` and `sluice
protect` write no file either: sluice's host process makes each change
in its own process and answers with what the command prints
([changes](/reference/commands/#changes)).

## The drive's store

Each submission belongs to the drive that its submit names with
`--drive <id>`, and its events go to that drive's store,
`sluice_<drive>`, in `host/stores/sluice_<drive>/`. sluice never guesses
a drive. A submission whose submit names none goes to the host's own
drive, `local`, and its store `sluice_local`, as does one taken in from
a pull request. No drive is named `host`, since `sluice_host` is sluice's
store of the host, below: `sluice submit`, `sluice preview` and `sluice
outcomes` refuse `--drive host`, and a submission that names it puts no
event in any store.

Once a write of a branch's state stands, the host process adds to the
store what the write added to the branch's log. That is a submission, a
combination under test, a combination's result, a blame or a landing.
Each names its repository and its branch, in the log's order. A
submission and its blame go to its own drive's store. A combination, its
result and its landing go once to the store of each drive among its
submissions.

Each preview that sluice starts belongs to the drive that its
`sluice preview --drive <id>` names, and its events go to that drive's
store, or to `sluice_local` where it names none. The host process adds a
start once the preview's command starts, an up once sluice first reads
that the command exited 0, and an end once sluice lets the preview go,
naming how: `released`, `failed`, `gone` or `accepted`. Each names the
repository and the preview's id, which sluice gives the preview when it
makes it. No event holds the preview's checkout, its ports or what its
command printed.

Each outcome of a submission from a worktree or a pull request is an
event of the store of its submission's drive, numbered by its place in
that store's order. The schema's version 4 holds an outcome's four
events. `v4.Delivery` is the outcome. Its key names the repository, the
branch, the submission and the outcome, `acme/app:main:12:landed`, since
one store holds every repository's and every branch's outcomes, and a
submission's number is its branch's. Its reader names the repository
and the work, `acme/app:cards` or `acme/app:pull/41`. Each hand-over is
a `v4.Handover`, each confirmation a `v4.Confirmation`, and a name the
first time anything is confirmed under it a `v4.Known`. What sluice
prints keeps the key `12:landed` and the work alone
([outcomes owed](#outcomes-owed)). `host/log` says where each hand-over
reached and who confirmed each outcome; the store holds neither.

A submitter's claim of a worktree
([a worktree's submitter](/reference/commands/#a-worktrees-submitter))
is an event of `sluice_host` alone, whatever drive the worktree's work
belongs to, since it names paths of this host. `sluice_host`, in
`host/stores/sluice_host/`, is sluice's store of the host, and belongs
to no drive. It has no backend and reads no `host.toml`, whatever drives
the host's files name, so nothing of it leaves the host, and no drive's
store holds a claim. The schema's version 5
holds two events. `v5.WorktreeClaimed` names the worktree's top, the
branch the claim gives, the submitter's socket and when.
`v5.WorktreeReleased` names the worktree, the socket, why the claim
ended, `released` by its submitter or `removed` with its worktree, and
when. The store keeps a table of claims, `claims`, one row for each
worktree by its top: its branch, its socket and its claim's time, and
once the claim ends, when and why. A claim stands while its row holds no
end, and a later claim of the worktree replaces the row.

The stores hold nothing else: no path on the host but a claim's, no
session, no task's output and no file of the repository.

The host process alone opens each store, and keeps it open for as long
as it runs. It shuts each store before it ends and before it hands over
to a newer sluice, so the process after it finds all of it. Each store's
folder keeps its client id in `client-id`, and holds `leader.lock` while
it's open.

A drive's store syncs with the drive's store in the cloud while an
account's `host.toml` names the drive. flume's attach writes one for each
account, in `$XDG_CONFIG_HOME/flume/accounts/<account>/host.toml`, or
under `~/.config/flume/accounts/`. With no `host.toml` that names it, a
drive's store has no backend, and nothing of it leaves the host. The
host process reads the files again at each write to the drive, so a host
attached while it runs syncs from that write on. Where an account's
`host.toml` doesn't read and none that reads names the drive, the store
stays closed: the write stands, `host/log` names the file and the store,
and the next write tries again. `sluice_local` never syncs, and reads no
`host.toml`.

`sluice host` opens the store of each drive that a `host.toml` names as
it starts, before anything names the drive. It looks again when a file of
the accounts folder changes, and at each minute, so a host attached while
it runs serves the drive with no restart. While a `host.toml` attaches it
to a drive, a host process that is no daemon doesn't end when idle. So
the cloud's ask of a preview reaches it, and a lease ends on time. It
ends idle again once no `host.toml` attaches it.

The host process also serves each repository that a `host.toml` registers
to a drive it names, where the host's clone of it under
[`[clones] root`](/reference/configuration/#clones) has sluice, though no
command ran in it. It reads which ones from the files alone:
`host/repositories` never lists a repository because a drive registers
it. It reads the files again when one of them or `[clones]` changes, when
the cloud asks for a preview, and at each minute. A repository that no
file registers any more is then served only where `host/repositories`
lists it. What's in play there goes on to its end, and then the host
process reads it no more. A preview that the cloud asked for there stands
until its stop or its lease's end, when the host process releases it. A
new ask there is declined. The clone stays as it was. Where a `host.toml`
stops reading, the host process goes on serving what the file last registered,
and `host/log` names the file and why, once. A `host.toml` that's gone
registers nothing.

The cloud asks a host for a preview through that store. The schema's
version 3 holds three events. The drive writes the cloud's ask of a
preview, `v3.PreviewAsked`, and its stop, `v3.PreviewStopAsked`. The
host writes its decline, `v3.PreviewDeclined`, which names the first
thing the host lacks. The store keeps a table of the asks,
`preview_asks`, one row for each by the preview's id. A row holds what
the ask asks for and its lease's end. Once they come, it holds the stop,
the decline and its words, and the preview's start and end. A preview
made for an ask has the ask's id, so its start, its up and its end are
the version 2 events above. An ask stopped before its preview started
has an end and no start.

Every reader still reads a branch's queue from the branch's state, and
each round still decides from it. A write to the store that fails leaves
the branch's write standing, and the host process says so in `host/log`,
naming the store and the branch; for a preview's event, it leaves the
preview as it is, and names the store and the preview. An outcome is the
one event tried again: it waits in `branch.json`'s `outbox` until it
stands in the store. Removing `host/stores/` loses each outcome still
owed, and where each worktree's confirmations stand.

## A branch whose state is on its remote

A branch with a `remote`, in a policy with
[`[signers]`](/reference/configuration/#signersname-who-may-sign-results),
keeps its state on that remote as refs. Every host that submits to the
branch reads the same queue, and none of them has to be running for the
rest to go on:

```
refs/sluice/state/<branch>       one commit: the branch's files above, branch.json,
                                 home.json, submissions/, .finished/, log.jsonl
                                 and version, replaced on every write
refs/sluice/runs/<signer>        each signer's signed results, only ever added to:
                                 <combination>/<system>/<n>.json, one run's results
                                 in a signed envelope
refs/sluice/ids                  the next submission's id, for every host
refs/sluice/heads/<commit>       a submitted head, only where another host leads its
                                 branch or its host may not lead it, until the
                                 submission leaves the queue
refs/sluice/combinations/<branch>/<id>
                                 a combination, only while a run of it is open to
                                 another live host or a pool's job
refs/sluice/logs/<branch>/<id>   what a failed combination's run printed, run.out,
                                 beside what each of its tests printed, <task>.log,
                                 for the last 20; an asked run's, by its id
                                 and its number, a4-0, for the last 20 more
refs/sluice/hosts/<host>         a host's sign of life and the room it has, rewritten
                                 by that host alone
refs/sluice/set-aside            results an older sluice set aside, which nothing
                                 reads: every result counts under its key
```

A write to a branch's state is a push that the remote takes only if the
ref is still the commit the round read, so the version rule below holds
across hosts. A signer's results are added on top of whatever its ref
holds, so two hosts that sign as one signer never lose each other's.
What only this host keeps, its locks, its runs' tasks and copies of the
logs it kept, is in `.git/sluice-remote/<remote>/`. A result moon
replayed is signed as a replay, with `replayed` set, and counts only
through a pass that a signer the branch trusts ran for the same key.
Beside them, `refused/<branch>.json` holds what this host's
rounds couldn't read of the remote while that lasts, as `.refused/` does
for a branch whose state is on the host, and `intake/<branch>.json` what
this host couldn't take in of the branch's pull requests on GitHub, as
`.intake/` does.

Read any of it with git, on any host:

```sh
git fetch origin '+refs/sluice/*:refs/sluice-fetched/origin/*'
git show refs/sluice-fetched/origin/state/main:branch.json
git ls-tree -r refs/sluice-fetched/origin/runs/box
```

sluice's host process reads `results.jsonl` once for its life, each
time from where it last read it, and the whole file again only where
it shrank or was replaced. It reads each signer's ref as its last fetch
brought it, checking each signed record's signature once. A command
asks it for the results it needs, by a check's key, a combination or a
task, and reads none of these itself.

No landing, removal of a branch or release of a checkout takes a result
out of `results.jsonl` or a signed record off a signer's ref. A result
belongs to its check's key and its system, not to a branch, so a pass a
removed branch recorded still counts for any branch whose tree gives
that check the same key.

A signed result is an [in-toto](https://in-toto.io) statement in a
[DSSE](https://github.com/secure-systems-lab/dsse) envelope. Each test
and system is one subject, named `<test>@<system>`, its digest the
test's key. The predicate holds each outcome, the branch, the
combination, and what the signer claims of the run: its executor,
whether it was confined, and its system. It also holds what the
executor held the run to, its memory, network and container engine,
and its grant, each left out where it held none. A statement signed
before these has neither, and its results are weighed with no new
run's.

A test's result may also name the files the test made, in `files`: each
file's name, which starts with the test's key, and the SHA-256 of its
bytes. Each file is one more subject, right after its test's, with that
SHA-256 as its digest. `pushed` then says whether the run pushed those
files to the cache. sluice counts the result the same with files or
without, pushed or not. This version reads both and signs neither yet.
Where a file, its subject or `pushed` disagrees with the rest of the
statement, sluice counts none of the run's results.

A host names its system the same way on each result it signs,
whether `sluice exec` ran it or a combination's run did. That system is
the one the branch's policy names for the host, or the one the run was
opened for. Where the policy names no system for the host, the result
names none and is kept under `any`. Every host reads a signed result on
the system it names, so a result that names none never stands for a run
on a named system. A host signs with the SSH key
its [`[signing]`](/reference/configuration/#signing) names. sluice counts a result
only once the signature checks against a signer the branch's policy
names.

## Where a branch's queue lives

A branch's queue has one home: this host's own files, or its remote's
refs. `home.json`, beside `branch.json` in each, says which, and every
sluice process reads the branch where it says, whatever a later policy
names:

```json
{
  "schema": "sluice/home@1",
  "at": "origin",
  "chosen_at": "4f6fe55f9e",
  "state": "open"
}
```

`at` is `here` for this host's own files, or the remote's name.
`chosen_at` is the revision whose policy chose it. A branch with no home
anywhere gets one with its first write: on its remote where its policy
names `[signers]` and a `remote` for it, in this host's own files
otherwise. A host with no state of a branch finds its home on the
remote, as the host process last fetched it.

When a landing brings a policy naming another home, the next round
writes the move: `state` becomes `moving`, with `moving` saying where
to, the revision whose policy named it and since when. From then on no
combination is formed or started; those under test go on and land. Once
none is under test, the round carries every live submission to the new
home, with its number and its state. It carries no outcome: each stays
in the store of its submission's drive, owed or confirmed as it was,
under the same key and number. A worktree's inbox and a tool's own saved
position read it as before. The
new home's `home.json` names where it came from in `came_from`, with
each number as it was and as it is. The old one is `closed`, its
`closed` naming the home that took the queue and each submission it
carried; its finished submissions, its index and its log stay where
they are. A move stopped between its writes is finished by the next
round, carrying nothing twice. A landing that names the open home again
before anything is carried ends the move.

A carried submission keeps its number where the new home's branch holds
none of that number, and the new home's count goes past it. One whose
number the new home's branch already holds takes the next number there,
and its record names the number it had in `was` and the home it came
from in `carried_from`. `sluice status <n>` and `sluice wait <n>` on the
host that held it follow it under the number it has now.

When a branch on its remote stops naming `[signers]`, its queue comes
home to each host's own files. The host that keeps it closes the remote
home, `closed.to` being `here`, and carries what it submitted; every
other host carries what it submitted the first time it runs a round of
the branch, and the remote home's `closed.carried` names each submission
with the host that took it. A submission whose host has not run sluice
since stays readable in the closed home, and `sluice status <n>` says it
waits for that host to take it home.

## A branch's own record

`branch.json` holds the queue's own state: the revision its
combinations are formed on, the combinations, a landing under way and
the outcomes still to deliver. Two fields say what a round reads the
branch against:

- `landed`: the revision every later read of the branch must contain.
  A landing sets it to the revision it landed, `sluice branch accept`
  to the revision accepted, and `sluice branch create` to the revision
  it made the branch at. A record an older sluice wrote has none. The
  next round takes the log's last `landed` line, or the revision the
  queue was last formed on when that one lacks the landing, as for a
  branch deleted and made again.
- `held`: while the revision the branch was last read at lacks
  `landed`, `{"read": "10e4791a2b", "lacks": "c43609b8e1", "since":
  "2026-10-23T09:16:40Z"}`. Nothing is formed or landed on the branch
  meanwhile. It goes on the first round that reads a revision holding
  `landed`, or with `sluice branch accept`.
- `copies`: for a branch kept on a remote, each host whose own branch
  of that name a round could not set to `landed`, by the host's name:
  `{"build-2": {"at": "10e4791a2b", "lacks": "c43609b8e1", "why": "git
  holds the lock on refs/heads/feature/x", "since":
  "2026-10-23T09:16:40Z"}}`. `at` is the revision that host's branch
  holds, `null` when it has none. Each host writes only its own entry,
  and takes it out on the round that sets its branch to `landed`.

All three are left out when there is nothing to say, so
`sluice/branch@1` is unchanged, and an older sluice reading them passes
over them.

`made_from` names the branch `sluice branch create` made this one from,
such as `"main"`, which the branch follows unless its rules give
[`follow_base = false`](/reference/configuration/#follow_base).
Making the branch again from another sets it to that one. It's left out
for a branch sluice didn't make, and in a record an older sluice wrote,
so such a branch follows nothing.

`owed_takes` lists each take a landing on this branch still owes a
branch that follows it, by that branch and the revision the landing
made: `[{"branch": "bolt/x", "head": "8079db3c55"}]`. The write that
records the landing writes it, and a take leaves it once it's in its
branch's state. A round that stops between the two leaves the take
here, and the branch's next round writes it before anything else. It's
left out when it's empty.

`covered_by` names the result that covers the revision the combinations
are formed on, which each landing beside the queue names in its commit:
`{"at": "b7d2e94f031c5a8e6d2f40b9a7c3e1d58f6a2b47", "result": "passed",
"ran": 2, "replayed": 31}`. `at` is the revision of the branch that
result landed as, in full, and the rest are its own words. A landing
through the queue sets it to its own result, and a landing beside keeps
it, so landings beside in a row all name the same result. It is left
out when something other than sluice moved the branch, or a landing
changed the gate. A record an older sluice wrote has none;
the branch then lands nothing beside the queue until its next landing
through the queue names a result.

`refused_writes` holds the writes sluice's protection refused on the
branch, one for each host, ref and command, each host writing its own:
`[{"host": "build-1", "ref": "refs/heads/main", "command": "git -C
/home/me/app update-ref refs/heads/main <revision> <revision>",
"times": 2024, "first": "2026-10-30T05:50:23Z", "last":
"2026-11-02T16:01:20Z", "from": "10e4791a2b", "to": "8079db3c55"}]`.
`command` is the command as git ran it, each full revision in it
written as `<revision>`. `from` and `to` are the last refused write's,
`to` `null` for a deletion. A command leaves the list with its
`protected-ended` event. `sluice status <branch>` and `sluice overview`
show those refused in the last day; read them there, since this form
is sluice's own. The field is left out when it is empty.

`kept`, on a branch whose state is on its remote, is when the host that
keeps it last wrote its state, by that host's own clock. Every write it
makes sets it, and while a run of the branch is claimed or under test it
writes `kept` alone every half lease, so no other host takes the branch
while it is alive. It is left out where no host keeps the branch.

`proof_missing` holds, on a branch whose state is on its remote, each
reason a host's runs kept no proof of a test that passed, while it
stands, one for each host and reason: `[{"host": "build-1", "why": "it
passed, but nothing the run kept proves it ran: moon's manifest of it
is not in /home/me/app/.moon/cache, where moon kept none of the run's
manifests", "since": "2026-11-09T09:16:40Z", "runs": 3}]`. `since` is when the first such run was read, and `runs`
counts that host's runs it touched. A reason leaves the list with its
`proof-kept` event. No round, gate or landing reads it. The field is
left out when it is empty, and an older sluice passes over it.

`key_held` holds the branch's hold on a test whose key names a file the
combination doesn't have as the test read it, while it stands
([a check that holds the
branch](/reference/commands/#a-check-that-holds-the-branch)):
`{"check": "root:format", "file": "src/lib.rs", "why": "root:format:
src/lib.rs is not what the tree holds", "at": "10e4791a2b", "ids": [12,
13], "since": "2026-12-22T10:15:00Z", "told": [12, 13, 14]}`. `at` is
the branch's revision the combination was formed on. The hold ends at a
revision that changes the test's inputs from it. `ids` lists the
submissions it holds. `told` lists each submission told of it, those
submitted `--after` a held one among them, so each is told once. `told`
is left out while it's empty, and `key_held` while the branch doesn't
hold.

`gate_held` holds the required checks that nothing gives, while
submissions wait on them: a gate of the branch's own policy requires
each, and no task of the branch's own tree gives it.
`{"entries": [{"gate": "main", "entry": "#gone", "line": 12}], "at":
"10e4791a2b", "ids": [7, 8], "since": "2026-12-22T09:16:40Z"}`. `gate`
is the pattern of the `[branches]` table, `line` is the check's line in
`.config/sluice.toml`, and `at` is the branch's revision a round last
read them at. `ids` lists the submissions that wait. Nobody is blamed,
and sluice tests none of them again until a revision of the branch adds
the task or stops requiring the check. A round that reads a new revision
keeps only the checks that nothing gives yet. A `setup` of the branch's own
policy that sluice does not know has an entry too, its `entry` the key,
its `gate` empty, and `why`. The field is left out when no
submission waits so, and an older sluice passes over it.

`start_failures` holds each host and pool whose runs of the branch could
not start, the queue's own fault, while it stands, one for each host or
pool and system: `[{"host": "pool/forge", "system": "linux-x64", "step":
"equip", "words": "proto install: could not be run: No such file or
directory", "since": "2026-12-23T12:37:10Z", "runs": 5, "wait": 960,
"next_at": "2026-12-23T13:20:00Z", "first": "10e4791a2b"}]`.

| Field | What it holds |
|---|---|
| `host` | The host's name, or `pool/<pool>` for a pool |
| `system` | The runs' system. Left out where the policy names none |
| `asked` | `true` where the runs were of checks [asked for](/reference/commands/#sluice-check), kept apart from the queue's runs. Left out otherwise |
| `step`, `words` | The step the last such run failed at, and what it said |
| `since`, `runs` | When the first failed, and how many have |
| `wait` | How long the host or pool waits before it tries the branch on that system again, in seconds: 60 at first, twice as long after each further failure, 1800 at most |
| `next_at` | When it tries again |
| `first` | The revision of the branch's first combination when the wait began. Left out where there was none |

A round reads `next_at` and `first`: it gives the host or pool no run of the
branch on that system before `next_at`, while the first combination is
still `first`. A wait with `asked` holds only checks asked for. One
without it holds them too, unless its `step` is `setup`, since each tree
names its own setup. A fault
an older sluice wrote has no `next_at`, and holds nothing.
No gate or landing reads the list, and nobody is blamed for it.

A host leaves the list, on every system, when it starts a run of the
branch. A pool leaves it on one system, at the end of a job there that
started its run, whatever the run came to. The job's own start isn't
enough, since the machine's setup follows it. Each logs `started-again`.
`sluice status <branch>` shows each. The field is left out when it
is empty, and an older sluice passes over it.

## A combination and its runs

`candidates` in `branch.json` holds each combination under test, with
its `state`: `formed`, `testing`, `passed`, `failed`, `timed-out`, or
`not-passed`, a combination one of whose runs no host or pool that
could take it was there to take before its time limit. A `not-passed`
combination blames no one and is formed again. So is one that fails the
settings check only for what the branch itself already names, once the
branch no longer does ([`gate_held`](#a-branchs-own-record)).

`not_asked` lists the checks that the branch's gate requires, and that
the combination's own policy drops with their tasks. sluice asks for no
result of them. It's left out when there are none.

A combination that fails the settings check before any run opens is
`failed` with no `runs`.

Each combination's `runs` holds one run for each system it needs, and
a run's state is written before anything acts on it, so a sluice that
stops at any point leaves the next one what to do:

- `open`, with `opened`, when it was opened. Its time limit counts from
  `running`, never from here. `no_executor` is `true` while the host
  that runs the queue last found no host or pool that could take it, so a status reads
  it as waiting for a host of its system rather than for room.
- `claimed`, with `claim`: `{"by": "build-1", "at":
  "2026-11-16T09:16:40Z"}`, the host or pool's claim that holds it, and
  `place`, the checkout it runs in. A pool's claim is
  `pool/<pool>/<n>-<revision>`, the revision the first 12 characters of
  the combination's, and it has `dispatched` once its job was asked for.
- `running`, with `running`, when its tests started, read from the
  run's own start, or, for a pool's run, from its run job's.
- `ended`, with `ended`: when, and each check's `outcomes`, `passed`,
  `failed`, `unproven` or `{"none": {"why": "..."}}`, with `why` where
  it ended with checks undecided, or with each passed and no job started
  for it, since its combination changes nothing they read and nothing
  ran, `timed_out` where its time limit
  ended it, and `untaken` where nothing could take it. `never_cached`
  lists the tests the run reported that their runner never caches, such
  as `["root:commits"]`. A landing takes a result of one only from this
  combination, and `sluice check` only from its revision. It is left out
  when there are none, and an end written by an older sluice has none. An
  end with no `outcomes` is a pass only under a runner with tasks, on a branch
  that requires none; anywhere else its checks are run again. A run whose
  tree requires a check no task gives has `settings`, each refusal the
  settings check made. Its one outcome is `settings check`, `failed`, or
  each of its checks undecided where a pool's job read the refusal and
  the host that runs the queue hasn't yet read the same.
- `closed`, with `closed`, once its checkout was released.

A run that ended with checks undecided is followed by a run of those
checks alone, whose `follows` names the run's number among the
combination's runs.

## The checks asked for

`asked` in `branch.json` holds what
[`sluice check`](/reference/commands/#sluice-check) asked for, one ask
for each revision of the branch. It is left out where nothing was asked.
Each ask has:

- `id`, `a` and a number, such as `a4`, which names its runs' logs.
- `revision`, the commit the checks run at. The branch holds it already,
  and nothing lands from an ask.
- `checks`, each with `check`, the task or tag asked for, `tasks`, what
  it stood for at that revision, `at`, when it was asked for, and `by`,
  the host that asked. `wanted` is `true` until a round opens its runs.
- `runs`, the runs of those checks, in the form and the states of a
  combination's runs. The `follows` of a later run names the run it
  follows up, by its number among the ask's runs.
- `failed`, what failed in each run by the run's number, and `run_logs`,
  where what the run printed is kept: a log of sluice's own, or the
  address of a pool's job.
- `not_run_runs`, how many runs in a row gave a check no result. At
  three, the check reads failed, with no result.
- `published`, `true` once every host can fetch the revision, on a branch
  whose state is on its remote.
- `error`, what stopped the last round from going on with the ask.

A run of an ask never holds up a combination or a landing. A host
starts one only with the room that the queue leaves. The branch keeps
each ask with a run still to end, and the last 20 whose runs all
ended. The results stay as every result does, under each check's key.

A queue that moves to another home takes its asks with it, and waits
for none of their runs. A run that the old home alone could read ends
with no result, and runs again in the new one.

## A landing the forge refused

A landing the forge refused stays in `landing`, with `refused`:
`{"words": "remote: error: GH013: Repository rule violations found for
refs/heads/main.", "at": "2026-11-16T09:16:40Z"}`, the forge's words
whole. Nothing is formed on the branch while it stands. A round of the
branch pushes it again, as the same landing, once a minute at most
since this host last pushed it, even with submissions waiting behind
it, until the forge takes it. Refused in other words, `refused` takes
the newest. It is dropped once any of its
submissions is withdrawn ([a landing the forge
refused](/reference/commands/#a-landing-the-forge-refused)).

## A submission

```json
{
  "schema": "sluice/submission@1",
  "id": 13,
  "branch": "feature/concurrent-units",
  "head": "8d41b6c2e5",
  "from": { "agent": "agent-2", "worktree": "batch-review",
            "path": "/home/me/wt/unit-batch-review", "host": "build-1",
            "session": "herdr:w1:p2@/tmp/herdr/herdr.sock" },
  "submitted": "2026-10-11T09:16:40Z",
  "after": [],
  "priority": 0,
  "attempt": 1,
  "state": "failed",
  "tested": { "combination": "e20a6f9b48", "on": "c41e8f2d90", "submissions": [12, 13] },
  "result": "failed",
  "failed": [ { "task": "tests:t-batch-cards", "hash": "5c0e97aa21",
               "log": ".git/sluice/.logs/feature/concurrent-units/c7/tests:t-batch-cards.log" } ],
  "run_logs": [ { "log": ".git/sluice/.logs/feature/concurrent-units/c7/run.out" } ]
}
```

`state` is one of `queued`, `waiting` (behind the submissions in
`after`, or kept by a [hold on a
check](/reference/commands/#a-check-that-holds-the-branch)), `testing`, `passed`, `landing`, `landed`, `failed`,
`conflict`, `withdrawn` and `refused`, a submission whose landing the
forge refused, held and pushed again by a round once a minute at most
until the forge takes it or one of its submissions is withdrawn. These ten
are stable: under `sluice/submission@1` none of them is renamed or
removed, so a script that reads `state`, such as an agent looping on
`sluice wait --json`, can match all of them.

`failed` lists each test that failed, with its `hash`, the key its
result is recorded under, and its `log`, where what it printed is kept.
A task a required test depends on is listed among them where it ran and
failed, and the task runner skipped the required test for it: that task
is the one to fix. The required test is listed too, with `failed_by`
naming the tasks it depends on that failed, and no `hash` or `log`,
since it never ran:

```json
"failed": [
  { "task": "api:integration", "hash": "8c41a0e7d2",
    "log": ".git/sluice/.logs/main/c4/api:integration.log" },
  { "task": "root:integration", "failed_by": ["api:integration"] }
]
```

`run_logs` names, for each run of the blamed combination that failed,
where what the run printed is kept, its `run.out`, with its `system`
where the branch's policy names systems. A failed test that printed
nothing of its own, as a `[tests] command`'s test, has that `run.out` as
its `log`. A run whose output was gone before sluice read it has no
`log`. A submission never blamed has no `run_logs`, nor does a record an
older sluice wrote.

A submission a move carried under another number has `was`, the number
it had, and `carried_from`, the home it came from, `here` or a remote's
name ([where a branch's queue lives](#where-a-branchs-queue-lives)).
Both are left out otherwise.

A test with neither `hash` nor `failed_by` was left without a result:
skipped for another reason, never reached or cut off by the time limit.
Or it could not run, and then its `not_run` says why. A test read as
failed because its key both passed and failed has `flaky`, as
[`sluice overview --json`](/reference/commands/#sluice-overview)
gives it. A record written by an older sluice has no `failed_by`.

On a branch whose state is on its remote, a test is failed under a key
the combination's tree doesn't bear out. Its `unsigned` gives why, in
the words of the profile that read the task runner's record of it. A
record written by an older sluice has no `unsigned`:

```json
"failed": [
  { "task": "tests:t-batch-cards", "hash": "5c0e97aa21",
    "unsigned": "tests:t-batch-cards: tests/batch.txt is not in the tree" }
]
```

On a branch whose state is on its remote, a landing reads each passed
test again from the signed results. A test whose pass no signed result
the gate counts bears out is failed with no `hash`, and its
`unsigned_pass` gives why, naming the branch's policy and the signers it
trusts. sluice doesn't test that combination again for it. A run runs
no test of a combination that changes nothing the gate's tests read
from the branch's revision, so there is no signed result to read. That
combination lands with nothing run where the landing asks again what it
changes, and no test reads it. So does one test, named by itself or by a
tag, that no signed result is there for: it passes only where the landing
reads that the combination can't change it. What the state says of the
test's run counts for nothing. A record written by an older sluice has
no `unsigned_pass`:

```json
"failed": [
  { "task": "#gate",
    "unsigned_pass": "no result of it on this combination is signed by a signer bolt/x's policy at 2e410b0 trusts (sessions)" }
]
```

The log's `unsigned` line names that combination, and its `checks` the
tests no signed result bears out.

A submission blamed for the settings check has one entry, `settings
check`, with no `hash` or `log`: no test of its combination ran. Its
`settings` lists each refusal with its `file`, and with its `line`, its
`gate` and its `entry` where it has them, `why`, and `sluice`, the version
of the sluice that judged it. One that breaks a rule of sluice's for a
release has `rule`, the rule's name. A record written by an older sluice
has no `settings`:

```json
"failed": [
  { "task": "settings check",
    "settings": [ { "file": ".config/sluice.toml", "line": 12, "gate": "main",
                    "entry": "#check-openspec",
                    "why": "no task of the tree has the tag check-openspec" } ] }
]
```

`after` lists submissions this one must land after. `attempt` counts how
many times this worktree has submitted to this branch. `from.worktree`
is the branch the work was submitted from; `from.path` is the worktree
itself, for a reader to match a submission to the session that made it.
A submission written by an older sluice has no `path`.

`from.host` is the host the submit ran on, by the name its peers know
it by, and `from.session` is the session it ran in. Under herdr that's
`herdr:<pane>@<socket>`: the pane and the herdr server it's on. A
submit run in no herdr pane has no `session`. The round that decides
the outcome types a notice into that pane, one line to the agent there,
when the round runs on the same host:

```text
[sluice] #13 failed on feature/concurrent-units: tests:t-batch-cards. sluice wait 13 shows why. sluice confirm 13:failed once you have read it.
```

The notice ends with the key the agent confirms the outcome by, once it
has acted on it. The outcome itself is an event of the store of the
submission's drive ([outcomes owed](#outcomes-owed)). It is owed to the
work that submitted it while it lies past that work's position in that
store, and a submission's record holds no mark of it. `sluice status <id> --json`, a wait's `--json` and each element
of `sluice inbox --json` give a decided submission's `delivery`, where
it stands:

```json
"delivery": { "key": "13:failed", "number": 7, "reader": "batch-review", "state": "owed",
              "recorded_at": "2026-10-11T09:21:50Z", "expires_at": "2026-10-18T09:21:50Z",
              "handed": [ { "by": "notice", "at": "2026-10-11T09:21:55Z" } ],
              "confirmed": null, "known": true }
```

`number` is its place in its store's order. `state` is `owed`,
`expired` once it has gone unconfirmed past its expiry, or `done` once
its reader's position reaches it, by its own confirmation or a later
one's, at `confirmed`. `handed` lists each time it was handed over and
how; `known` says whether anything has been confirmed under the
reader's name. A submission by name, a withdrawn one, one not decided,
and one whose outcome an earlier sluice kept in the branch's state have
none.

A submission written by an older sluice may hold `delivered` and
`delivered_to`, or `told` and `told_to`: sluice reads none of them, and
drops them the next time it writes a live submission. An outcome the
round has yet to push waits in `branch.json`'s `outbox`, each item
holding it under the key `told`, which an older sluice on another host
still reads. The notice of a [hold on a
check](/reference/commands/#a-check-that-holds-the-branch) waits there
too, though it's no outcome: `{"id": "12:held-20261222T101500Z",
"submission": 12, "told": {"outcome": "held", "check": "root:format",
"file": "src/lib.rs"}}`.

A submission that landed beside the queue, because no required check
reads its changes, has `"beside": true`, and `covered_by`, the result
that covered the revision it landed on, in the form `branch.json` gives
it. Its notice reads `[sluice] #15
landed on feature/concurrent-units as 4e1a07c beside the queue: no
required check reads its changes.` A submission can wait all the same,
though no check reads its changes on the branch as it is. Then it has
`"beside": { "behind": 13, "why": "read" }`, naming the submission
whose combination's checks read it. With `"why": "conflict"` it names
the submission whose work it conflicts with. A submission that a check reads on the branch as it is
has no `beside`. A submission made with others in one act has `"act"`,
the id of the act's first.

A passed submission waiting under its branch's [`hold`](/reference/configuration/#hold)
has `"held": { "by": [12, 13, 14], "until": "2026-10-11T09:26:40Z" }`:
the longer combination it waits for, by its submissions, and when the
hold runs out. Nothing reads it to decide; the round decides from the
branch's record, where each combination that passed has `passed_at`.

A submission that has landed or been withdrawn moves, unchanged, from
`submissions/` to `.finished/` in the same write that records its outcome,
once no combination or landing still names it. A round, `sluice
overview`, `sluice` alone and `sluice status <branch>` read only the
branch's own record, `submissions/` and `finished.jsonl`, so they cost
the size of the queue, not of the branch's history. `sluice status <id>`
reads a finished submission's one file, and `sluice status <branch>
--all` reads them all. Records written by an older sluice move on the
branch's next write.

A pull request's submission comes from `pull/<n>`, its number on
GitHub, in place of a worktree: `"from": { "agent": "agent-2",
"worktree": "pull/41", "head": "cards" }`, with no `path`; `head`
is the branch the pull request was opened from. Its agent is the one the pull request's
description names, in the comment `sluice submit` writes there, or
else whoever opened it. Each new commit on the pull request is a new
submission from the same `pull/<n>`. A pull request still waiting for
review or checks has no submission at all: its state is read from GitHub
each round, and shown there as the `sluice` check. Submission ids
are numbered in order, and that order is the queue's order.

A [submission by
name](/reference/commands/#submitting-a-branch-by-name), `sluice
submit main --head feature/runner`, names the branch as its work and
its head: `"from": { "agent": "feature/runner", "worktree":
"feature/runner", "head": "feature/runner", "host": "build-1" }`. It
has no `path` and no `session`, wherever the submit ran. Its agent is
`SLUICE_AGENT` where the submit's session set it, and the branch
otherwise. `from.head` equal to `from.worktree` marks a submission by
name, and no other field does: a worktree's own submission has no
`head`, and a pull request's `worktree` is `pull/<n>`. Its outcome goes
to no session, so it is owed to no one: no store holds an outcome of
it, it gives no `delivery`, and the log holds no `pending` event for
it. A worktree that has
checked out the branch submits the same work, by `from.worktree`, so
each withdraws the other's earlier submission and `attempt` counts both.
To a branch with pull requests, the submission is the pull request's,
from `pull/<n>` with `head` the branch.

A withdrawn submission has `"withdrawn": { "by": "operator", "at":
"2026-10-11T09:30:02Z" }`: who withdrew it, and when. An older sluice
withdrew a host's own submissions of its branch's pull requests when it
found another host taking them in, a hand-over, and gave such a
submission's `withdrawn`, and its log line, `"handed_over_to": "build-2"`,
that host; one older still gave none, and its `by` reads `build-2 takes
main's pull requests in`. sluice reads `handed_over_to` and no longer
writes it. Such a submission holds no pull request: the host that keeps
the branch submits it again at its latest commit.

## The log

One event per line. A test is logged when it runs, a failure exactly
like a pass, and a replayed result is logged as a replay, never as a
run:

```json
{"schema":"sluice/log@1","event":"ran","combination":"9ab3d07c11","task":"tests:t-after","hash":"4d1e22b0c9","outcome":"pass","host":"build-1"}
{"schema":"sluice/log@1","event":"replayed","combination":"9ab3d07c11","task":"tests:t-amend","hash":"77aa01f3de","outcome":"pass"}
{"schema":"sluice/log@1","event":"ran","combination":"e20a6f9b48","task":"tests:t-batch-cards","hash":"5c0e97aa21","outcome":"fail","host":"build-1"}
{"schema":"sluice/log@1","event":"blamed","id":13,"combination":"e20a6f9b48"}
{"schema":"sluice/log@1","event":"landing","ids":[12],"from":"c41e8f2d90","to":"b7d2e94f03"}
{"schema":"sluice/log@1","event":"landed","ids":[12],"to":"b7d2e94f03"}
```

`landing` is written before the branch moves and `landed` after, so a
round that crashes between the two is finished correctly by the next
one. A landing the forge refused is logged once for each of the
forge's distinct words, `forge_refused`, however many rounds push it:

```json
{"schema":"sluice/log@1","event":"forge_refused","ids":[12],"words":"remote: error: GH013: Repository rule violations found for refs/heads/main."}
```

Each state a run is written in is logged with it, naming its
combination and its system: `claimed` with the claim's holder as
`host`, and `opened`, `running`, `ended`, with `why` where it ended
with checks undecided or with nothing run, and `closed`, each with its
number among the combination's runs:

```json
{"schema":"sluice/log@1","event":"opened","combination":"9ab3d07c11","system":"macos-arm64","run":1}
{"schema":"sluice/log@1","event":"running","combination":"9ab3d07c11","system":"macos-arm64","run":1}
{"schema":"sluice/log@1","event":"ended","combination":"9ab3d07c11","system":"macos-arm64","run":1}
{"schema":"sluice/log@1","event":"closed","combination":"9ab3d07c11","system":"macos-arm64","run":1}
```

A move of the queue between its homes is logged as it is written:
`moving` in the home it leaves, naming where to and the revision whose
policy chose it; `stayed` there when a later policy names that home
again; and `carried` in the home that took the queue, each submission's
number as it was and as it is now:

```json
{"schema":"sluice/log@1","event":"moving","to":"origin","chosen_at":"4f6fe55f9e"}
{"schema":"sluice/log@1","event":"carried","to":"origin","numbers":{"52":52,"53":61}}
```

`pending` is logged once when the round's push isn't taken, with `why`
in the words of whatever didn't take it, and no round tries again. A
hand-over and a confirmation are events of the outcome's store, and
`host/log` says each. A hand-over names its repository, branch,
submission and key, its way and where it reached. The way is `notice`
(typed into the session's pane), `pull-request` (posted on the request),
`inbox` or `wait`. Where it reached is the pane, the request, the
worktree's path or the agent. A confirmation names the reader and who
confirmed it: `confirm`, `operator`, `resubmission` (the worktree
submitted again), or the way that confirmed it on receipt. A log written
by an older sluice may hold `handed`, `confirmed` and `delivered` lines;
they read as they were written:

```json
{"schema":"sluice/log@1","event":"handed","id":12,"key":"12:landed","by":"notice","to":"herdr:w1:p2@/tmp/herdr/herdr.sock"}
{"schema":"sluice/log@1","event":"confirmed","id":12,"key":"12:landed","reader":"batch-review","by":"confirm"}
{"schema":"sluice/log@1","event":"pending","id":13,"notification":"13:failed","why":"agent is blocked"}
```

## Outcomes owed

The store of each drive holds the outcomes owed of that drive's
submissions, every repository's, as events in the store's order
([the drive's store](#the-drives-store)). The round that decides a
submission landed, blamed or in conflict records its outcome once, as a
`v4.Delivery` in the store of its submission's drive. Its key is the
repository, the branch, the submission and `landed`, `failed` or
`conflict`. The notice of a hold on a check is one too, under
`<id>:held-<start>`, `<start>` being when the hold began, as in
`12:held-20261222T101500Z`, so a later hold has a key of its own. It's
handed over only while that hold keeps the submission waiting. Its number is its place in that store's order, which the
store gives it, and no count of sluice's numbers it again. The outcome
names the submission's work, the worktree's branch or `pull/<n>`, under
its repository, as its reader, with the notice as its message, and
expires after the host's
[`[deliveries] expire_after`](/reference/configuration/#deliveries),
a week where unset. Each hand-over is an event of its own beside it, and
so is a name the first time anything is confirmed under it.

The round's outbox item for an outcome stays in `branch.json` until the
outcome stands in the store. Where the store can't be written, `host/log`
names the store and the submission, the round goes on, and the branch's
next round tries again. A round that finds the outcome recorded already
records nothing more.

A worktree and a pull request keep no record of their own of what they
took. So sluice holds one position for each in each store: the number of
the last outcome it confirmed there, held in its latest confirmation,
whatever that outcome's branch. A confirmation moves the position
forward only, so it also covers the reader's earlier outcomes in that
store, on any branch. An outcome is owed while its number lies past its
reader's position. A hand-over moves no position. A tool that keeps
its own position, such as flume, reads a drive's outcomes past it with
`sluice outcomes`, and sluice holds no position for it:

```json
{"format": "weir-delivery/3", "key": "acme/app:feature/concurrent-units:12:landed", "readers": ["acme/app:batch-review"], "message": "[sluice] #12 landed on feature/concurrent-units as b7d2e94.", "recorded_at": "2026-10-11T09:21:50Z", "expires_at": "2026-10-18T09:21:50Z"}
{"format": "weir-handover/1", "key": "acme/app:feature/concurrent-units:12:landed", "reader": "acme/app:batch-review", "by": "notice", "at": "2026-10-11T09:21:55Z"}
{"format": "weir-confirmation/3", "key": "acme/app:feature/concurrent-units:12:landed", "reader": "acme/app:batch-review", "at": "2026-10-11T09:40:12Z"}
{"format": "weir-known/1", "reader": "acme/app:batch-review", "known_at": "2026-10-11T09:40:12Z"}
```

An outcome nobody confirms stays, expired, and `sluice status <branch>`
shows it under its reader until someone confirms it, the operator with
`sluice confirm <key> --as operator` for a worktree that is gone.

An outcome stays in its store whatever becomes of its submission: while
it's in the queue, once it moves to `.finished/`, and after its reader's
position passes it. `sluice inbox`, `sluice outcomes` and `sluice status`
read it there. Nothing of an outcome is kept in the branch's state: no
outcome, no hand-over, no position and no number. A `deliveries.jsonl`
that an earlier sluice left in a branch's state is neither read nor
refused, and the outcomes it held aren't handed over; `sluice status
<id>` and `sluice wait <id>` still give each decided submission.

An outcome of a submission that names no drive, decided by another
host's round on a branch whose state is on its remote, is in that host's
`sluice_local`, which nothing reads from here. Hosts that share a branch
read each other's outcomes through a drive that an account's `host.toml`
names, whose store syncs.

`held` is logged once for each revision a held branch is read at, with
the landing it lacks, and `accepted` when the operator accepts that
revision with `sluice branch accept`:

```json
{"schema":"sluice/log@1","event":"held","read":"10e4791a2b","lacks":"c43609b8e1"}
{"schema":"sluice/log@1","event":"accepted","revision":"10e4791a2b","lacked":"c43609b8e1"}
```

`key_held` is logged once as the branch holds on a check, with the file
its key names, the combination and the submissions it held then.
`key_hold_ended` is logged as the hold ends, with the revision that
changed the check's inputs, or with no `revision` where none of its
submissions was left in the queue:

```json
{"schema":"sluice/log@1","event":"key_held","check":"root:format","file":"src/lib.rs","combination":"e20a6f9b48","ids":[12,13]}
{"schema":"sluice/log@1","event":"key_hold_ended","check":"root:format","revision":"8079db3c55"}
```

`gate_held` is logged once as a branch begins to wait on required checks
that nothing gives, with the checks, the combination that failed for
them and the submissions that wait. `gate_hold_ended` is logged once as
the wait ends, with the branch's revision that gives them or stops
requiring them,
or with no revision when no submission is left to wait:

```json
{"schema":"sluice/log@1","event":"gate_held","entries":[{"gate":"main","entry":"#gone","line":12}],"combination":"9ab3d07c11","ids":[7]}
{"schema":"sluice/log@1","event":"gate_hold_ended","entries":[{"gate":"main","entry":"#gone","line":12}],"revision":"8079db3c55"}
```

`not_asked` names the required checks that a combination's own policy
drops with their tasks, and so asks for no result of. It's logged when a
round reads them, and again when it reads others:

```json
{"schema":"sluice/log@1","event":"not_asked","combination":"9ab3d07c11","checks":["old:test"]}
```

`copy-behind` is logged when a round can't set this host's own branch
of a branch kept on a remote to its landing. It's logged once for each
revision that branch holds, landing and reason. `copy-levelled` is
logged when a round sets one that was behind. `copy` is the revision
this host's branch holds:

```json
{"schema":"sluice/log@1","event":"copy-behind","host":"build-2","copy":"10e4791a2b","lacks":"c43609b8e1","why":"git holds the lock on refs/heads/feature/x"}
{"schema":"sluice/log@1","event":"copy-levelled","host":"build-2","copy":"c43609b8e1"}
```

An earlier sluice kept `forge/intake/` in the host's state, for a mark
it pushed to the remote, `refs/sluice/intake/<branch>`. Nothing reads
either now: the folder may be removed, and the mark deleted as the
[pull requests guide](/guides/pull-requests/) says.

`read-refused` is logged when a round can't read the branch, or its
state, from the branch's remote, or when the host's intake can't ask
GitHub for the branch's pull requests. It names the host, the remote, the
ref the round asked for and what git said, whole; an intake's line adds
`"intake": true`, names what it asked, `<branch>'s pull requests` or
`pull/<n>`, and says what GitHub said, and its `read-again` is so marked
too. An intake's lines are kept apart from the rounds', in `.intake/`,
so a round that reads the remote again ends none of them. It's logged once for each
ref and words while that host's rounds are refused, never once a round,
and each host logs its own. The first round on that host that reads the
remote again logs `read-again`. `since` is when the first round was
refused, `stood` how many seconds since then, and `rounds` how many of
that host's rounds it refused:

```json
{"schema":"sluice/log@1","event":"read-refused","host":"build-1","remote":"origin","asked":"refs/heads/main","said":"remote: Repository not found.\nfatal: repository 'https://github.com/acme/app.git/' not found"}
{"schema":"sluice/log@1","event":"read-again","host":"build-1","remote":"origin","since":"2026-10-26T09:16:40Z","stood":1800,"rounds":12}
```

`lost` is logged when a run has no outcome: its executor stopped before
it reported, or it left tests not run and failed none on its own
result. Its combination is tested again. `not_run` lists each test the
run left not run, with its `reason`. A test that passed in a run that
kept no proof of it also has `key`, the key of the manifest that's
missing. That's the test's own key, or, as its reason names, the key of
a task it depends on. A line written by an older sluice has no `key`:

```json
{"schema":"sluice/log@1","event":"lost","combination":"e20a6f9b48","not_run":[{"task":"tests:t-after","reason":"it passed, but nothing the run kept proves it ran: moon's manifest of it is not in /home/me/app/.moon/cache, where moon kept none of the run's manifests","key":"4d1e22b0c9"}]}
```

`detail` is logged after a run with what its runner said of it beyond
its results. `detail` holds how long the run took, its estimate and the
files it read as changed; `kept_out`, the required tests it keeps out of
its CI mode. After a run in which a test didn't pass, `refused` says
what the sandbox refused the run, and `refusals_unread` why sluice
couldn't read it. The run's fails stand either way. No verdict reads
this event:

```json
{"schema":"sluice/log@1","event":"detail","combination":"e20a6f9b48","refused":"sluice's sandbox refused the run network-outbound /private/var/run/mDNSResponder (a name lookup, by bun)"}
{"schema":"sluice/log@1","event":"detail","combination":"e20a6f9b48","refusals_unread":"log: exited 1 before it was ready"}
```

`unproven` is logged when a run replayed tests whose keys no result the
branch counts proves, so they run again with no replay. `tasks` names
them. `keys` names each with its `task`, its `key` and `why`, the first
of these that holds:

- `no run of its key is recorded`;
- `its runner never caches it, and no run of it on this commit is
  recorded`, for a test whose results count
  [only on the commit they ran on](/reference/configuration/#flaky). The
  reasons after this one read its results on this commit alone;
- `its key ran only on another system`;
- `no result of its key is signed by a signer the branch counts`, on a
  branch whose state is on its remote, or `no result of its key is by a
  run the branch trusts`, on a branch in a host's own files;
- `no result of its key is signed by a signer its [runs_on] admits`, on a
  branch whose state is on its remote, where the policy's
  [`[runs_on]`](/reference/configuration/#runs_on-where-a-check-may-run)
  keeps the test elsewhere than where its key ran;
- `no result of its key was held to this run's limits`;
- `no result of its key was run under this run's grant`;
- `no result the branch counts for its key is a pass`.

On a branch whose state is on its remote, a replay whose key is proven
still needs a result of its own on the combination, as its landing asks
for one. A replay with none is named here too, and `why` says what the run
lacked: moon's manifest of the test, or of a task it depends on, or a key
that the combination's tree doesn't bear out.

A line written by an older sluice has no `keys`:

```json
{"schema":"sluice/log@1","event":"unproven","combination":"9ab3d07c11","tasks":["tests:t-amend"],"keys":[{"task":"tests:t-amend","key":"77aa01f3de","why":"no result of its key is signed by a signer the branch counts"}]}
```

`proof-missing` is logged when a run on a branch whose state is on its
remote passed a test, or replayed one, and kept no proof of it, so the pass has
no result.
It names the host that read the run and why. The reason names whose
manifest is missing, the test's own or one of a task it depends on, and
the store it was looked for in. It also says what that store shows of
itself. Either the store doesn't exist, or the user sluice runs as can't
write it or a directory of it. Otherwise it says whether moon kept
others of the run's manifests there. It's logged once for each reason while that
host's runs keep no proof, never once a run, and each host logs its
own. The first run on that host that proves a test that passed, and
leaves none without proof, logs `proof-kept`. `since` is when the first
such run was read, `stood` how many seconds since then, and `runs` how
many of that host's runs it touched. A run that passed nothing ends
nothing:

```json
{"schema":"sluice/log@1","event":"proof-missing","host":"build-1","why":"it passed, but nothing the run kept proves it ran: moon's manifest of it is not in /home/me/app/.moon/cache, where moon kept none of the run's manifests"}
{"schema":"sluice/log@1","event":"proof-kept","host":"build-1","why":"it passed, but nothing the run kept proves it ran: moon's manifest of it is not in /home/me/app/.moon/cache, where moon kept none of the run's manifests","since":"2026-11-09T09:16:40Z","stood":1800,"runs":3}
```

`start-failed` is logged when a host or pool could not start a run of the
branch: its tests' start failed before any test ran. It names the host,
or `pool/<pool>`, the run's `system` where the policy names one, the step
that failed and what the step said. The step is `equip`, `runner`,
`executor`, `checkout`, `room`, `setup` or `dispatch`, the forge's
refusal of the pool's job, or `start` where it isn't known. A pool's step
is `setup` where the machine's setup couldn't be installed, or where the
tree under test names none that sluice can read. Nobody is
blamed for it, and the run counts toward no runs in a row. It's logged
once when the runs on that system begin failing, and again when the
failing step changes, never once a run. The first run that host starts,
or that pool on that system, logs `started-again`, with the same
`system`, the step that failed last, `since` when the first such run
failed, `stood` how many seconds since then, and `runs` how many of the
runs could not start:

```json
{"schema":"sluice/log@1","event":"start-failed","host":"build-1","step":"equip","words":"toolchain: devenv print-dev-env exited 1: error: no such file"}
{"schema":"sluice/log@1","event":"started-again","host":"build-1","step":"equip","since":"2026-12-05T10:00:00Z","stood":1800,"runs":7}
{"schema":"sluice/log@1","event":"start-failed","host":"pool/forge","system":"linux-x64","step":"equip","words":"proto install: could not be run: No such file or directory"}
```

`protected` is logged once for each command a host's protection
refused, with the `host`, the `ref`, its `from` and `to`, and `by`, the
command as git ran it. `to` is `null` for a deletion. Each later write
of that command refused on that host is counted in `branch.json`'s
`refused_writes`, with no event. A day after the last of them,
`protected-ended` is logged with `times`, how many were refused, and
the `first` and the `last`. The next write to the state logs it, at
the time the day ended, and the command's next refused write is logged
as `protected` again. When one host has more than twenty commands
counted on the branch, the one refused longest ago ends at once:

```json
{"schema":"sluice/log@1","event":"protected","ref":"refs/heads/main","from":"10e4791a2b","to":"8079db3c55","by":"git -C /home/me/app update-ref refs/heads/main 8079db3c55e9d71f5ee7c92d6dc9e92ffdad17b8 10e4791a2b86f7e437faa5a7fce15d1ddcb9eaea","host":"build-1"}
{"schema":"sluice/log@1","event":"protected-ended","host":"build-1","ref":"refs/heads/main","command":"git -C /home/me/app update-ref refs/heads/main <revision> <revision>","times":2024,"first":"2026-10-30T05:50:23Z","last":"2026-11-02T16:01:20Z"}
```

A round that can't read the branch or its state forms, starts and lands
nothing, and says why to whoever ran it, as before. When the state is on
the remote that refused it, the round can't write these events either.
The host keeps them, and its first write to the state after writes them,
each with the time it happened. So an event written late can read
earlier than the one before it.

`released` is logged when a combination's checkout is released. One
freed at the operator's `--accept-failure` carries `accepted`, what had
failed of its release:

```json
{"schema":"sluice/log@1","event":"released","place":"sluice/try/main/48","accepted":"the release command of /home/me/repo/.git/sluice/.places/sluice+2Ftry+2Fmain+2F48 ended exit status: 2: usage: scripts/preview up"}
```

`release_failed` is logged for each try of a release that failed, with
what failed and how many tries so far; `held` is true on the try after
which it is tried no more. `gone` is logged when a run or round frees a
checkout whose directory no longer exists, or that git no longer lists
as a worktree. Before it frees one, it runs the release command the
checkout's last run stored, once, from its scratch directory. `ran`
says whether its runs stored one to run, and `failed` what it printed
when it failed; the checkout is freed either way and never tried again.
For a worktree it also names the worktree:

```json
{"schema":"sluice/log@1","event":"release_failed","place":"sluice/try/main/48","failed":"…: usage: scripts/preview up","tries":4,"held":true}
{"schema":"sluice/log@1","event":"gone","place":"session//home/me/wt/unit-c","worktree":"/home/me/wt/unit-c","ran":true}
```

While a checkout's release is failing, `branch.json` keeps it in
`failed_releases`: its `place`, what `failed`, its `tries`, when it was
last tried (`at`), `stopped` once it is held, and on a branch whose
state is on its remote the `host` that made it. It leaves the list once
it is released, freed or found gone. A worktree's or a preview's own
release that failed is kept on its record in `.places/` or `.previews/`
as `release_failed`, since those are the host's alone.

Full example files are in the repository under
[docs/examples/state](https://github.com/boomdrivedev/sluice/tree/main/docs/examples/state).

## The version

`version` is bumped on every write, and a round writes only if the
version is still the one it read. Two rounds never both write; the one
that loses reads again. On a branch whose state is on its remote, the
same rule is a push with an expected old value, and it holds between
hosts as it does between rounds on one
([above](#a-branch-whose-state-is-on-its-remote)).

## What a landing looks like in history

One merge commit per submission: first parent the branch, second parent
the agent's head, so the agent's commits stay in history and `wt list`
shows its worktree as merged. What was tested rides along as trailers,
which outlive the state files:

```console
$ git log -1 feature/concurrent-units
commit b7d2e94f03
Merge: c41e8f2 3f9c2e1
Author: sluice <sluice@localhost>

    chore(land): #12 touches

    Sluice-Submission: 12
    Sluice-From: agent-1 (touches)
    Sluice-Tested: 9ab3d07c11
    Sluice-Result: passed (2 run, 31 replayed)
    Sluice-Judged-At: c41e8f2d907a3b5e1c6f84d2a0b9e7c3f5182d6a
```

`Sluice-Judged-At` names, in full, the revision of the branch whose
checks and policy judged the submission, which is the revision the
landing moved the branch from. Submissions that landed together name
the same one. For all but the first of them, the commit's first parent
is another commit: the landing before it.

On a branch sluice pushes to GitHub as
[its app](/guides/github-app/), the landing and the commits that
keep its records name the app's bot, `<app slug>[bot]`, as author and
committer. GitHub then shows the app on every landing. Every other
landing names `sluice <sluice@localhost>`, as above.

A landing beside the queue names no combination, since none was run.
Its `Sluice-Result` says so, then names the result it stands on:

```console
$ git log -1 --format=%B feature/concurrent-units
chore(land): #15 guide

Sluice-Submission: 15
Sluice-From: agent-4 (guide)
Sluice-Result: passed (0 run, 0 replayed) beside the queue: no required check reads its changes; covered by the result at b7d2e94f031c5a8e6d2f40b9a7c3e1d58f6a2b47, passed (2 run, 31 replayed)
Sluice-Judged-At: b7d2e94f031c5a8e6d2f40b9a7c3e1d58f6a2b47
```

The first word of `Sluice-Result` is the landing's own result. It is
`passed` on every landing, since a branch moves only on a result that
passed, and the counts after it are what that landing ran and replayed.
A landing beside ran nothing, because no required check reads its
changes. The rest of the trailer names the result that covers the
revision it landed on: the revision of the branch that result landed
as, in full, and that landing's own words. A tool that reads a
branch's head as passed reads the first word.

The landing commit carries exactly the tree that was tested, so when the submissions ahead of a
combination land as they were tested, the combination is the same one on
the new revision and is not tested again.
