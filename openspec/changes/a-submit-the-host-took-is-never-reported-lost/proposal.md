# Proposal

## Why

flume submits a place through sluice host's socket, and waits 60 seconds
at most for each line that sluice host answers. sluice host makes a
change once its repository's pass in flight and the changes asked before
it end. It then pushes the submitted head to the branch's remote and
writes the records. It sends nothing until its answer. On deneb on
2026-12-10, three submits to boomdrive-cloud came within 15 seconds. The
third, `bolt/a-member-signs-boom-batches-with-a-passkey` to `main` at
21:22:25Z, was made in about 80 seconds. flume gave up at 60 seconds with
"reading its answer from sluice host: Resource temporarily unavailable
(os error 35)". sluice host's answer then met a closed connection, "a
connection: Broken pipe (os error 32)" at 21:23:44Z. flume counted the
submission lost while sluice held it as #222, under test. On
chuck-herdr-alpha the same came twice, on 2026-12-10 and 2026-12-11. The
evidence names os error 11 there, Linux's word for the same read that
timed out.

A caller told "lost" submits again. sluice then withdraws the submission
it holds, with its run under test, and queues the same head again as a
new number.

## What Changes

- **sluice host sends a line every ten seconds while it makes a change.**
  Until it answers a change, sluice host sends its client a `stderr` line
  ten seconds after the ask and every ten seconds after it. Each line says
  where the change stands: waiting for the pass in flight and the changes
  asked before it, or being made, and how long since the ask. flume's
  client already passes over `stdout` and `stderr` lines before
  `submitted`, so it waits while sluice host works, with no change of its
  own. A client that leaves stops nothing: the change is made, and the
  host's log says its answer did not reach its client.
- **`sluice submit` and every other change command read those lines.** A
  submit says each on its standard error as it comes. Another change's
  output holds them first among its lines of standard error.
- **A submit asked again at the same head gives back its submission.** A
  submit from a place whose entry on the branch is queued, waiting,
  testing, passed, landing or refused at the head the submit sends writes
  nothing. It answers with that entry's number and what is queued ahead
  of it, and says the head was submitted already: `already_submitted`
  under `--json`. A head whose entry was blamed, conflicting, withdrawn or
  landed is submitted anew, as before. For several worktrees as one act,
  the act's entries are given back only where each head's entry is of
  that one act.
- **A submit whose answer is not read says its submission is unknown.**
  Where `sluice submit` sent its ask and cannot read the answer, it says
  the submission's state is unknown, never that it was refused, names
  `sluice status <branch>` as the read that settles it, and exits `3`.
  Under `--json`, the error document's `next` holds that command.
- The site's command reference says each of these.
- The rules this change makes are proposed to Boom: the line every ten
  seconds, the submission given back at its head, the unknown state, and
  the decision to answer a slow change with lines and not with an early
  acknowledgment.

## Capabilities

### Modified Capabilities

- `host-process`: a change sends a line every ten seconds until it
  answers; a submit at its live entry's head gives that entry back; a
  submit whose answer is not read says its submission is unknown.

## Out of scope

- flume's own words for a submit whose answer it could not read. flume's
  client says the merge queue refused the submission. flume's
  `721e7662` already reads the base again after a refusal at submit, and
  keeps an open entry as the place's submission. A change of those words
  is flume's, in its own repository.
- A bound on how long `sluice submit` waits for a line. It waits for its
  answer with no bound, as before, and a host process that ends closes
  the connection.
- A change of the order of changes and passes in sluice host. A change
  still waits for the repository's pass in flight.

## Impact

- `crates/sluice/src/host_process/changes.rs`, `mod.rs` and `client.rs`;
  `crates/sluice/src/asks.rs` and `lib.rs`; `crates/sluice-core/src/ops.rs`.
- Tests in `crates/sluice/src/host_process/`, in
  `crates/sluice-conformance`, and in `crates/sluice/tests/end_to_end/`.
- `site/src/content/docs/reference/commands.md`.
