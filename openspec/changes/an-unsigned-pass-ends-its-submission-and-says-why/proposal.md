# Proposal

## Why

On 2026-12-10, sluice 0.122.0 tested one combination of an atlas-kit
bolt 602 times without end. Each run passed, and each landing read the
pass again from the signed run records
(`a-landing-reads-its-verdict-again-from-the-signed-runs`), found it not
borne out, logged `unsigned` and opened a follow-up run at once. The
follow-up ran every task again, signed nothing new, and was read the same
way, until the planner withdrew the submission 13.5 hours later.

The cause is sluice's. The gate requires two tags. A landing read a tag
as borne out only when every trusted result signed for the combination
counts, whichever test of the combination signed it. Submission 7 had
tested the same combination before, and three installs that the tags'
typechecks depend on failed there. Their fails are signed, and a
signer's records are only added to. Submission 50's runs never named the
installs, which passed as dependencies and are reported only when they
fail. So no run of submission 50 could bear the tags out. The bolt's
policy at its base trusts the same signer as every bolt that landed that
day, and it is not the cause.

## What Changes

- A landing reads a tag passed again through each task that the
  combination's own runs named under it, as it reads a check by name. A
  result of a task those runs never named, from another test of the same
  combination, weighs nothing.
- A passed combination that the signed results still do not bear out
  reads failed, and its newest submission is blamed once. Each check not
  borne out is a failed check of its record with `unsigned_pass`, why no
  signed result the gate counts bears out its pass, naming the branch's
  policy at its revision and the signers it trusts. sluice opens no
  follow-up run and runs nothing again for it.
- The log's `unsigned` line names the checks it read not borne out.
- `sluice wait`, `sluice status <n>` and `sluice inbox` say `not signed:
  <checks>`, each with why, and the way on: sluice does not run the same
  combination again, and the submitter submits again once a host that
  signs as a signer the policy trusts can run it, or the policy trusts the
  signer that ran it. A row of the report carries `unsigned_pass`, and a
  pull request's row says it in its Info.

Out of scope:

- How a run records and signs its results, and which signers a policy
  trusts, are unchanged (`run-signing`).
- A replay no counted pass proves, read while its run's report is read,
  is still followed up with no replay
  (`a-replay-counts-only-through-a-trusted-pass-for-its-key`); only the
  landing's reading changes.
- The notice handed to the blamed submission's session and the drive
  store's events carry the failed checks' names as they do today; no file
  of `schema/` changes. No later change waits on this one.

The claims: `a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`,
proposed with this change, and a new version of
`a-landing-reads-its-verdict-again-from-the-signed-runs` that says how a
check and a tag pass the landing's reading, which names it as its cause.

## Capabilities

### Modified Capabilities

- `run-life`: a passed run with no signed result behind it stands, and
  its combination reads failed with nothing run again.
- `run-signing`: a landing reads a tag through the tasks its own runs
  named, and blames the combination it reads not borne out.
- `verdict-report`: the report says why a check's pass is not signed.

## Impact

- `crates/sluice-core/src/step.rs`: `unsigned_checks` reads a tag
  through its runs' tasks and says why for each check; `choose_landing`
  reads the combination failed in place of a follow-up, and the round
  arranges the chain again.
- `crates/sluice-core/src/records.rs`: `FailedTask.unsigned_pass` and
  the `unsigned` line's `checks`; `crates/sluice-seams/src/lib.rs` and
  `crates/sluice-core/src/verdict_view.rs`: `Row.unsigned_pass`.
- `crates/sluice/src/lib.rs` and `crates/sluice/src/words.rs`: what a
  wait says and its way on; `crates/sluice/src/profiles/github/render.rs`:
  a pull request's row.
- `crates/sluice-fakes/src/lib.rs`: a task no tag carries.
- `site/src/content/docs/reference/state.md`: `unsigned_pass`.
