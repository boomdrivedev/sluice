# Design

## Context

See proposal.md for why. What stands today:

- `host_process/index.rs` keeps the index, `host/repositories`, a list of
  common git directories. A command notes its repository there where it
  has sluice (`has_sluice`: records, or a policy at a revision held).
- `Hosting::index().list()` is what the host serves. The upkeep's scan
  (`upkeep.rs`, `Step::Scan`) watches and looks at each one at the start,
  as the host's folder changes and at the minute's backstop. The asks'
  `Find`, the early check for conflicts, `no_queue`, `worktrees::served`
  and the settings' take-up read the same list.
- A look reads the copy alone (`index::in_play`). A fetch moves the refs
  under the clone's `refs/`, whose file event has the repository read.
  With `[clones] refresh = true`, `clones.rs` fetches each clone under
  the root once an interval, sluice's records among what it brings.
- `sluice_store::drive::Accounts` reads each account's `host.toml`
  through `weir_attach::read_attachment`, and `registered` reads flume's
  table `registered_repositories`: an array of names, or a table of each
  name to its id and its earlier names `was`.
- The runner clones each registered repository to
  `<root>/<owner>/<name>/<name>.git`, the path that `clones::clones`
  lists.

## Goals / Non-Goals

**Goals:**

- One list of what the host serves, which every reader above takes, so a
  registered repository differs from an indexed one nowhere.
- What is registered is read from `host.toml`, never copied.

**Non-Goals:**

- Any schedule or act of its own that asks a remote.
- A status or overview field that says why a repository is served.

## Decisions

### 1. The registered repositories are derived, and never written to the index

`Index::list` of the host process gives the file's repositories, then
each registered one the file does not list. `note` and `prune` act on the
file alone, and a command's `Index::at` reads the file alone.

- Not taken: noting each registered clone in the index. It then stays
  after its drive drops it, since nothing in the file says who listed it,
  and the host goes on taking its runs. A mark beside each entry would
  change the file's form and copy a fact that `host.toml` holds.

### 2. `host_process/registered.rs` keeps the set, and `read` renews it

`Registered` holds the stores' `Accounts` (none where the host has no
accounts folder), the host's `tasks::Settings`, the `Programs` that
`has_sluice` takes, the log, and under one mutex: the clones it serves,
each `host.toml`'s registrations as last read, and what it has said.

- `Registered::read()` reads the accounts, finds each clone and keeps the
  set. It blocks, so it runs on the pool for blocking work. It is called
  once before the host process serves its socket, beside the index's
  prune; at each `Step::Scan`; and in the asks' `Find`, so an ask that
  comes with a new registration is not declined for a set read before.
- `Registered::served()` gives the kept set and reads no file. `list()`
  calls it, so `no_queue` and `worktrees::served`, which list on the
  edge, do no more there than they do now.
- `has_sluice` is asked of a clone not in the kept set. One in it stays
  while it is registered and its directory stands, so a scan at the
  minute opens no repository already served. One without sluice is asked
  again at each read, which starts no process and calls no remote.
- `hosting.index()` carries the one `Registered`. The conflicts check
  takes `hosting.index()` in place of an `Index` it makes of its own.

### 3. The accounts give each registration, in the store crate

`Accounts::registrations()` gives, beside the refusals as `holding` does,
each registration of each drive that its file's `drives` names: the
`host.toml`, the name and the earlier names. `registered`, which
`holding` uses, is written over the same reading, so the two never
differ on the table's form. A drive whose repositories the cloud has not
sent registers none, so the host serves nothing on a guess.

- Not taken: reading `host.toml` in `registered.rs`. One reading serves
  every use (`every-tool-takes-its-drive-through-weirs-one-reading-of-host-toml@8cda179f9303`).

### 4. A clone is matched by its place under the root

`read` lists the clones once with `clones::clones(root)` and matches
`<owner>/<name>` without regard to ASCII case, the registered name first,
then the earlier ones in the file's order. The path kept is the one
`LocalRefs::open(bare).common_dir()` gives, as a command notes it, so the
two forms of one clone are one entry.

- Not taken: matching by the clone's `origin`. The place is how flume
  host and the runner find the host's clone, and a working copy
  elsewhere with the same origin is not it.
- Not taken: a default root where `[clones] root` is unset. The host's
  settings name it for sluice as `[host] clones` does for flume, and a
  guess could serve a folder the host does not mean. The log says it.

### 5. What a failed read keeps

A registration whose `host.toml` is not among those read, while the file
still stands, is kept from its last reading. The accounts folder failing
to list keeps all. Each cause is said once, and again only after it
changed or passed.

### 6. When it is taken up

`act` asks a scan where `seen.accounts`, beside `serve_asks`. A change of
`[clones]` taken up asks one too. The minute's backstop scans already,
which finds a clone made since, or a policy that arrived. The clone root
is not watched: a new clone waits a minute at most, and a watch of the
root would wake at every fetch and place under it.

### 7. A repository that leaves

The scan no longer lists it. `Tasks::serve` takes each scan's list, and
keeps the repositories that the scan before listed and this one does not,
until a scan or a command has the host serve them again. The scheduler of
each goes on while work is in play or a landing is held. Once nothing is,
it is marked unserved, the mark of a repository only a watch follows: its
worker is let go, and no work found there binds one. With no follower it
then ends, and no file event or freed part starts another. A watch of it
goes on by looks alone, and the scheduler ends once the watch does.

An index that does not read takes no repository away. `Tasks::forget` is
not called: it tells followers that the repository is gone, which it is
not.

A preview that the host made for the cloud's ask outlives the scheduler:
it stands until its stop or its lease's end, and is no work in play until
then. So the ask is kept while what the host made for it stands. The
asks' reading looks for a repository that the host does not serve where
the ask was kept, then among the clones of its name under `[clones]
root`. It keeps the ask where a preview's record there holds the ask's id
and a lease, or where the ask's call still runs. The record is in the
clone, so a host process that starts after the repository left finds the
ask the same way. An ask with neither is declined.

A kept ask of a repository that left is marked so. Each wake of it, a
commit, the lease's timer or the minute, acts on the asks by a call of its
own, bound as the call that takes an ask is, one at a time for each
repository. The call releases the previews nobody can use, records those
that came up, and acts on the asks as the release beside a pass does. It
runs no round and reads no queue.

- Not taken: ending the scheduler as the scan drops the repository. A run
  under test would be left with no host that ends it.
- Not taken: serving the repository until its previews are released. A
  lease lasts hours, and the host would take every run submitted there
  meanwhile, for a drive that no longer registers it.
- Not taken: releasing the previews as the repository leaves. The cloud
  gave each one its lease, and only a stop or the lease's end ends it
  (`sluice-starts-a-preview-only-at-the-clouds-asking`).

### 8. How other machines' work reaches the host

By the copy, as for any repository the host serves. While a branch's
records are refs on its remote, a machine with no commands turns on
`[clones] refresh`, whose interval is a minute at least, so it takes a
run within that interval. This change adds no fetch, since
`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63` lets
only that setting fetch on a schedule. The site's guide for a box says
which settings such a machine holds.

- Not taken: turning the refresh on by itself on an attached host. It is
  off unless the host's settings turn it on.

No claim is proposed: the invariant this builds is accepted, and the
rest is this change's own.

## Risks / Trade-offs

- [A person's attached machine takes runs of repositories no command ran
  in there] → That is the invariant. A host still claims a run only
  within its room, for its systems, and where the policy trusts its
  signer.
- [A machine with the refresh off serves the repositories and takes no
  run another host submits] → The guide says to turn it on, and the
  store's sync removes the need once the records are there.
- [Many registered repositories make a scan slow] → A served one costs a
  folder listing and a file's read; the scan runs on the pool and holds
  no command.
- [A registered repository's clone is half made as it is found] →
  `clones::clones` passes over what is no bare repository, and one with
  no policy yet is asked again within a minute.

## Migration Plan

Nothing is moved or rewritten. A host takes the version, and its first
scan serves what its drives register. An older sluice taken back reads
the index as it was, since nothing was written there.
