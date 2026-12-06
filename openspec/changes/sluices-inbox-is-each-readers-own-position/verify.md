# Verify: sluices-inbox-is-each-readers-own-position

Branch `change/sluices-inbox-is-each-readers-own-position` at `4ed71543d`,
cut from `bolt/sluices-readers-keep-their-own-positions`.

**Verdict: the work falls short. The change is not archived.** A finished
delivery breaks every read of a branch's history (see "What fails").

## The whole checks

`sluice exec bolt/sluices-readers-keep-their-own-positions`, run once:
**passed**, 3 tasks (`root:format`, `root:lint`, `nix:typecheck`), and
sluice recorded the 3 results under their keys for `4ed7154`. This gate is
`#check-static` alone, so it runs no test.

## OpenSpec

- `openspec instructions apply --change sluices-inbox-is-each-readers-own-position --json`:
  21 of 21 tasks done, state `all_done`.
- `openspec validate sluices-inbox-is-each-readers-own-position --strict`:
  `Change 'sluices-inbox-is-each-readers-own-position' is valid`.

## The tasks' own checks

Each was run through `sluice exec bolt/sluices-readers-keep-their-own-positions --`:

| Check | Result |
|---|---|
| `vale` on `reference/commands.md`, `guides/claude-code.md`, `reference/state.md` (3.6, 4.2, 6.6) | clean |
| `moon run plugin-sluice:validate` (3.7) | passed |
| `cargo test -p sluice --test outcomes --test plugin_docs` (2.4, 3.2, 3.3, 6.1–6.5) | **failed**: `outcomes` 36 passed, 2 failed; `plugin_docs` did not run, because cargo stopped at the first failing binary |
| `cargo test -p sluice-core -p sluice-conformance` (2.2–2.3, 3.1, 3.4–3.5, 4.1, 5.1) | **failed**: `sluice-conformance`'s `branches` 6 passed, 1 failed; the `sluice-core` tests did not run, because cargo stopped at that binary |

Task 1.1: `boom show` lists a proposed new version of
`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`
(`cd728315b503`), of `owed` (`b52b378a8da3`) and of
`an-expired-outcome-stays-shown-until-its-reader-confirms`
(`1d44462feedf`). Task 2.1: `184d97470ed3` is on weir's `main`. It is
the landing of `bolt/weirs-readers-keep-their-own-positions`.

## What fails

Three tests fail with the same error:

```
called `Result::unwrap()` on an `Err` value: reading bolt/x's finished deliveries.jsonl

Caused by:
    missing field `schema` at line 1 column 216
```

- `crates/sluice/tests/outcomes.rs`: `a_conflict_by_name_names_its_way_on`
  and `status_shows_an_expired_blame_with_its_reader_never_confirmed`.
  Both panic in the `sluice` helper at line 80.
- `crates/sluice-conformance/tests/branches.rs`:
  `a_branch_is_removed_only_once_its_work_has_landed_into_another`, at
  line 80 (`s.history(BRANCH)`).

**Cause.** `Sluice::history` (`crates/sluice-core/src/ops.rs:1486`) reads
every file that `read_all_finished` gives as a finished `Submission`. This
change writes the branch's finished deliveries to
`.finished/deliveries.jsonl` (`records::finished_deliveries_file`), in the
same folder. Both real profiles return that file with the submissions:
`local_files.rs:565` skips only dot files, and `remote_refs.rs:1364` takes
every path under `.finished/`. So after a branch's first finished
delivery, every read of its history fails:

- `sluice status <branch> --all` (`crates/sluice/src/lib.rs:2536`);
- `submit --status` and `sluice wait <branch>`, when the live records hold
  nothing from the worktree (`last_submitted`, `lib.rs:6398`);
- the GitHub pull request driver's lookup of a landed request
  (`crates/sluice/src/profiles/github/pulls.rs:3283`).

**Requirements this leaves unmet.**

- outcome-deliveries, "A delivery moves to the finished records with its
  submission": the delivery must stay where "a status read[s] it". A status
  of the branch's history now fails on it.
- owed-outcomes, "A branch's status shows what is owed", scenario "An
  expired blame of a removed worktree": its test,
  `status_shows_an_expired_blame_with_its_reader_never_confirmed`, fails.
- The reads that existed before this change and that its proposal keeps
  ("every field of the documents keep their names and meanings"): history,
  `sluice wait <branch>` and the pull request driver.

## What holds

These requirements are met by code and by named tests. The tests passed
where they ran, and are written but did not run in this stage where cargo
stopped first:

- outcome-positions: every requirement. `sluice outcomes` with and without
  `--after`, the order by branch and then by number, the text form and its
  `position:` line, a read that moves nothing, the refusal of `--after`
  (exit 2), an unread branch keeping its number (exit 3), and the host
  answering it as a read (`outcomes.rs:1610–1830`, all passed). Each feed
  is numbered on its own. The position is held only for readers with no
  storage of their own.
- outcome-confirm: a confirmation moves the position, a later one passes
  an earlier one, and a key at or before the position writes nothing and
  says where it stands (`confirming_a_later_delivery_confirms_the_earlier`
  and `a_confirmation_at_or_before_the_position_says_where_it_stands`,
  both passed).
- owed-outcomes, "A decided submission's document gives its delivery":
  `number` and the finished delivery given whole
  (`status_json_gives_a_decided_submissions_delivery_and_none_before`,
  passed).
- resident-reads: `Request::Outcomes` is a read that `sluice host`
  answers (`host_process/reads.rs`).
- inbox, outcome-delivery, outcome-deliveries (numbering, resubmission)
  and queue-home: covered by
  `every_way_that_confirms_moves_the_readers_position`,
  `the_round_pushes_no_outcome_a_confirmation_passed`,
  `a_delivery_takes_the_next_number_in_its_branchs_feed`,
  `a_delivery_moves_to_the_finished_records_with_its_submission` and
  `a_carry_takes_the_feed_its_positions_and_its_next_number`. These are in
  `sluice-core` and did not run in this stage.

## Back to the code stage

Make a branch's history read only the finished submissions, and not
`.finished/deliveries.jsonl`, or keep the finished deliveries out of the
folder of finished submissions. Then run `sluice exec
bolt/sluices-readers-keep-their-own-positions -- cargo test -p sluice-core
-p sluice-conformance` and `-- cargo test -p sluice --test outcomes --test
plugin_docs` with `--no-fail-fast`, so that every named test runs.
