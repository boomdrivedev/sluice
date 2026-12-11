# Design

## Context

A change reaches sluice host on its socket: a submit, an amend, a
withdrawal and the others that `changes::is_change` names. sluice host
logs the ask, takes the repository's change lock, which waits out the
pass in flight and the changes asked before it, makes the change and
sends one answer. A submit to a branch whose records are on a remote
pushes the submitted head and writes the records there under that lock.

Two clients read a submit's answer, and they wait differently.
`sluice submit` waits for its answer with no bound. flume's sluice
profile (`crates/flume/src/profiles/merge_queue/sluice/ask.rs`) waits 60
seconds at most for each line, and passes over `stdout` and `stderr`
lines until `submitted`. flume's statement of the ask already says that
sluice host answers `stdout` and `stderr` lines while it runs. A session's
command, `sluice exec`, `sluice preview` and the others, is answered
that way: its lines as they come, then `output`.

On deneb on 2026-12-10, the host's log shows three submits to
boomdrive-cloud between 21:22:10Z and 21:22:25Z, and broken pipes at
21:23:44Z and 21:23:50Z. The third submit was answered about 80 seconds
after its ask, 20 seconds after flume gave up.

## Decisions

### 1. A slow change is answered with lines while it works, not with an early acknowledgment

sluice host sends a `stderr` line every ten seconds until it answers a
change.

An early acknowledgment with the submission's number cannot come before
the slow work. The number comes from the write of the records. Before
that write, the change waits for the pass in flight and the changes
asked before it, reads the place, asks the runner, and pushes the head.
An acknowledgment with no number would still leave the number or the
refusal to a later line. So the client would still wait for that line
with the same bound, and the fault would stay.

Lines while the change works fit the protocol as both clients read it.
flume passes over `stderr` lines before `submitted`, so flume waits while
sluice host works, and flume changes nothing. A session's command is
answered the same way. `sluice submit` learns to read the lines, and says
each on its standard error.

Proposed to Boom as the decision
`a-slow-change-is-answered-with-lines-while-it-works`.

### 2. One line every ten seconds, in words that say where the change stands

The interval is ten seconds, a sixth of flume's 60-second bound, so a
loaded host that delays a line by a few seconds still meets the bound.
The first line comes ten seconds after the ask, so a change made within
ten seconds sends its answer alone, and a submit's output is unchanged
for it. A line is one of two:

- `waiting: sluice host makes the submit once the pass in flight and the
  changes asked before it on this repository end (10s since it was
  asked)`, while the change waits for the lock;
- `waiting: sluice host is making the submit (20s since it was asked)`,
  once the change holds it.

Each change is named in its own word: submit, amend, withdrawal,
confirmation, release, branch change, protection, listing of previews,
forge check, init or pool check.

The one owner of the bound is sluice host's protocol: sluice host sends
a line at least every ten seconds while it makes a change, and a client
bounds its wait for each line, never for the whole answer. flume's
60 seconds for each line stands as it is. Proposed to Boom as the
invariant
`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`.

### 3. A client that leaves stops no change

Once a line cannot reach its client, sluice host sends nothing more on
that connection, and still makes the change to its end. The connection's
error says the change was made and its answer did not reach its client,
and the host's log holds it. A Ctrl-C of `sluice submit` stopped no
change before this change, and stops none now.

### 4. A submit at its live entry's head gives that entry back

The second delivery of one submit changes nothing (the cloud's
`a-second-delivery-changes-nothing` holds the same for its runners). A
submit reads the branch's entries before it pushes the head. Where an
entry of the same submitter, its worktree, agent, path, host and session
alike, is at the head the submit sends, with the same after-entries,
priority, drive and subject, and is queued, waiting, testing, passed,
landing or refused, the submit writes nothing and answers with that
entry. It names the entry's number and what is queued ahead of it,
as the first answer did, and `already_submitted`.

The whole submitter is matched, not the worktree alone. A submission by
a branch's name and one from a worktree on that branch name the same
work, and each withdraws the other's entry
(`a-new-submission-from-a-place-withdraws-its-earlier-entry`). A submit
from another session at the same head makes its own submission, so the
outcome goes to that session (`a-notice-goes-to-the-submitting-session-alone`).

A blamed or conflicting entry at the same head is not given back: a
submit of the same head after a blame is a new submission, tested again,
as `wt submit`'s "Blamed, the same head submitted again" has it, and as a
host that was slow needs. A withdrawn or landed entry is not given back
either. The rule `a-new-submission-from-a-place-withdraws-its-earlier-entry`
holds unchanged: a submit given back makes no new submission, so it
withdraws nothing.

A branch with pull requests answers a submit at the same head with its
open request already (`pull-request-submit`, "Submitted again at the same
head"). This decision makes a branch with no pull requests answer the
same way.

Only the same ask is given back: its after-entries, priority, drive and
subject are the entry's too. A submit at the same head that names other
ones is another ask, a new submission that withdraws the entry, as it
was before this change, so a caller's new subject or priority is never
dropped.

For several worktrees as one act, the act is given back only where each
head's live entry is of one act that holds those entries alone.
Otherwise the act is submitted as before.

Proposed to Boom as the invariant
`a-submit-at-its-live-entrys-head-gives-that-entry-back`.

### 5. A submit whose answer is not read says its submission is unknown

Where `sluice submit` sent its ask, and the connection ends before its
answer, the submission may have been made. The command says the
submission's state is unknown, names `sluice status <branch>` as the read
that settles it, and exits `3`, never `2`. Under `--json`, the error
document's `next` holds `sluice status <branch>`. A submit that could not
reach a host process, and `sluice submit --status`, say as before that
sluice's host process did not answer.

Proposed to Boom as the invariant
`a-submit-whose-answer-is-not-read-says-its-submission-is-unknown`.

## Across the tools

flume and sluice wait for sluice host's answer in two ways: flume bounds
each line at 60 seconds, and `sluice submit` sets no bound. This change
makes sluice host's protocol the one owner of the wait: sluice host sends
a line every ten seconds, and a client bounds each line. flume needs no
change for it, since its client already reads lines that way. flume's
words for a submit whose answer it could not read are flume's to change.
flume's `721e7662` reads the base again after a refusal at submit, and
the submission given back at its head makes a submit that flume asks
again safe as well.

## Risks

- A `sluice submit` older than this change, which uses a newer host
  process, fails on a line before its answer. sluice has had no public
  release (`never-break-an-existing-client`), and a newer command has an
  older host process hand over.
- A submit taking longer than ten seconds now prints lines on standard
  error. A test that compares a slow submit's standard error exactly
  meets them. The suite's submits are made within ten seconds.
