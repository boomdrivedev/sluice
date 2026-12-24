# Design

## Context

`text.rs` in `sluice-core` writes every landing's message:
`landing_message` for the queue and `beside_message` for a landing beside
it. Both take the policy's `landing_subject` and call the private
`first_line`, which fills `{id}`, `{from}`, `{agent}` and `{to}` in one
pass. `{from}` is `Submission::subject`, or the submitted branch.
`Policy::landing_subject` is `LANDING_SUBJECT`, which is
`chore(land): #{id} {from}`, where the policy writes none, and the parse
refuses a form of more than one line.

A subject reaches the record from a submit's `--subject`, which refuses a
line break, or from a pull request's title. The record keeps it as
written. The trailers already follow a blank line at the message's end.

## Goals / Non-Goals

**Goals:**

- One place decides the first line, for both kinds of landing.
- The record, and every surface that shows a submission by its number and
  subject, stay as they are.

**Non-Goals:**

- Checking that a subject is a good one. A subject that is no Conventional
  Commit is neither refused nor warned of.

## Decisions

### 1. `first_line` decides, on the default form alone

`first_line` returns the subject whole where the policy's form is
`LANDING_SUBJECT` and the subject is conventional, and fills the form
otherwise. No signature changes, and the two callers in `step.rs` stay as
they are.

A policy that writes the default out compares equal, so it reads as the
default. The site's walkthrough and the setup skill's example write it
out, so a repository that copied one holds that line. The invariant counts
a Conventional subject behind `chore(land)` as a breach.

- Not taken: `Policy::landing_subject` as an `Option`, a written default
  then being a form of its own. Each repository that copied the example
  would keep the breach until someone edited its policy.
- Not taken: a new placeholder or key for the Conventional case. The
  invariant fixes the default, and a policy that wants another line
  already has `[landing] subject`.

### 2. The form is Conventional Commits' own, read by a small function

`conventional(subject: &str) -> bool`, private to `text.rs`, reads: one or
more ASCII letters; then, optionally, `(`, one or more characters that are
no parenthesis and not all spaces, `)`; then, optionally, `!`; then `: `;
then a description that is not blank. It names no list of types, since the
convention allows any, and takes either case, since the convention says
types are not case sensitive. `Fix: count each run once` so lands whole.

A type is letters alone. `Sluice-Submission: 99`, or any other trailer
whose name holds a hyphen, is then no type, and never opens a landing as a
first line of its own.

- Not taken: only the types `feat`, `fix`, `perf` and `docs`. A `refactor:`
  subject would land behind `chore(land)`, against the invariant.
- Not taken: a crate that parses commits. The form is one line of grammar,
  and `sluice-core` would take a dependency for it.

### 3. The subject is folded to one line as `shown` folds it

`first_line` passes the recorded subject through `shown`, which turns each
run of line breaks and other control characters into one space and trims
the ends, then decides and fills with the result. A subject that shows as
nothing gives way to the branch's name. The fold holds under a policy's
own form too, whose first line is one line by the parse. The record keeps
the subject as written.

The trailers need no change to stand last. After the fold no subject adds
a line or a paragraph to the message, and git reads no trailer in a
message's first paragraph.

- Not taken: refusing such a record at the landing. Tested work would be
  held back for the words that name it.

## Risks / Trade-offs

- [The first line of a Conventional landing shows no number, so `git log
  --oneline` no longer gives it] → `Sluice-Submission` holds it, and
  `sluice status` shows the number and the subject together.
- [A word before a colon, such as `Note: cards`, reads as a type and lands
  whole] → It is a Conventional Commit by the convention, and a reader of
  types passes over a type it does not list.
- [Two hosts of one branch run different releases of sluice for a time, so
  its landings take either form] → Each landing is valid by itself, and no
  host reads another's first line.
