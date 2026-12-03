## Why

A check blamed under a key the combination's tree does not bear out
reads `Failed` on a pull request's report, with nothing to say why. The
submission's record keeps the check profile's words for why, under
`unsigned` (C.6, 20; design D5 of the change
`a-signed-run-without-a-sandbox-proves-its-passes`), and `sluice wait`
says them under its failed line. The report a pull request shows is
drawn from the submission's report alone (ADR 0044), and that report's
row carried no such words, so the pull request's row and its check could
not say them.

## What Changes

- A row of a submission's report carries, for a check failed under a
  key the combination's tree does not bear out, the check profile's
  words for why, read from the submission's record. `sluice status
  --json` shows them on the row as `unsigned`.
- The pull request's report says them in the row's Info, and the row's
  own check `sluice / <check>` says them in its title:
  `the combination's tree does not bear its key out: <why>`, the words
  `sluice wait` says after the check's name.

Out of scope: how the check profile words why, and which keys a tree
bears out, which the pass-proof spec holds; no later change waits on
this one.

## Capabilities

### Modified Capabilities

- `verdict-report`: a check failed under a key the tree does not bear
  out is listed failed, with why.
- `pull-request-status`: a check's row says why the tree does not bear
  a failed check's key out.

## Impact

- `crates/sluice-seams/src/lib.rs`: `Row.unsigned`.
- `crates/sluice-core/src/verdict_view.rs`: the row reads it from the
  submission's failed check.
- `crates/sluice/src/profiles/github/render.rs`: the row's Info and its
  check's title say it.
- `crates/sluice/src/words.rs`: `key_not_borne_out`, the words the row
  and `sluice wait` share.
- `site/src/content/docs/guides/pull-requests.md`: what a row says.
