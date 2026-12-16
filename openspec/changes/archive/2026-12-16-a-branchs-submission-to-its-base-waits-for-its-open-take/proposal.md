## Why

A branch's own submission to its base and a take of that base into it
never run at once
(`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`).
sluice holds one half: a take waits while the branch's own submission is
in the base's queue. The other half, refusing the branch's submission
while a take is open, is held only by flume, for its base places
(`a-base-place-takes-its-base-in-through-the-merge-queue-at-its-callers-ask@9904332e84d8`).
Any other caller, a person or an agent in a worktree on a bolt, can
submit the bolt to `main` while `main`'s take into the bolt is under
test. The take then lands on the bolt while `main` tests an older head
of it, so `main` never holds the bolt, and the bolt can never be removed
as landed. sluice takes each landing into each following branch
(`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`),
so such a take is open after most landings on a base.

## What Changes

- `sluice submit <base>` refuses a submission whose work is a branch
  that follows `<base>`, by name (`--head <branch>`) or from a worktree
  on the branch, while the branch holds a take of `<base>` that has not
  landed, failed, conflicted or been withdrawn. It exits `2` and writes
  nothing, as every refusal at submit does.
- The refusal names each open take by its number and its state, says
  that a submission of the branch to `<base>` is taken once the take is
  decided, and gives `sluice wait <id> --branch <branch>` and `sluice status <branch>`
  as the way on. `--json` gives the same as every refusal's error
  document.
- A submission that replaces the branch's own submission already in
  `<base>`'s queue is taken: the take waits behind that submission, and
  goes on waiting behind the new one.
- A group submit that names a worktree on such a branch is refused
  whole, naming that worktree with the take, as any refused head refuses
  the act.
- sluice owns this refusal for every caller. flume's refusal of a base
  place's retry while its take is open is a second copy of the same
  rule (`a-rule-two-tools-apply-has-one-owner@9141538ac2c2`), and the
  change proposes to Boom a new version of the invariant that says so.
- The site's command reference and the using-sluice skill say what the
  refusal means and what to do about it.

Out of scope, each waiting on its own later change or on nothing:

- flume dropping its own check and relaying sluice's refusal for a base
  place waits on a flume change, which the new version of the invariant
  asks for. Until then both refuse, and flume's check meets sluice's
  refusal only in the race its own read leaves.
- A forecast, `sluice submit <base> --check`, forms the head as before,
  and says nothing of the take. It waits on no change: flume asks no
  forecast while a base place's take is open, and a forecast already
  leaves out other refusals of a submit, such as a task kept out of CI.
- A pull request from the branch is submitted as the pull request's own
  work, `pull/<n>`, never as the branch's. Neither half of the rule
  reads it as the branch's work: the take does not wait behind it, and
  it is not refused. Reading a pull request's work as its branch's, in
  both halves at once, waits on a later change, if one is asked for.
- A submission by name of `<base>` into a branch that follows no base,
  or follows another one, is not a take, and refuses nothing. That waits
  on no change: no take of that branch waits behind its submission
  either.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `following-branches`: a branch's own submission to its base is
  refused while a take of that base into it is open, unless the take
  waits behind the branch's own submission already in the base's queue.

## Impact

- `crates/sluice-core/src/ops.rs`: `SubmitRefusal` gains the open-take
  refusal, and `submit_group` refuses each head whose work has a take
  open, with the other refusals and again under the base's lock before
  its write.
- `crates/sluice-core/src/takes.rs`: the open takes of a branch, and the
  test of whether a branch's own submission is in its base's queue,
  shared with `takes_wait`.
- `crates/sluice/src/lib.rs`: the refusal's words and its way on.
- `crates/sluice/src/profiles/github/pulls.rs`: the refusal's words on a
  pull request, which its match needs, though no pull request's work is
  refused so.
- Tests in `crates/sluice-core/src/step.rs` and
  `crates/sluice/tests/cli.rs`. Existing tests that submit a following
  branch to its base while its take is open are given the take's
  outcome first.
- Site: `site/src/content/docs/reference/commands.md`. Plugin:
  `plugins/sluice/skills/using-sluice/references/submit.md`.
- Boom: a new version of
  `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once`,
  binding flume and sluice.
- flume needs no change to keep working. A base place's retry that
  races a new take meets sluice's refusal, which flume keeps as the
  place's verdict, as it keeps any refusal at submit, until its caller
  retries.
