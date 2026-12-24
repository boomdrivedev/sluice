# Proposal

## Why

A landing's first line is `chore(land): #12 feat: a place keeps its
launch` even where its submit said `feat: a place keeps its launch`, so a
reader of commit types takes the feature for a chore. A version's notes
hold one line for each landed piece of work, from its landing's first
line (`a-versions-notes-hold-one-line-for-each-landed-piece-of-work@79a20d0d0fac`),
and the accepted invariant
`a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict@db741914475f`
asks that a Conventional subject be that line whole.

## What Changes

- A submit whose subject is a Conventional Commit, such as `feat: a place
  keeps its launch`, lands with that subject as its first line whole. The
  submission's number stands in the `Sluice-Submission` trailer.
- Any other subject follows `chore(land): #<number>`, and so does the
  branch's name where the submit gave no subject, as today.
- The same holds for a landing beside the queue, and for a submission
  taken from a pull request, whose title is its subject.
- A policy whose `[landing] subject` is a form of its own keeps that form
  for every subject. A policy that writes out the default,
  `chore(land): #{id} {from}`, reads as one that writes none.
- A landing's first line is one line, whatever line breaks a recorded
  subject holds. The trailers stay the message's last paragraph, so no
  line of a subject counts as `Sluice-Submission`.

Out of scope:

- The trailer that names the revision whose gate judged the submission,
  which the same invariant asks. It waits on the change that builds that
  trailer.
- The lines of `cliff.toml` that read a version's notes from the
  landings. They wait on this repository's own chore for
  `a-versions-notes-hold-one-line-for-each-landed-piece-of-work@79a20d0d0fac`,
  which reads the first lines this change writes.
- What subject a submit is given. Its caller chooses it: Flume for a place,
  a person or an agent for a submit by hand.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `landing-subject`: a Conventional subject is the landing's first line
  whole, a pull request's title among them; the first line is one line,
  and no line of a subject counts as a trailer.

## Impact

- `crates/sluice-core/src/text.rs`, which writes the first line of every
  landing, beside the queue or not. The comments of `policy.rs` that say
  what `[landing] subject` gives.
- No record, event, policy key or command changes shape. Landings already
  made keep their messages.
- A reader that takes a submission's number from the first line reads the
  `Sluice-Submission` trailer instead. No code of this repository reads it
  from the first line.
- Site: `reference/configuration.md`, `reference/commands.md`,
  `guides/pull-requests.md`. Plugin: the `using-sluice` skill. Docs:
  `docs/examples/README.md`.
