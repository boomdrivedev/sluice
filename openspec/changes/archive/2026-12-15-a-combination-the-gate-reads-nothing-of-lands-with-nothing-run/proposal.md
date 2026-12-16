## Why

On chuck-herdr-alpha under sluice 0.133.0, submission 468 of
WilldanGroup/switchboard-kit's
`bolt/a-release-asks-aws-only-what-needs-nothing-made` failed with every
tag of its gate read unsigned: `no result of it on this combination is
signed by a signer bolt/…'s policy at efec30f trusts (sessions)`. No check
failed, and the host signs as `sessions`, the signer the policy trusts.

## The cause

Neither a read of the remote nor a pass from an agent's shell. Submission
468's head, f0d93c1, is a merge of the bolt and submission 466's head,
the same merge 466 landed: its tree is the tree of efec30f, the revision
466 landed as. 468 was submitted while 466's candidate was under test, so
it was formed on that candidate, and its run started once 466 had landed.
A run of a gate on a revision a verdict covers starts only the checks its
candidate affects, read against that revision
(`a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`). Its
combination, 9907b54, changes nothing from efec30f, so the run started
none, `testing … · 0 tasks to run, 0 replayed`, and passed with nothing
run, as the moon runner passes a run that affects no required check.

A run that runs nothing signs nothing. The landing then read the pass
again from the signed run records
(`a-landing-reads-its-verdict-again-from-the-signed-runs@cdb88f15118b`).
It reads a tag through each task the combination's own runs named, and
holds that there is one task at least. These runs named none, so every
tag read unsigned, the entry was blamed, and sluice ran nothing of it
again (`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why@243197fb1de2`).
Nothing a host or a policy could change would sign a result for a run
that runs nothing. Any change that reaches the chain and then changes
nothing the gate reads, once the entries ahead of it land, meets it: the
same work landed by another entry first, or that work with a file no
check reads.

Work that no required check reads, submitted alone, lands beside the
chain on the lead's own affected reading, with nothing run
(`work-no-required-check-reads-lands-beside-the-chain@c4cefd406af2`). A
candidate in the chain that turns out the same had no such way.

## What Changes

- **A pass with nothing run stands where the gate reads nothing of the
  change.** Where a combination's runs named no task, the landing asks
  the check's affected reading, as a landing beside asks it, of the
  change from the branch's revision, which a verdict covers, to the
  combination. Where it reads none of the required checks, each tag
  passes the landing's reading with nothing run, and the entry lands.
  Where it reads one, where the candidate was tested on another
  revision, where no verdict covers the revision, or where the reading
  fails, the pass stays unsigned as before. A run written ended passed
  naming no task, of work the gate reads, still lands nothing.
- **The reading is asked only then**, once for a candidate, and never of
  a candidate whose runs named a task.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-signing`: a landing passes a tag whose runs named no task where
  the gate's affected reading names no check of the change.

## Out of scope

- **A pool's run that runs nothing.** A pool's job ends its run under its
  claim with the outcomes it signed. A tag given with nothing signed has
  no outcome there, and its follow-up runs it again. That is another
  path, not this landing's.
- **The way on of an unsigned pass.** Its words are unchanged.
- **A store's schema.** Nothing is written that was not written before.

## Impact

- `crates/sluice-core/src/step.rs`: `choose_landing` asks
  `Sluice::reads_nothing` of a candidate whose runs named no task, and
  `unsigned_checks` passes a tag of such runs where it reads nothing.
- `crates/sluice-conformance/tests/unsigned_pass.rs`: the incident's
  case, the same with a file no check reads, a forged empty pass, and a
  reading that fails.
- `site/src/content/docs/reference/state.md`: a pass with nothing run.
