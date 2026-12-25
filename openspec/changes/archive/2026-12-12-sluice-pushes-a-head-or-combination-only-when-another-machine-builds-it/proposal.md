## Why

On a branch whose records are on its remote, sluice host pushes every
submitted head to `refs/sluice/heads/<oid>` before the submission is
written, and every combination it opens to `refs/sluice/combinations/`,
whatever host runs it. On 2026-12-12 ops watched deneb push them on a
drive no other host shares, one ref at a time, for work only deneb ever
built. The decision
`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 16, has sluice host keep a submitted head and a combination in its
own clone, and push one only when a run of it opens to another host or a
pool's job, which fetches it from the remote; a landing still pushes the
branch it lands. Since one combination forms one commit wherever sluice
forms it (`a-candidate-is-its-head-merged-onto-its-revision@b7bb2f8deca6`),
what a host or a job fetches is the commit the lead tested and lands.

## What Changes

- **A submit keeps its head.** The head stays in the submitting host's
  clone. It is pushed before the submission is written only where
  another host leads the branch, or where this host may not lead it, so
  another machine forms its combinations.
- **A host hands its heads to another lead.** A host that does not lead
  a branch pushes the head of each live submission it made there that
  the remote does not hold, at its round of the branch.
- **A lead waits for a head it cannot fetch.** A lead that lacks a
  submission's head after its ask forms no combination holding it,
  blames and removes nothing for it, and `sluice status` says the
  submission waits for its head, naming the host that holds it.
- **A combination is pushed only for another machine.** The lead keeps a
  combination in its clone, and pushes it only before a run of it is
  open to a claim of another live host that may take it, or is claimed
  for a pool. A combination whose runs the lead claims itself is not
  pushed. Another host claims no run of a combination it cannot fetch.
- **A forecast leaves out what it cannot read.** A forecast that lacks
  another host's head leaves that submission out and names it, with the
  host that holds its head.
- **Removal calls the remote only for what is there.** A head or a
  combination leaves the remote once nothing needs it, and only one this
  host pushed or last fetched costs a call to the remote.
- **BREAKING** for a branch shared by several hosts: a submission whose
  host led its branch and stopped before a run of it opened elsewhere
  waits for that host, where today another host would go on with it.

## Capabilities

### New Capabilities

- `remote-heads-and-combinations`: when sluice host pushes a submitted
  head or a combination to the branch's remote, what a lead or a
  forecast does with a head it cannot fetch, and when either leaves the
  remote.

### Modified Capabilities

- `remote-records`: the requirement that every submitted head and every
  open combination is on the remote leaves this capability for
  `remote-heads-and-combinations`, with the new rule.
- `peer-lead`: a submission goes on without its submitter's host only
  where its head is on the remote, or the next lead holds it.
- `forecast`: a forecast leaves out a submission whose head the host
  lacks, where it said a read it could not make, and forms again a
  round's combination the host lacks.

## Out of scope

- A branch's records, its queue's home and each host's sign of life as
  events in sluice's store, with no ref on the remote: the sibling change
  `sluice-keeps-a-branchs-records-and-signs-of-life-in-its-store-alone`,
  on this bolt.
- What an ask fetches, and a round that waits asking once a minute:
  change `sluice-host-fetches-only-for-the-acts-it-names`.
- An event that tells a host another host leads a branch that holds its
  unpushed head, so it pushes before its next round: waits on the
  sibling change above, whose signs of life and records reach a host as
  events.
- A signed run record that a pool's sign job writes, and a failed
  combination's output under `refs/sluice/logs/`: unchanged, on the
  remote.
- The landing's push of the branch: unchanged.

## Impact

- `crates/sluice-core/src/ops.rs`: the submit pushes a head only where
  another host leads or this host may not; the forecast leaves out a
  submission whose head it lacks, and forms again a combination it
  lacks.
- `crates/sluice/src/lib.rs`: `sluice status` says a submission waits for
  its head; `sluice submit --check` names what it left out, and asks a
  reading afresh once where it left one out.
- `crates/sluice-core/src/step.rs`: a round on a branch another host
  leads pushes this host's unpushed heads; the lead's round stops its
  chain at a submission whose head it lacks; the opening, a reopened
  run and a pool's claim push the combination only for another machine;
  a host claims only a run whose combination it holds.
- `crates/sluice-seams/src/lib.rs`: the `State` methods' contracts.
- `crates/sluice/src/profiles/remote_refs.rs`: a push and a removal of a
  head or a combination note what the remote holds, and a removal of
  what it does not hold calls nothing.
- `crates/sluice-fakes/src/lib.rs`: the fake remote counts the heads and
  combinations pushed and removed.
- `site/src/content/docs/reference/state.md`: when a head and a
  combination are on the remote.
- Boom: new versions of
  `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`
  and `a-submission-reaches-its-outcome-with-its-submitters-host-off`.
