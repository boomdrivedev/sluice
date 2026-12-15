# Design

## Context

See proposal.md for why. What stands on `main`:

- `crates/sluice/src/profiles/fetches.rs` keeps one `Fetcher` for each
  repository's common git directory and remote in the process. Its `ask`
  joins a call in flight, answers from a call that began within `FLOOR`
  (10 seconds), answers a refusal's wait with that refusal, and otherwise
  makes the call. It keeps the age of the copy in
  `<common>/sluice-fetched/<remote>.json`, and `fetches::copies` reads it
  with no process.
- `PushedRefs::ask` is the one fetch of a remote through its fetcher:
  every branch, sluice's records, the submitted heads, the combinations,
  the signed runs and the signs of life, pruned, and the remote's HEAD
  where `refs/remotes/<remote>/HEAD` is unset.
- `Branches` routes a branch to the remote its policy names, from every
  revision of it the host holds, with no fetch (`Branches::remote`), and
  opens each remote's `PushedRefs` once, in the private
  `Branches::pushed`.
- sluice host answers a change (`host_process/changes.rs`) on the pool
  for blocking work, behind the repository's `changing` lock, so a change
  waits for the pass in flight and the changes asked before it. It sends
  a `stderr` line every `STILL_MAKING` (10 seconds) through
  `changes::alive`. A read (`host_process/reads.rs`) never asks a remote.
- The identity a repository's remotes are reached as is made inside
  `Bound::bind` (`crates/sluice/src/profiles/mod.rs`), from the host's
  settings: the app the host names, or the cloud's where a `host.toml`
  attaches the host.

flume asks sluice host on its socket for the overview's `copies` today.
Its change that moves its acts to the head ask (unit 7 of
`flume-reads-the-copy-and-gives-its-age-in-every-read`) will ask this
change's `refresh` with a branch, for the two reads that still fetch:
the merge queue's `base_revision`, a base where sluice lands it, and the
history's `origin_branch`, a branch at `origin`. sluice host is the one
owner of the fetch (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 1). flume calls it and keeps no fetch of its own where sluice runs.

## Goals / Non-Goals

**Goals:**

- One act, the refresh, that a person, an agent and a resident each ask,
  answered through the repository's one fetcher.
- The head ask of item 7 as the refresh of a branch, for both of flume's
  reads: a branch where its policy lands it, and a branch on a remote
  that the asker names.
- An answer during a round that joins the round's fetch, rather than one
  that waits for the round.

**Non-Goals:**

- No change to the fetcher, its floor, its backoff or what one fetch
  brings.
- No new state: the answer's times are the copy's, as
  `sluice-host-gives-the-age-of-its-copy-of-each-repository` keeps them.

## Decisions

### D1. One command and one ask: `refresh`

`sluice refresh [<branch>] [--remote <name>] [--json]` sends
`{"ask": "refresh", "folder", "caller", "branch", "remote", "json"}`.
Naming a branch, its answer is the head of the branch as its remote
holds it now, the head ask of item 7. Naming none, its answer is each
remote's copy.

- Not taken: a `head` ask beside a `refresh` command. Both are one act,
  a fetch through the fetcher and a read of what it brought. Two names
  give flume and a person two ways to ask one thing.
- Not taken: `sluice fetch`. The command does not run git's fetch for
  its caller; it asks sluice host to bring the copy up, within the
  floor, which may make no call at all.

### D2. Which remote a refresh asks

- `--remote <name>`: that remote, which must be one of the repository's
  (`LocalRefs::remotes`). Otherwise the refresh is refused, naming the
  repository's remotes, exit 2, and nothing is fetched.
- A branch and no `--remote`: the remote `Branches::remote` routes the
  branch to. A branch that its policy keeps in this host's own refs is
  answered from `refs/heads/<branch>`, with `remote`, `began`, `ended`
  and `refused` `null`, and nothing is fetched. This is flume's
  `base_revision`.
- `--remote` with a branch: the branch is read at that remote whatever
  its policy says. This is flume's `origin_branch`, and answers in a
  repository whose policy routes nothing.
- No branch and no `--remote`: each of the repository's remotes, one
  after another, each through its own fetcher.

`Branches` gains `on_remote(remote) -> Result<Arc<PushedRefs>>`, the
profile `Branches::pushed` opens once, made public under a name that
says what it gives. The refresh asks with `PushedRefs::ask`, so the
fetcher joins, answers within the floor, or waits out a refusal.

### D3. The act and its answer: `crates/sluice/src/refresh.rs`

`refresh(branches, asked) -> Result<Refreshed>` asks each remote, then
reads, with no process, each remote's copy with `fetches::copies` and,
for a branch, `refs/remotes/<remote>/<branch>` with `PushedRefs::held`.
A remote that refused gives the copy as last fetched, its age and the
fetcher's words; nothing else is asked of it.

The document, under `--json`, is the refresh's whatever its exit:

```json
{"branch": "main", "remote": "origin", "revision": "4f0c2a1…", "began": "2026-12-12T10:00:00Z", "ended": "2026-12-12T10:00:02Z", "refused": null}
{"copies": [{"remote": "origin", "began": "…", "ended": "…", "refused": null}]}
```

`copies` is the overview's shape, so flume reads one shape from both.

The text reuses the overview's line of a copy (`overview::copy_line`,
made shared): `origin as fetched at <began>`, `upstream never fetched on
this host`, with ` · its last fetch was refused: <first line>`. A branch
adds its head before that line: `main on origin at <revision> · …`,
`origin has no branch bolt/gone · …`, or `main is this host's own branch,
at <revision>: nothing was fetched`.

Exits: 0 where each remote asked answered and the branch, where named,
is there; 1 where the remote answered and has no such branch; 2 for a
remote the repository lacks; 3 where a remote's refusal stands, the
remote's words on stderr, or where sluice itself failed.

- Not taken: exit 0 with `refused` set. A person's `sluice refresh &&
  git merge origin/main` would merge an old copy.
- Not taken: the error document under `--json` for a refusal. The
  decision gives the act "the copy, its age and the remote's words"
  during the wait, and flume needs the copy's revision and age to say
  why it refuses a launch.

### D4. The binding: the branches alone

sluice host opens the repository's `Branches` with the identity its
settings give the repository's remotes, the retry policy of a command
(`every-call-to-a-remote-runs-under-one-retry-policy`) and the host's
programs, and nothing of the queue: no records, no pull requests, no
store. The identity's making moves out of `Bound::bind` into a function
both call, so a round and a refresh reach a remote as one identity.

- Not taken: `Bound::open_holding`, as a change binds. It opens the
  queue's records, its pull requests and its store, which a refresh
  never reads, at the cost of each, and in a repository with no queue
  on this host it opens a queue for nothing.

### D5. sluice host answers it on a path of its own

`crates/sluice/src/host_process/refresh.rs` answers `Request::Refresh`.
`host_process::answer` sends it there after the claim and the hook's
transaction, before `no_queue::answer` and `protection::put`, so a
repository with no queue is refreshed, and no hook is put back. The
answer:

1. resolves the folder to its repository, joined by the host's map of
   folders, as a read resolves it;
2. logs one line, `sluice host: <repository>: refresh <request>`;
3. runs the act on the pool for blocking work, in the caller's folder
   and variables, with no `changing` lock, so it waits for no pass and
   no change, and a round's fetch in flight is joined;
4. sends a `stderr` line every `STILL_MAKING` through `changes::alive`
   until the act ends: `waiting: sluice host is fetching for the refresh
   (<n>s since it was asked)`;
5. answers `output`: what the command prints, its lines on standard
   error, and its exit code.

It notes nothing in the index, tells the scheduler nothing and wakes no
pass. A fetch that moves a ref is a change of the repository's refs,
which the watch of a followed repository already takes as it takes any
other (`host_process/watch.rs`).

- Not taken: answering it as a change. A change waits for the pass in
  flight, so a refresh asked during a round would wait out the round
  rather than join its fetch (item 7), and flume's launch would wait on
  a check it does not need.
- Not taken: answering it as a read. A read asks no remote
  (`a-read-of-sluice-changes-nothing`), and a read is joined by its
  request, which the fetcher already does for the fetch.

### D6. The command

`Command::Refresh` is parsed as every command is, and `asks.rs`'s
`change_request` makes it `Request::Refresh`. It is sent as a change is
sent, through `Client::host()` and `Client::output`, so it starts sluice
host where none answers and no service manager keeps one, as a command
that changes something does (host-clients). It is not among the reads
that start no host: it asks a remote.

An older sluice host that does not know `refresh` answers with an error
naming its version, and a newer command has it hand over first, as for
every ask.

### D7. The count, the guides and the skill

`refreshes_within_a_floor_make_one_fetch` joins the filter of
`crates/sluice/moon.yml`'s `count` task, which every branch's gate runs
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

The site's commands reference gains `sluice refresh` and its ask, and
names the refresh among the acts that ask a remote. Where
`guides/github.md` and the setup skill's `remote-branches.md` tell a
reader that the host's copy needs a `git fetch`, they name `sluice
refresh`. The using skill names `sluice refresh` where it shows how to
see the queue and where it says to merge the target branch in after a
conflict, which the plugin's check of its skills
(`every_command_is_named_in_the_skills`) requires.

## Risks / Trade-offs

- [A refresh's fetch moves a tracking ref while a round works] → A round
  reads the branch at its own ask and pushes leased on the revision it
  read, so a ref the refresh moves changes nothing the round pushes. The
  fetches of flume and of rounds ran side by side the same way before.
- [An agent runs `sluice refresh` in a loop] → The floor makes at most
  one call for each remote in each 10 seconds, and a refusal's wait
  holds it off longer.
- [Exit 3 is both a remote's refusal and sluice's own failure] → Under
  `--json` the document's `refused` tells them apart, and a refusal's
  words are the remote's.
- [A refresh of a repository with several remotes waits for each in
  turn] → Each is within its floor. The lines every ten seconds keep
  the client waiting; a client that wants one names `--remote`.

## Migration Plan

None: a new command and a new ask. A flume that asks `refresh` of an
older sluice host gets its error naming the version, and the hand-over
of a newer command brings the host up.
