## Context

`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7` has
sluice host fetch a repository only when an act needs the remote's
state, in one call, within a floor, with a backoff after refusals. This
change is its first unit in sluice. It changes the calls of sluice
alone: flume's reads, the runner's fetches and crew's wake are units of
their own repositories, and the age of the copy is this repository's
next change.

## Decisions

### D1. One fetcher for each repository and remote

`profiles/fetches.rs` keeps one `Fetcher` for each repository, by its
canonical common git directory, and each remote, in the process. Every
binding of the repository, a worker's, a command's or a step's, reaches
the same one. Its `ask` makes the call where none is under way, none
began within the floor and no refusal's wait stands; otherwise it
answers with the call under way, once it ends, or with the last call.
A call that ends by a panic ends the flight all the same, as a refusal.
Its clock is tokio's, so a test that pauses tokio's clock moves the
floor and the waits.

The floor is 10 seconds and the longest wait a minute, as the decision
gives them. The host's settings set neither yet: that is the change
that brings the host's settings of the clone root and the refresh.

### D2. The one call

`PushedRefs::ask` fetches, with `--prune`:

```text
+refs/heads/*:refs/remotes/<remote>/*
+refs/sluice/state/*:refs/sluice-fetched/<remote>/state/*
+refs/sluice/hosts/*:refs/sluice-fetched/<remote>/hosts/*
+refs/sluice/heads/*:refs/sluice-fetched/<remote>/heads/*
+refs/sluice/combinations/*:refs/sluice-fetched/<remote>/combinations/*
+refs/sluice/runs/*:refs/sluice-fetched/<remote>/runs/*
```

These are the refs the tick's ask fetched, with every branch beside
them. A pruning fetch keeps `refs/remotes/<remote>/HEAD`, and a fetch
with refspecs of its own never sets it. So where the host has no
`refs/remotes/<remote>/HEAD`, the ask reads the remote's HEAD with `git
ls-remote --symref <remote> HEAD`, one time in each hour at most for
the repository, and points the ref at the branch it names, with no
process, as `git remote set-head` does. flume reads the default branch
from that ref (decision item 10).

### D3. The branch seam has an ask

`Branch::ask(branch)` asks the remote the branch is on, for an act; a
branch in the host's own refs needs none. `Branch::read` of a branch on
a remote is that ask and then its tracking ref; `Branch::held` reads the
tracking ref alone. A push whose lease the remote refused, or whose
answer was lost, still fetches the branch at once, outside the floor:
that fetch is the write's own.

### D4. The records read the copy

`RemoteRefs` reads a branch's state, the runs and the signs of life from
the refs the last call fetched, and fetches none of them. A write whose
lease the remote refused fetches the state's ref again as a part of the
write. A branch reads as stale, with the remote's words, while the
fetcher's last call stands refused. `Records::branches` lists the
branches as last fetched, with no `git ls-remote`. `State::refresh` asks
each remote that may keep records through its fetcher.
`fetch_heads` and `fetch_candidates` are asks; `fetch_candidate`, which
a job in another process makes for its one combination, stays a fetch of
that one ref.

### D5. A round asks only where it acts

`Sluice::acts` reads the branch's records as the host holds them, and
says whether the round acts: a landing is written or held, a
combination has a verdict, a combination under test has every run
ended, a submission no combination holds is queued, or, on records the
remote keeps, a run not ended is held by another host or open to a
system this host is not. A round that acts asks the branch's remote
first; a refusal fails it as a read that could not be made did. Every
round reads the branch as held from then on. A round asks for the heads
and the combinations only where it lacks one it forms or claims. A
submit asks before it reads the branch.

A round that `sluice step` asks for is a person's or an agent's act,
and asks first whatever it finds to do. A forecast, as a settle runs it
for a bolt's work, reads held and asks nothing (decision item 9).

A round that waits on another host or system asks one time in each
floor at most, until events tell sluice host of a verdict or a lapse.

### D6. No reading asks

The host process's passes and looks ask nothing. `Worker::pass` and the
look lose their ask, and the reading marks their last ask and the ask
due. The minute's backstop of a repository with nothing in play runs
from its last reading's start. A watch's opening, a wait's opening, a
command's change and a worker's binding have a reading taken as before,
and that reading reads the copy.

### D7. The count is in the gate

The count's tests are named so one filter takes them, and `cli:count`
runs them, tagged `check-static`, so every branch's gate runs them
(`a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`). This
departs from the comment of 2026-12-03 in `.moon/workspace.yml` that
`check-static` runs no test, as that claim has it.

## Risks

- A host with nothing in play learns of another host's submission to a
  shared remote home only at its next act, until events reach it.
- A copy nobody acts on gets old; the age of the copy is the next
  change's.
