# A run ends with one push, and its landing names the result

## Why

A release takes what a check built, and it has to find it by the landing
commit alone, on whatever machine the run ran. Today a run on a computer
pushes nothing, a GitHub sign job pushes before it signs, and no landing
commit says which signed result it rests on. The accepted claims
`a-run-takes-the-same-steps-on-every-machine@3b672e481dce`,
`a-run-ends-with-the-push-of-its-cache-entries@76a42a521111` and
`a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`
say how each run ends and what each landing names.

## What Changes

- Each run ends with the same steps on every machine: the checks, the
  signing, one push of the files and then the signed result, and the
  record. A computer takes the steps in `sluice host`. A GitHub sign job
  takes them with `sluice job sign` and then `sluice job bundle`, which
  pushes.
- **BREAKING** `sluice job sign` pushes nothing. `sluice job bundle` takes
  the folder of the files with `--files`, and fails where the run made
  files, the policy names a push, and no folder is given.
- **BREAKING** The signed statement has no `pushed`. sluice's record of the
  run says whether the run pushed.
- A failed push is a run with no outcome, `push failed`, with the command's
  words. It counts toward the runs in a row.
- Each landing commit has the trailer `Sluice-Signed-Result`: one for each
  required check that makes files, on each system; or `none`; or
  `later-entry`.
- A trailer of a check is copied from the revision that the work lands on
  only where the landing host reads that the change cannot alter the check.
  Else the check runs. Where that revision has none, the check runs, and work that would land beside the queue takes the queue.
- On a branch whose policy names a push, a pass of a check that makes files
  answers a later combination only where its run pushed, and only for 7
  days after its signature.
- `sluice check <commit> --check <name> --again` runs a passed check once
  more, with no saved answer. Its pass takes the place of a copied trailer.
- A pool whose workflow runs from a commit that names no push gets no
  further run of a check that makes files, and the submission says why.
- A submission to a branch that names no push, where the default branch
  names one, is taken with a warning.
- The store's version 8 gains `RunFinished.files_pushed`,
  `CheckRequested.run_again` and the reason `push_failed` of `RunLost`.

## Capabilities

### New Capabilities

- `landing-signed-results`: what a landing commit says of the signed
  results that it rests on, which result each trailer names, and when a
  missing trailer runs a check.

### Modified Capabilities

- `cache-push`: the push follows the signing, once, on each machine; a
  failed push, the record of the push, and a pool with no push.
- `run-signing`: a statement says nothing of the push; a signed result has
  one stored form.
- `pool-hand-over`: the sign job signs, then pushes, then hands over.
- `actions-pool`: the policy of the workflow's own commit says which key a
  pushed file belongs to.
- `landing-proof`: a pass of a check that makes files counts only where its
  run pushed, and for 7 days.
- `landing-beside`: work takes the queue where a trailer is missing.
- `run-life`: a check whose trailer is missing runs though the combination
  cannot change it.
- `asked-checks`: `--again`.
- `moon-runner`: which checks make files, and where a run keeps them.
- `settings-check`: the warning of a branch that names no push.
- `drive-store`: the three additions to version 8.

## Impact

- `crates/sluice-core`: the reading of results, the landing, the asks, the
  runs' ends, and what writes and reads the store's events.
- `crates/sluice`: `sluice host`'s end of a run, `sluice job`, the signing,
  the moon profile, the GitHub pool, `sluice check`.
- `crates/sluice-seams`, `crates/sluice-fakes`, `crates/sluice-events`.
- `devenv.yaml`'s pin of boomdrivedev/schemas.
- `docs/pool-hand-over.md`, the site's pages on pools, configuration,
  commands, state and the upgrade, and the plugin's two skills.
- Every computer of a repository moves to this sluice at once: a release
  refuses a landing with no trailer after one that has them.

## Out of scope

- sluice's action, which passes `--files` and the registry's credential to
  `sluice job bundle`. It waits for a release of sluice that holds this
  change: `sluices-action-hands-a-runs-files-to-the-sign-job-that-pushes-them`.
- A CodeBuild pool. Its own design says by which identity it pushes and
  which commit's policy counts
  (`a-codebuild-pool-runs-with-nothing-of-github@c6d3d5652760`). The steps
  here are those of every pool.
- What a registry keeps and what a release reads, which are timber's.
- The three additions to the schema, which are made and published in the
  repository that defines it. This change takes them by the pin.
- A `[cache] push` in this repository's own policy.
