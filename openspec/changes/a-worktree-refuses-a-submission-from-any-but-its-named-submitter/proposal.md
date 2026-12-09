# Proposal

## Why

sluice takes a submission from whoever runs `sluice submit` in a
worktree. A place's agent, flume and a person run as one user of the
operating system, so a held place's code agent submitted its own work
past flume's text guard by running the submit from a script, and it
landed before the user's send. The decision
`a-worktree-names-its-one-submitter@e3f949d727a0` rules that a
submitter claims a worktree in sluice's store, and that sluice takes a
submission from that worktree only when the kernel reports that the
sending process serves the submitter's socket. sluice has neither the
claim nor the check.

## What Changes

- `sluice host` takes a new request on its socket, `claim`, naming a
  worktree, its branch and the socket of the submitter that claims it.
  It opens a connection to that socket, and records the claim only
  when the kernel reports that the process serving the socket is the
  process that sent the claim. The claim is an event of sluice's store
  for the host's drive `local`, which never syncs, and no file in the
  worktree and no setting of git holds it.
- `sluice host` takes a new request, `release-claim`, by which the
  process serving the claimed socket, and no other, ends the claim.
  `sluice host` drops a claim whose worktree no longer exists.
- A submission from a claimed worktree, or one that names with
  `--worktree` a claimed worktree or with `--head` a claimed branch, is
  taken only when the process that sent it is the process serving the
  claim's socket. Otherwise nothing is submitted, and sluice refuses
  with words naming the worktree, the branch and the submitter's
  socket, saying that only that submitter submits this branch and that
  nothing was submitted. The refusal exits `7`, a code of its own, and
  its JSON document is of kind `claimed`.
- `sluice submit --check` and `sluice submit --status` are reads, and
  stay open to every caller.
- In a claimed worktree, the plugin's note at session start names the
  submitter that submits the worktree's branch, and tells the session
  to commit its work and never to submit it. `sluice protect --list
  --json` gives the claim for the note to read.
- Version 5 of sluice's store's schema holds `v5.WorktreeClaimed` and
  `v5.WorktreeReleased`, each naming the permission `sluice.claim`,
  and the store keeps a table of claims.
- A worktree no submitter claimed, and every repository no flume runs,
  submits as before.

Out of scope:

- flume's part, by which `flume host` claims each place's worktree when
  it makes the place, sends each submission of a place itself over
  sluice host's socket, and releases the claim when it removes the
  place. It is flume's own change, and waits on this one.
- The way-on lines of sluice's reports (`submit-hints`) and the board's
  wake texts (`plugin-board`) still tell the agent in a claimed
  worktree to submit again. A later change of sluice's names the
  submitter there. Until it lands, an agent that follows those words is
  refused, with words that say who submits.
- `sluice amend` and `sluice withdraw` of a claimed worktree's
  submissions. The decision rules on submission alone.
- A new worktree on a new branch made beside a claimed one is a
  worktree that no submitter claimed. The decision gives no defence
  against it.
- Version 4 of the store's schema is `sluices-outcomes-are-events-of-its-store`'s.
  This change's version 5 waits on that change's landing in its bolt.

## Capabilities

### New Capabilities

- `worktree-claims`: a submitter's claim of a worktree in sluice host,
  proved by the kernel's report of the process that serves the
  submitter's socket; the check of each submission from a claimed
  worktree or of a claimed branch; the refusal and its exit; the end of
  a claim by its submitter or by its worktree's removal.

### Modified Capabilities

- `drive-store`: version 5 of the store's schema holds a claim's two
  events, and the store keeps each worktree's claim.
- `plugin-guard`: the note at session start in a claimed worktree names
  its submitter, and does not tell the session to submit.

## Impact

- `crates/sluice/src/host_process/`: the new requests in `protocol.rs`;
  the sender's process id read from each connection in `mod.rs`; a new
  module for claims, which checks a claim and a submission against the
  kernel's reports; the check in `changes.rs` before a submit runs; the
  drop of a claim whose worktree is gone, beside the release of removed
  worktrees; the claim in the answer to `protect --list`.
- `crates/sluice/src/told.rs`: the kind `claimed`; `lib.rs`: its exit `7`.
- `schema/v5/` and `crates/sluice-store/`: the two events, their
  generated Rust, and the table `claims` with its materializers.
- `plugins/sluice/scripts/session-context.sh` and its tests.
- The site's `reference/commands.md` and `reference/state.md`, and the
  plugin's using-sluice skill.
- flume reads two new requests of sluice host's socket protocol.
