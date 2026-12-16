# Proposal

## Why

A flaky test that a gate requires holds every merge of its paths, and a
one-off fix inside a change that does not touch it hides the cause.
`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`
makes the gate quarantine such a test through the one gate shape, and
`a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`
says what a quarantine changes: the test keeps running and reporting,
its failure fails no required check, and when the gate cannot read the
list each failure counts. sluice reads no test inside a task today, so
neither claim holds.

## What Changes

- sluice reads the JUnit report of each task a run ran, where the task
  declares one among its moon outputs: the tests that failed, the tests
  the runner marked flaky (failed, then passed on a retry), and those
  that passed. A run records each failed and flaky test with the task's
  result, signed as the result is.
- The list of quarantined tests is the repository's, kept in sluice's
  store of the drive that registers the repository. Version 6 of the
  store's schema holds a test found flaky, a test quarantined, a
  quarantined test's result in a run, and a test released.
- A `[quarantine]` table in `.config/sluice.toml` spells the list's gate
  with the one gate shape: `policy`, `auto` or `manual`, `approvers`,
  and `passes_to_release`, the number of runs in a row on the default
  branch that a quarantined test passes before its entry closes. The
  default branch's revision gives it. Under `auto` a flaky test is
  quarantined at once; under `manual`, once an approval the gate counts
  names the entry.
- A branch whose policy has a `[quarantine]` table reads the list in its
  verdicts: a failed result whose report names only quarantined tests
  among its failures fails no required check, and the result keeps its
  fail. Where the list cannot be read, each failure counts and the
  verdict says why.
- A quarantined test keeps running in every run of its task. sluice
  records its result in each run, and closes its entry once it passes
  `passes_to_release` runs of the default branch in a row.
- `sluice status`, `sluice wait` and a submission's report show the
  quarantined failures a check passed over, the list's entries, and the
  entries that wait for an approval.
- `a-runners-own-figures-are-shown-and-never-read` gets a new version
  that names the test report the quarantine reads, and the design's
  decisions go to Boom as claims.

## Capabilities

### New Capabilities

- `test-quarantine`: a task's test report, the repository's list of
  quarantined tests and its gate, how a branch's verdict reads the list,
  and a quarantined test's results and release.

### Modified Capabilities

- `drive-store`: version 6 of the store's schema, and the store's row of
  each test on the list.
- `verdict-report`: a check that passed over quarantined failures is
  reported with them, and a verdict that could not read the list says
  so.

## Impact

- `crates/sluice-core`: the policy's `[quarantine]` table, the verdict,
  the round's recording of tests, its promotion and its release, and the
  session's verdict.
- `crates/sluice-seams`: a test report on a task's result, and a trait
  through which the core reads and writes the list.
- `crates/sluice`: the moon profile's reading of each task's report, the
  host's binding of the list, and the words of status, wait and report.
- `crates/sluice-store`, `schema/v6/`: the new version and its table.
- `crates/sluice-fakes`, `crates/sluice-conformance`: a fake list and
  the conformance scenarios.
- `site/` and `plugins/sluice/`: the table, the report a task declares,
  and the words.

## Out of scope

- Naming 6 in `SPOKEN`. A tool offers only the versions that
  boomdrive-cloud's pin on main marks spoken
  (`each-tool-offers-only-schema-versions-the-cloud-speaks`), so until
  that mark every commit of a version 6 event is refused, no host
  quarantines a test, and each failure counts. A later sluice change
  names 6 once the cloud's pin marks it, as
  `every-host-records-each-worktrees-claim` did for 5.
- Each risk tier's quarantine gate. sluice reads no risk tier yet, so a
  repository states one gate for its list. The tier's gate comes with
  the change that reads tiers
  (`each-gate-requires-the-layers-that-the-changes-risk-tier-asks-for`).
- Planning the fix of a quarantined test, which is planning's
  (`planning-plans-each-repository-from-what-does-not-hold-there`), and
  the card on the rail, which is the rail's.
- A reader of Rollway's approvals. The host reads none yet, so under
  `manual` each entry waits and `sluice status` says why, as a manual
  branch's submissions do.
- A report under the `command` runner, which runs one command and
  declares no output.
