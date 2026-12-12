# Design

## Context

See proposal.md, Why. The rule is item 16 of
`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`: "It
pushes a submitted head or a combination only when a run of it opens to
another host or a pool's job, which fetches it from the remote.
Otherwise both stay in its own clone." The person accepted it in Boom
entry 4592.

Today, on a branch whose records are on its remote (the `remote refs`
profile, routed by `Records`):

- the submit in `crates/sluice-core/src/ops.rs` calls
  `State::publish_head` for every head before it writes, and
  `RemoteRefs::publish_head` pushes `refs/sluice/heads/<oid>`;
- the lead's opening of a combination in
  `crates/sluice-core/src/step.rs` calls `State::publish_candidate`
  whenever `rules.signed`, which pushes
  `refs/sluice/combinations/<branch>/<id>`, whoever claims its runs;
- a round fetches heads and combinations where it lacks one
  (`lacks_any`, then `fetch_heads` and `fetch_candidates`), and a run's
  checkout fetches its combination's own ref where the host lacks it
  (`fetch_lacking`);
- `unpublish_head` removes only a head the last fetch found;
  `unpublish_candidate` pushes a delete whatever the remote holds.

A branch whose records are the host's own pushes neither. The sibling
change `sluice-keeps-a-branchs-records-and-signs-of-life-in-its-store-alone`,
on this bolt, moves the records and the signs of life into sluice's
store; heads and combinations stay git objects and stay refs on the
remote when pushed, so this design holds before and after it.

## Goals / Non-Goals

**Goals:**

- On a host that leads alone, with no pool, no submit and no round
  pushes a head or a combination: only the landing pushes.
- A head reaches the remote before another machine forms a combination
  of it; a combination before another machine runs it.
- A head or a combination that only one host holds stalls nothing it
  does not have to, and blames no one.

**Non-Goals:**

- When an ask fetches, and how often a waiting round asks: change
  `sluice-host-fetches-only-for-the-acts-it-names`.
- Telling a host by an event that another host took a branch holding its
  unpushed head: after the sibling change, signs of life and records
  reach a host as store events, and a later change can push on that
  event.

## Decisions

### D1. The profile knows what the remote holds, the core decides when

`RemoteRefs` answers "is this head or combination on the remote" from
its copy of the remote's refs: `refs/sluice-fetched/<remote>/heads/` and
`.../combinations/`, which the last ask filled, and which a push that
the remote took now also writes, as a leased push sets its tracking ref
today. `publish_head` and `publish_candidate` call the remote only where
the copy lacks the ref; `unpublish_head` and `unpublish_candidate` only
where it holds it. The `State` contracts in
`crates/sluice-seams/src/lib.rs` say so. The core in `sluice-core` then
calls `publish_*` exactly where the rule says another machine builds
the work, and a call made again costs nothing.

Alternative: a `State::on_remote` query the core asks before each push.
Not taken: two calls where one does, and every caller must remember to
ask; the profile already owns the copy.

### D2. A submit pushes its head only for another lead

In the submit, before the heads are published, the core reads the
branch's records: it publishes each head where `doc.lead` names another
host, or where the rules at the branch's revision do not accept this
host as a lead (the check `Sluice::accepted` in `step.rs` makes for
`keeps`). It reads the lead as written and does not measure the lease:
if this host takes the branch later, a head pushed for nothing is
removed with its submission, and a submit never writes a lead.

Alternative: push where any other host the branch accepts shows a sign
of life, so a lead that stops strands nothing while another host is
live (`a-submission-reaches-its-outcome-with-its-submitters-host-off`
as written). Not taken: item 16 says "only when a run of it opens to
another host or a pool's job ... Otherwise both stay in its own clone",
and a live host that does not lead builds nothing. The stranded case is
D4's wait, and D9 proposes the claims' new versions for the person to
accept.

### D3. A host that does not lead pushes its own heads

In `Sluice::execute`, a round of a branch this host does not keep, the
core publishes the head of each live submission whose `host` is this
host. D1 makes each publish after the first cost nothing. This is the
one path by which a head kept by a stopped lead reaches its successor:
the head's host, once it starts, runs this round before anything else
of the branch.

### D4. A lead stops its chain at a head it lacks

In the lead's forming of the chain, after the round's ask for lacking
heads, a submission whose head the host still lacks ends the chain: no
combination is formed holding it or anything behind it, nothing is
blamed, withdrawn or removed, and the combinations ahead go on to test
and land. This is the same break the forming already makes for a queue
whose move is written. `sluice status` derives the wait on read: a live
submission from another host, whose head this host's clone lacks and
which no combination holds, is shown in `crates/sluice/src/words.rs`'s
words as `waits for its head from <host>`. Nothing is written, so no
record shape changes and the sibling change's events are untouched.

Alternative: treat the submission as one that waits on its after
entries, out of the chain and holding no other
(`a-waiting-entry-holds-no-other-entry`). Not taken: it lets a later
submission land ahead of an earlier one, against
`every-entry-is-in-the-branchs-one-chain-and-lands-in-its-order`.

### D5. A combination is pushed for another machine alone

One helper in `step.rs`, used at three places, publishes a combination
under test where a run of it is open with no claim and another host may
take it: a host in `State::beats` other than this one and not a pool,
its sign of life not lapsed by `Sluice::lapsed`, whose signer
`rules.claims` trusts and `rules.may_claim` lets claim the run's system.
The three places:

1. the opening in the lead's round, which today publishes whenever
   `rules.signed`;
2. each later lead round, for a run still open, so a host that shows a
   sign of life after the opening gets the combination;
3. `launch_on_pools`, before it writes a run claimed for a pool, so the
   job's `sluice job run` fetches the combination's own ref.

A combination whose runs this host claimed at the opening is published
by none of them.

### D6. A host claims only what it holds

In `execute`'s claims, after the ask for lacking combinations, a host
other than the lead claims a run only of a combination it holds
(`Branch::holds`). This closes the race between D5's second place and
another host's claim, and keeps a claim from naming a run whose checkout
cannot be made.

### D7. A forecast leaves out a head it lacks

In `forecast_onto` and `forecast_on` in `ops.rs`, after the ask where
the forecast asks, a submission whose head the host lacks is left out of
the queue the forecast forms on, and `Forecasted` gains `left_out`: the
submission's number and its host. `sluice submit --check` prints
`left out #<id>: its head is on <host>`, and `--json` carries
`left_out`, an added field.

A forecast takes a round's combination only where the host holds it,
and forms it again otherwise: one combination forms one commit wherever
sluice forms it (`a-candidate-is-its-head-merged-onto-its-revision`), so
what it reports is the same, and a lead's combination kept in its own
clone stalls no forecast on another host. A forecast read held asks
nothing and leaves out the heads the host lacks too; `sluice submit
--check` asks a reading afresh once where its forecast left a
submission out, and forms again on that reading. No forecast fails for
work the host lacks, so `sluice_core::Unheld` names only a branch, and
the `forecast` capability's scenario of work still missing after the
reading afresh says what is left out. A forecast that reads its copy
and asks nothing, once the fetch change lands, reaches the same branch.

### D8. The fakes count what reaches the remote

`crates/sluice-fakes/src/lib.rs`'s `World` keeps which heads and
combinations are on its remote, which host holds which head, and counts
each push and each removal, so the conformance suite checks the specs'
scenarios with the fakes: one host alone pushes none, another lead gets
the head, a lead lacking a head waits, a returning host pushes once.

### D9. The claims this departs from take new versions

Two accepted claims say more than item 16 allows:

- `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@9290ad089c58`
  breaks with "An entry that sluice writes before its head is on the
  remote". Its new version: a head is on the remote before another
  machine forms a combination of it, and a combination before another
  host's claim or a pool's job can take a run of it.
- `a-submission-reaches-its-outcome-with-its-submitters-host-off@fd49d68ff242`
  breaks with "A submission that waits for the host of its submitter,
  while another accepted host is live". Its new version adds, as not
  breaking it: a submission whose host led its branch and stopped before
  a run of it opened elsewhere waits for that host.

The apply stage proposes both with `boom propose`, citing item 16 as the
cause; the person accepts or rejects them.

## Risks / Trade-offs

- [A branch shared by several hosts stalls behind a stopped lead's own
  submission until that host starts again] → D4 blames no one and says
  who holds the head; D3 pushes it at that host's first round; D9 puts
  the trade-off before the person.
- [The sibling change on this bolt may modify peer-lead's "A submission
  goes on without its submitter's host" too, since it speaks of state on
  the remote] → whichever change archives second carries the other's
  words into its MODIFIED block before it archives; this change's
  delta changes only how the head gets there.
- [A host that becomes live between a lead's rounds tries to claim a
  run whose combination is not on the remote yet] → D6: it claims
  nothing it cannot fetch, and D5's second place pushes at the lead's
  next round.
- [A combination or head an older sluice pushed stays on the remote] →
  D1: the ask's copy finds it, and removal calls the remote for it once
  nothing needs it.

## Migration Plan

No data moves. A host running this change stops pushing what no other
machine builds; refs an older sluice pushed are removed by the rounds as
before. Rolling back restores the pushes from the next submit and the
next opening.
