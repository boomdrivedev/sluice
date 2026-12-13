## Context

This change is the second unit of
`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1` in
sluice. The first, archived as
`2026-12-11-sluice-host-fetches-a-repository-only-when-an-act-asks`,
gave each repository and remote one `Fetcher`
(`crates/sluice/src/profiles/fetches.rs`). A round asks through
`Branch::ask`, and every other read reads the copy. It chose when a
round asks with `Sluice::acts` (`crates/sluice-core/src/step.rs`).
`Sluice::acts` predicts, at the round's start and from the copy, whether
the round acts. The prediction drifts from what `Sluice::decide` then
does. It counts a passed combination behind one under test as an act,
and so is a combination under a hold, a verdict of this host's own run
and a held landing. Such a round asks in each floor while it only
waits.

These parts of the code do the rest of what the proposal names:

- `Sluice::keeps_held` fails a round with the refusal that stands,
  before `alive_on` and before `decide` writes `kept`.
- `Fetcher::ask` measures the wait after a refusal from `Last::began`.
- `index::in_play`, the look, calls `pass::push_held`, which runs a
  round of each branch with a held landing. `Sluice::perform_landing`
  pushes a held landing at every round that reaches it. Only
  `pass.rs`'s `kept.held` paces it, and only for a branch that has
  nothing else in play.
- `Tasks::read` and a follower's opening set `reading_due`. Where a
  worker holds the repository, `Scheduler::start_next` makes that
  reading a pass.

## Goals / Non-Goals

**Goals:**

- A round asks at the two points where it acts. These are the write of
  a combination that the records lack or of a landing, and the push of
  a landing. It also asks for its waits on another host or system, at
  their own pace. It makes no other ask.
- A refusal stops a round's acts alone.
- A look and every reading made for a read run no round.

**Non-Goals:**

- Events that end a wait sooner. That is change
  `sluice-host-learns-what-a-round-waits-on-from-events`, and the
  minute's ask here stands until then.
- The hold across a remote host, the bound of 4 fetches and the record
  that resumes the floor and the wait after a restart. Change
  `sluice-host-bounds-its-fetches-across-the-whole-host` brought them to
  the bolt, and this change builds on them: D4 measures the hold, as
  the wait, from the refused call's end, and D2's minute resumes from
  that record.
- The count that drives the real pass under the whole load, and the
  fence. Those are the `sluices-count-runs-the-real-pass-…` and
  `sluices-gate-fences-its-git-remote-calls` chores. This change adds
  its tests to the count's filter. Where both change one filter, the
  later one to land keeps both sets of names.

## Decisions

### D1. A round asks where it writes an act, and decides again where the ask moved what it read

`Sluice::acts` goes. `Sluice::decide` runs on the copy as it does now,
and it takes whether the round has asked. Before its last write it
compares the line it will write with the line it read. Where the new
line holds a combination whose revision the read line lacks, or a
landing that the read line lacks, the round has not yet asked, and so
`decide` asks with `Branch::ask`. Such a landing is one through the
chain or one beside it (`choose_beside`). After an answered ask it
reads the branch's held revision and the records' version again. Where
either differs from what it decided on, it writes nothing and returns
`Decided::Again`. `step_held` then runs `decide` once more, as having
asked, so the second run's own ask joins the first within the floor.
Where neither differs, it writes the decision it made, since that
decision was made on what the remote holds.

The push of a landing keeps its own ask in `Sluice::land`. After a
landing that `decide` wrote, that ask joins the decision's ask within
the floor, so one landing makes one call.

`sluice step`'s round (`asked_round`) and a submit still ask first.
`decide` is then marked as having asked, and asks no more.

The fetch of a head or a combination that the host lacks
(`lacks_any` → `fetch_heads` / `fetch_candidates`) stays where it is.
It is the same one call, and only work that another host submitted or
formed lacks one, so it asks once for each such work.

*Alternatives.* A sharper `acts` that reads the chain, the window, the
holds and the verdicts as `decide` does. It would copy `decide`'s
logic, and the reviewers found that the copy drifts. The other
alternative was to ask only at the push. A landing decided on a stale
copy would then fail at the push as "found elsewhere" and blame no one,
where an ask before its write forms it again on the revision found.

### D2. The waits on another host or system ask at their own pace

At the round's start, from the records as the host holds them,
`Sluice::waits_on(branch)` gives the round's wait on the remote, if it
has one:

- **A verdict.** A run under test that is not done, and that another
  host holds, a pool's job, or a run open only to systems this host does
  not run (`runs_system`). The round asks with
  `Branch::ask_older(branch, MINUTE)`. That ask calls the remote only
  where the last answered call of the branch's remote began a minute or
  more ago. Otherwise it answers with nothing done. A refusal's wait
  still holds inside it.
- **A claim.** A run that another host holds, whose holder's sign of
  life this host first read a bound or more ago (`Sluice::lapsed` on the
  copy). The round asks with `Branch::ask`. Where the ask answered,
  `poll` lapses on the beats that the ask brought, so a newer beat
  starts the bound again and the claim does not lapse. Where the ask was
  refused, the round marks that it may lapse nothing. `poll`'s lapse of
  another host's claim reads that mark, and the round goes on as a
  round that does not act.

A pool's claim lapses by its pool's own read, as now, so it asks only
as a verdict does. `MINUTE` is 60 seconds, and stands beside
`fetches::FLOOR`.

The fetcher keeps when its last answered call began, `Calls::answered`.
A fetcher made afresh, as after a restart, reads it from the age of the
copy the host keeps, `began` in `<common>/sluice-fetched/<remote>.json`,
so a restart within the minute makes no call for a round that waits.
That time is kept to the second, so a restart may bring the minute's
call up to a second sooner. `ask_older` takes the remote host's hold as
`ask` does, where it makes a call.

- Not taken: a field of its own in the record, to the millisecond. The
  copy's `began` already is when the last answered call began, and a
  second matters nothing to a minute.

`Branch::ask_older` is a new seam method. Its default answers as `ask`
does. The router sends it to the branch's remote's fetcher as
`Fetcher::ask_older(age, call)`. The fetcher keeps `answered`, the tokio
`Instant` at which its last answered call began. The fakes keep the
last ask's time on their clock, and count a call only where the ask
makes one.

### D3. A refusal stops acts alone

`keeps_held` no longer fails the round where `State::stale` gives a
refusal. A round that does not act reads its copy, shows its sign of
life (`alive_on`), and writes what `decide` writes, `kept` among it
where it is due. A refusal reaches a round only through an ask. Within
the wait, the fetcher answers an ask with the refusal that stands.
Where D1's ask is refused, `decide` writes the line it read, with only
`keep_lead` applied, where that changes `kept`, and then returns the
refusal. The round fails saying the read failed, as now. `Sluice::keeps`,
which intake asks, still refuses while a refusal stands, because intake
is an act whose own ask meets the refusal.

### D4. The wait after a refusal counts from its end

`Last` gains `ended: Instant`, which `Flight::drop` sets. In
`Fetcher::ask`, the floor of an answered call still counts from
`began`. The wait after a refused call counts from `ended`. A fetcher
made afresh reads `ended` from the record's `last_fetch.ended`, as it
reads `began` from `last_fetch.began`. A refusal of the sign-in or the
rate holds the remote host until the refused repository's wait ends, so
the hold too ends one wait after the refused call's end, or at the end
of the wait the remote named, where that is later.

### D5. A round paces its held landing, and a look pushes none

`perform_landing` pushes a refused landing, with `land`'s ask, only
where a minute has passed since this host last pushed it. Each such
push notes its time through two new methods of the records seam:
`State::held_pushed(branch)` and `State::note_held_pushed(branch, at)`.
The time is kept in the host's own state, beside what it observed of
the branch: `sluice-remote/<remote>/held/<branch>.json` for records on
a remote, and the branch's own folder for records in the host's files.
It is not kept in the records, because a refusal in the same words
writes nothing (`rounds-alone-push-a-held-landing-once-a-minute-at-most`).
The fakes keep it in memory. So a branch whose held landing has
submissions waiting behind it, which a pass rounds at every tick,
pushes it once a minute at most. `pass.rs`'s `kept.held` still keeps a
branch with nothing else in play from a round at every pass.

`index::in_play` no longer calls `push_held`, and `push_held` goes.
Where a look finds `held` and no worker holds the repository, the
scheduler binds the worker at the minute's backstop, as for work in
play, and the worker's pass rounds the branch.

### D6. A read's reading is a look

`Job::Read` and `Job::Follow` mark a look due, not a reading that a
worker turns into a pass. Where a pass is in flight that began after the
last change a command told of, the read joins it, as now. Otherwise the
look lane runs a look, which `look_beside` already runs beside the
worker's lane. The worker's passes at its tick and at a command's
change (`Job::Wake`) are unchanged. Where passes are taken only when
asked (`asked_only`), the reading stays a pass, because the suite drives
its rounds through it. `reads::wait`'s step and its end take their
reading through `Tasks::read`, so they read by a look.

## Risks / Trade-offs

- [A round that decides on a stale copy forms a merge that it then
  throws away] → only where the ask moved what it read. The merge's
  objects are garbage that git's own collection takes. D1's second
  `decide` forms on the revision that the ask brought.
- [A round that waits on another host's verdict sees its report up to a
  minute late] → the decision's own trade-off, ended by events in their
  later change.
- [A round that does not act, during a refusal, may write a claim or a
  report leased on a stale version] → the lease refuses it, and the
  write fetches its ref again as its own (remote-records: "The branch's
  state is one ref written only from the version read").
- [A worker bound only for a held landing] → it binds at the minute's
  backstop and lets go once nothing is in play, as now.

## Migration Plan

There is nothing to migrate. A held landing's last push, where no
record of it is kept, reads as long ago, so the first round after the
upgrade pushes it.
