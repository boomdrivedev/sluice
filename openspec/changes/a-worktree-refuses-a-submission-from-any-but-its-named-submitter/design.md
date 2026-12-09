# Design

## Context

See proposal.md for why. What shapes the approach:

- `a-worktree-names-its-one-submitter@e3f949d727a0` rules the claim, the
  check, the refusal and the claim's end, and binds flume and sluice. A
  submitter is a resident that serves its own socket
  (`residents-ask-each-other-by-socket`), and sluice names it by its
  socket's path alone, so sluice knows no tool by name.
- `sluice host` answers each connection in `host_process::answer`: a
  hello, then one request of `protocol::Request`, tagged by `ask`.
  Changes go through `changes::answer`, which runs the command's own code
  on the pool for blocking work. `Request::Submit` carries the client's
  folder and the command's flags; `--check` is `Request::Forecast`, and
  `--status` is a read answered as a change is.
- tokio's `UnixStream::peer_cred()` gives the kernel's process id of the
  other end, from `SO_PEERCRED` on Linux and `LOCAL_PEERPID` on macOS. On
  the end that accepted, it is the process that connected. On the end
  that connected, it is the process serving the socket: on Linux the one
  that called `listen`, on macOS the last one that used the listening
  socket.
- `flume host` binds and listens on its own socket, `host-<key>.sock` in
  flume's own folder of `/tmp` (flume's `served.rs`), so the kernel
  reports `flume host` itself.
- Each record a tool keeps for a drive is an event of its LiveStore store
  (`every-tools-records-for-a-drive-are-its-livestore-store`), and every
  table is LiveStore's, made by a materializer
  (`tables-are-livestores-wherever-they-are-read`). `Stores` in
  `sluice-store` opens each drive's store in `host/stores/`; the drive
  `local` never syncs.
- The store's schema has versions 1 to 3 on main.
  `sluices-outcomes-are-events-of-its-store`, in verify on its own bolt,
  adds version 4.
- At session start the plugin's `session-context.sh` reads `sluice
  protect --list --json`, which `sluice host` answers on a core thread
  from the policy at the folder's head, and prints the note.

## Goals / Non-Goals

**Goals:**

- A claimed worktree's work reaches a branch only through its
  submitter's own act, whatever command, spelling or script an agent
  runs.
- One check, in `sluice host`, that every way to submit passes through:
  `sluice submit`, `wt submit`, a script, and a resident's request on the
  socket.
- Nothing changes for a worktree that no claim names.

**Non-Goals:**

- A defence against a program of the same user that removes the
  submitter's socket and serves its own at that path. The decision names
  that act as sabotage and takes no defence against it.
- A command of `sluice` that claims or releases. A command's process
  never serves the submitter's socket, so it could never pass the check.

## Decisions

### 1. The kernel's two process ids prove the submitter

A claim, a release and a submission are each checked the same way. The
sender is the process id that `peer_cred()` gives for the connection
`sluice host` accepted. The submitter is the process id that
`peer_cred()` gives for a connection that `sluice host` opens to the
claimed socket, within 2 seconds, and closes having written nothing. The
two are compared while both connections are open, so a process id that
the system gave again to another process never matches. Where the
connection to the socket fails, no process serves it; where it does not
connect within the bound, the check says that the socket did not answer.
The connect completes in the kernel's backlog with no accept, so a
submitter busy waiting on `sluice host`'s answer to its own request
still passes.

The sender's id is read in `host_process::answer` before the stream is
split, and passed to the claims module and to `changes::answer`. A new
module, `host_process/claims.rs`, holds the check, with the kernel's two
reads behind a small seam so its decisions are units over a fake.

Not taken: a word from the caller, an environment variable, a flag or a
file, which any program of the user can give. A question to the
submitter for its own process id, which would make sluice speak the
submitter's protocol. A scan of the process table for the process holding
a listening socket at the path, `/proc/net/unix` on Linux and
`proc_pidfdinfo` on macOS: two code paths and a scan where one call on a
connection serves both systems.

### 2. A claim is an event of the store of the drive `local`

`schema/v5/` holds `WorktreeClaimed.schema.json`,
`WorktreeReleased.schema.json` and `shared.schema.json`:

- `v5.WorktreeClaimed`: `worktree`, the absolute path of the worktree's
  top resolved through every link; `branch`, the branch the claim gives;
  `socket`, the absolute path of the submitter's socket, its folder
  resolved through every link; `claimed_at`, a `date-time`.
- `v5.WorktreeReleased`: `worktree`, `socket`, `why` (`released` or
  `removed`) and `released_at`.

Each names the permission `sluice.claim`. `shared.schema.json` defines
`path`, an absolute path of 1 to 4096 characters, and the branch as
version 3 has it. Each event file gives two examples or more.

`tables::schema()` adds `claims`, keyed by `worktree`, with `branch`,
`socket`, `claimed_at`, and nullable `released_at` and `released_why`.
`v5.WorktreeClaimed` writes the row, replacing the row it finds, so a new
claim clears an end. `v5.WorktreeReleased` sets `released_at` and
`released_why` on the row of its worktree whose `socket` is the event's,
so a late release for another socket ends no claim. A claim stands where
its row has no `released_at`. Each check reads the table through
`Stores::rows` on the drive `local`, and keeps no copy.

The claim goes to `local` whatever drive the claimant's work belongs to:
it names paths and a socket on this host, which mean nothing on another,
and the check must find it whatever drive a submission names. The
permission `sluice.claim` is one no member holds, so the cloud would take
no claim into a synced drive.

Not taken: the store of the drive the place's work belongs to, which
syncs paths of this host to the cloud and makes a check read every
drive. A file in `sluice host`'s folder, which breaks
`every-tools-records-for-a-drive-are-its-livestore-store`. The permission
`sluice.submit`, which a member holds.

A claim reaches the store through weir-resident's commit, as each event
does, so weir checks it against the one list of versions that sluice
gives as spoken for every store it opens
(`weir-residents-commit-checks-each-event-as-the-cloud-speaks-its-store`),
and a claim is recorded only where the store speaks version 5. Version 5
is spoken only once boomdrive-cloud's pin on main marks it
(`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it`),
as version 4 is, so `SPOKEN` in `sluice-store` does not name 5 in this
change. Until it does, the commit refuses each claim naming the version,
`sluice host` answers the claim with that refusal and records nothing,
and with no claim recorded every worktree submits as before. `Stores`
takes the list it opens each store with as a value, `SPOKEN` unless one
is given, and the units that record a claim give one that names 5. The
cloud's change `the-cloud-speaks-version-5-of-sluices-store` marks 5, and
sluice's change `every-host-records-each-worktrees-claim` then lists it
as spoken and proves through the binary each step that needs a claim
recorded.

Not taken: a list for the drive `local` alone that names 5. A version the
pin does not mark can change or go, and `local`'s log keeps every event
committed to it, so a claim committed before the mark could keep a shape
that later changes.

The version is 5 because `sluices-outcomes-are-events-of-its-store`
holds 4. That change lands first and the bolt takes it in; where the base
holds no `schema/v4/` when task 1.1 is built, the builder stops short
with `flume needs` rather than take version 4.

### 3. Two requests on the socket: `claim` and `release-claim`

```json
{"ask":"claim","worktree":"/w/change--x","branch":"change/x","socket":"/tmp/flume-501/host-0a1b2c3d4e.sock"}
{"ask":"release-claim","worktree":"/w/change--x","socket":"/tmp/flume-501/host-0a1b2c3d4e.sock"}
```

`sluice host` answers `"ok"` where it took the request, as it answers
`serve`, and `{"error":"<words>"}` where it refused. It answers
both on the connection's task, before any read or change: they note no
repository, put back no hook and wake no pass.

A claim is refused, with words that name what failed, where:

- `worktree` or `socket` is not absolute, or `branch` is empty;
- `worktree` is not the top of a git worktree, a folder holding `.git`;
- the sender is not the process serving `socket` (decision 1);
- a standing claim of the worktree names another socket. The words name
  that socket. A claim for the socket that already holds the worktree is
  taken, and gives the claim its new branch.

A release is refused where no standing claim of the worktree names
`socket`, or where the sender is not the process serving it.

Not taken: the last claim wins, which lets any resident take a worktree
from the one that claimed it.

### 4. The check at submit, in `changes::answer`

Before a `Request::Submit` that is no `--status` runs, `sluice host`
gathers the standing claims it names:

- the claim of the worktree holding the request's folder, whatever the
  submit names, so an agent in a claimed worktree submits nothing by any
  flag;
- the claim of each `--worktree`, resolved from the folder as the submit
  resolves it;
- with `--head <branch>`, each standing claim whose `branch` is that
  branch and whose worktree is one of the repository's worktrees, read
  with gix, so a branch of the same name in another repository is not
  confused with it.

Paths are compared after each is resolved through every link. Where any
claim gathered is not served by the sender, nothing runs, nothing is
queued, and the answer is `Submitted` with no wait and the refusal as its
output. A waiting submit prints it and exits; `wt submit`, which runs
`sluice submit` as its child, exits as it did. `--check` is a forecast and `--status` a read, so neither is
checked.

The refusal, in the user's words, for each claim refused:

```console
$ sluice submit main
refused: only the submitter at /tmp/flume-501/host-0a1b2c3d4e.sock submits change/x, from /w/change--x; nothing was submitted
```

Where no process serves the socket, it adds `, and no process serves
/tmp/flume-501/host-0a1b2c3d4e.sock now`. It names no command to run.
It exits `7`, a code no other outcome uses (`0` to `6`, `64` and `130`
are taken, `6` by a landing the forge refused). `told::Kind` gains `Claimed`, whose word is `claimed`; its
document is `{"error":{"kind":"claimed","message":…,"next":[],"submitter":{"socket":…,"worktree":…,"branch":…}}}`,
`submitter` naming the first claim refused. Under several worktrees it
also carries `worktrees`, as a group refusal does.

### 5. A claim's end

A release from its submitter writes `v5.WorktreeReleased` with `why`
`released`. `pass::release`, after it releases the places whose worktree
is gone, reads the standing claims and writes `v5.WorktreeReleased` with
`why` `removed` for each whose worktree no longer exists, said once in
the host's log with the worktree and the socket. A claim of a gone
worktree held until then refuses only a submission from that path, which
no folder holds.

### 6. The session note in a claimed worktree

The `Protected` read takes the claim of the folder's worktree, read on
the connection's task before the core thread answers, and its document
gains `submitter`, `{"socket","branch"}`, where a claim stands, and holds
no `submitter` otherwise. `session-context.sh` reads it with the shell's
own expansions, as it reads `protected`, and in a claimed worktree says,
in place of the submit, wait and worktrunk sentences:

> Only the submitter at `<socket>` submits `<branch>`, this worktree's
> branch: commit your work, and never submit it, by any command or
> script; sluice refuses a submission from here that does not come from
> that submitter.

The sentences on protected branches, `sluice inbox` first
(`a-starting-session-collects-its-owed-outcomes-first`) and `sluice
exec` stay.

### 7. Where it is written for readers

The site's `reference/commands.md` gains, after "Refused at submit", a
section "A worktree's submitter": the claim and release requests as
above, the check, the refusal and exit `7`; the exit codes paragraph
names `7`. `reference/state.md`'s section on the drive's store names
version 5 and the table of claims. The plugin's using-sluice skill says
that in a claimed worktree the session commits and the submitter
submits.

## Risks / Trade-offs

- [A submitter whose socket a service manager listens on is reported as
  the service manager on Linux] → `flume host` listens on its own socket.
  The section of `commands.md` says that a submitter listens on its own
  socket.
- [An agent makes a new worktree on a new branch beside its claimed one,
  and submits from there] → that worktree is no claimed one, so the
  check does not hold it. The refusal and the note say plainly that the
  submitter alone submits, so an agent that goes on does so knowingly.
  The decision gives no defence here.
- [A submitter crashed and not restarted] → each submission of its
  worktrees is refused, saying that no process serves the socket, until
  the submitter is running again. That is the decision's point 6: no
  override.
- [The connection `sluice host` opens is one more client of the
  submitter, sending nothing] → flume's own change makes `flume host`
  take a connection that closes before its hello as asking nothing.
- [A claim event in the local store while the schema's version 4 is not
  on the base] → decision 2: the builder stops short.

## Migration Plan

- The bolt takes `sluices-outcomes-are-events-of-its-store`'s landing
  before task 1.1. A store with versions 1 to 4 opens with the new
  table empty, as a test proves.
- Nothing is claimed until flume's own change makes `flume host` claim,
  and until sluice lists version 5 as spoken, so every worktree submits
  as before when this change lands.
- Rollback: an earlier sluice refuses the two requests as unknown, and
  flume's claim fails with those words.
