# Proposal

## Why

A landing commit names its submission, who submitted it, the combination
that was tested and the result, and not the revision whose gate judged
it. A reader of the history cannot work that revision out: in a push
that lands several submissions, each commit's first parent is the commit
before it, and the branch's records, which do name the revision, are
outlived by the commit. The accepted claim
`a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict@c52b8da997cc`
says the commit names it. timber publishes each landing under the
declarations at that revision
(`the-policy-is-read-from-a-landed-revision@8d7c35e05ae1`), and its
landing seam already reads the trailer (timber, `084353bd9`).

## What Changes

- Every landing commit sluice writes, through the queue or beside it,
  carries one more trailer, `Sluice-Judged-At: <revision>`: the full
  commit id of the revision the landing moves the branch from, whose gate
  judged the submission.
- Submissions that land in one push each name that one revision, never
  the commit before them in the same push.
- No word of a submit reads as the trailer. The subject cannot today; an
  agent's name that holds a line break can, so `Sluice-From` writes the
  name on one line.
- The scenario by which a second landing beside names no revision of the
  first is narrowed to its `Sluice-Result`, since the first is the
  revision whose gate judged the second when they land one after the
  other.
- The pages that show a landing commit show the trailer and say what it
  names.

## Capabilities

### New Capabilities

- `judging-revision`: a landing commit names, in a trailer git reads, the
  revision whose gate judged its submission.

### Modified Capabilities

- `landing-beside`: a landing beside carries `Sluice-Judged-At` as any
  landing does, and what a second landing beside does not name of the
  first is said of its `Sluice-Result`.

## Impact

- `crates/sluice-core/src/text.rs` (`landing_message`, `beside_message`)
  and their two callers in `crates/sluice-core/src/step.rs`; the comment
  on `LandingCommit::message` in `crates/sluice-seams/src/lib.rs`.
- Tests in `sluice-core`, `sluice-conformance` and `sluice`'s
  `end_to_end` target.
- `site/src/content/docs/reference/state.md`,
  `site/src/content/docs/guides/walkthrough.md`,
  `docs/examples/README.md` and
  `plugins/sluice/skills/using-sluice/references/submit.md`.
- No key of the policy, no record and no JSON document changes. A reader
  of the four trailers there were reads them as before.

## Out of scope

- timber's reading of the trailer: its own change,
  `timbers-landing-seam-reads-the-revision-that-judged-a-landing`, builds
  it. timber reads a landing with no trailer as naming none, so neither
  waits on the other to land.
- The commits already landed: a branch's history is never rewritten
  (`a-branchs-history-is-never-rewritten@9511ef207101`), so they name no
  such revision.
- Which gate judges a submission, and the runs a combination gets when a
  landing ahead of it changes the gate: built already
  (`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`,
  "A landing covers its revision only under the gate its result was
  judged by" in `landing-beside`).
- The settings check that refuses a gate which does not require it:
  `sluice-checks-its-settings-file-and-a-plugins-sluice-folder`.
