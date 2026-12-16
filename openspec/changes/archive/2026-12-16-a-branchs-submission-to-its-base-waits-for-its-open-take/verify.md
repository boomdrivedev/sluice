# Verify: a-branchs-submission-to-its-base-waits-for-its-open-take

Verified on `change/a-branchs-submission-to-its-base-waits-for-its-open-take`
at `7d616070b`, against its base
`bolt/a-branchs-submission-waits-for-its-open-take` at `73074fe6b`.

**Verdict: the checks pass and the work holds the change.** The change is
ready to archive.

## The gate's checks

`sluice exec bolt/a-branchs-submission-waits-for-its-open-take`, run
once with no command after it, ran the checks that the worktree's own
changes since `cfd0e10` affect. It ended `passed: 6 tasks` and recorded
six results for `7d61607`:

| Task | Outcome |
|---|---|
| `root:format` | passed |
| `root:lint` | passed |
| `root:fence` | passed |
| `nix:typecheck` | passed |
| `core:count` | passed: 12 of 12 |
| `cli:count` | passed: 31 of 31, with `under_load_a_repository_asks_its_remote_only_for_an_act` |

`root:licenses` was not one of the affected checks, because the branch
changes no dependency. This stage ran no other suite. The unit and CLI
tests that the tasks name were not run again here. They are judged from
the code below.

## OpenSpec

- `openspec instructions apply --change a-branchs-submission-to-its-base-waits-for-its-open-take --json`:
  `state` is `all_done`, with 14 of 14 tasks complete.
- `openspec validate a-branchs-submission-to-its-base-waits-for-its-open-take --strict`:
  `Change 'a-branchs-submission-to-its-base-waits-for-its-open-take' is valid`.

## Requirements and scenarios

Each requirement of `specs/following-branches/spec.md`, and where the
work meets it.

**A branch's own submission to its base is refused while a take of that
base is open.** `SubmitRefusal::TakeOpen { branch, base, takes }`
(`crates/sluice-core/src/ops.rs`). `submit_group` calls `takes_open_of`
after the heads' and the branch's refusals and before any head is
published. It calls it again after `wait_lock` of the branch submitted
to and before its `update` (design decision 4). `Sluice::takes_open`
(`crates/sluice-core/src/takes.rs`) refuses where the head's work, its
session's `from.worktree`, follows the base (`follows_by`) and holds a
take of it not out of the queue (`open_takes`, `!State::is_out()`). It
does not refuse where the base's records already hold that branch's own
submission (`submitted_to_base`). `takes_wait` now reads
`submitted_to_base` too, so both halves read one definition (design
decision 2). Every refusal at submit exits `2`. The words are
`words::take_open_refusal` and `words::open_takes`
(`crates/sluice/src/words.rs`), and the way on is `refusal_next`
(`crates/sluice/src/lib.rs`).
- By name while a take is queued: `a_branch_is_refused_at_its_base_while_its_take_is_queued` (`step.rs`) gives `TakeOpen` with the take `queued`, and `main`'s records version is unchanged. `a_submit_while_its_take_is_open_names_the_take` (`crates/sluice/tests/cli.rs`) asserts exit `CONFLICT` (`2`) and the exact line `refused: bolt/x takes main in as #<id>, queued: a submission of bolt/x to main is taken once #<id> is decided`, and no submission of `bolt/x` in `main`'s status.
- From a worktree on the branch while the take is under test: `a_worktree_on_a_branch_is_refused_at_its_base_while_its_take_is_under_test` holds the run so the take is `testing`, then submits from a worktree session on `bolt/x`. The result is `TakeOpen` with `testing`, and `main` holds no submission of `bolt/x`.
- The way on: the same CLI test, with `--json`, asserts `{"error":{"kind":"refused","message":<line>,"next":["sluice wait <id> --branch bolt/x","sluice status bolt/x"]}}`.
- Taken once the take is decided: `a_branch_is_taken_at_its_base_once_its_take_is_decided` lands the take, and in a second world makes it `conflict`. In both, the submit of `bolt/x` by name to `main` is queued.
- A group that names a worktree on the branch: `a_group_naming_a_branch_whose_take_is_open_is_refused_whole` gives `Err` with `bolt/x` alone, refused with `TakeOpen`. `main`'s records version is unchanged.
- A branch that follows no base: `a_branch_that_follows_no_base_is_refused_nothing` sets `follow_base = false` and queues `main` by name into `bolt/x`. The submit of `bolt/x` to `main` is queued.

**A resubmission the take waits behind is taken.** `takes_open` returns
no takes where `submitted_to_base` holds. The resubmission's one write
withdraws the earlier submission, as before.
- A new head while the take waits: `a_resubmission_the_take_waits_behind_is_taken` moves `bolt/x` by a landing of its own and submits it again by name. Submission 9 is withdrawn `by` `resubmission`. After the next round of `bolt/x`, the take is `waiting` and no combination or candidate holds it.

The second check under the base's lock (design decision 4) is tested by
`a_take_written_beside_a_submit_refuses_it_at_its_write`. A round of
`main` in another sluice, run from `after_allocating`, lands a passed
submission and writes the take into `bolt/x`. The submit is refused with
that take, and `main` holds no submission of `bolt/x`.

## Documentation and Boom

- The site's `reference/commands.md` gives the refusal in `sluice branch`, after the paragraph on a take that waits. It shows the line in a `console` block and says when the submit is taken and that a resubmission is taken. "Refused at submit" names the refusal and links to `#sluice-branch`.
- The plugin's `using-sluice/references/submit.md` adds `## Refused: a take of the base is open`, after the section on a task kept out of CI. It gives the line, that nothing was queued, what the take is, and the way on.
- `pulls.rs` `refusal_word` has the `TakeOpen` arm (`its branch takes <base> in as #<id>, <state>`).
- Task 3.1: `boom show a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once` lists `2621b391a9a0` as proposed. It amends `1b6be39ada65`, binds flume and sluice, and is sourced on `a-rule-two-tools-apply-has-one-owner@9141538ac2c2`, among others. It says that sluice refuses for every caller, except a submission that replaces the one the take waits behind, and that flume relays the refusal and keeps no check of its own. It waits on the person's accept.
