# Verify: sluice-check-says-where-a-check-stands

Branch `change/sluice-check-says-where-a-check-stands` at `6053bf87c`, against
`bolt/sluice-says-where-an-asked-check-stands` at `bae6d9631`. Verified
2026-12-24.

**Outcome: the checks pass and every requirement is met.**

The branch took `main` in at `86f444df7`. The change's own work is the four
commits after it, `15222ff92` to `6053bf87c`, and those were read here.

## The gate's checks

`sluice exec bolt/sluice-says-where-an-asked-check-stands`, run once in the
place with no command, exited 0: 38 tasks passed, 37 of them replayed from
their recorded results. Among them are `root:format`, `root:lint`,
`root:specs`, `root:changes`, `root:commits`, `root:licenses`, `core:test`
(359 tests), `cli:test` (1757 tests), `conformance:test` (561 tests),
`fakes:test` and `seams:test`.

The run left out `cli:dist-x86_64-linux`, `cli:dist-aarch64-linux` and
`site:archive`, which run only in the forge.

## OpenSpec

With the repository's pinned OpenSpec, 1.14.3:

- `openspec validate sluice-check-says-where-a-check-stands --strict`: valid.
- `openspec instructions apply --change sluice-check-says-where-a-check-stands
  --json`: 11 of 11 tasks done, state `all_done`.

## asked-checks against the work

Each test named here passed in the gate's run, unless said.

### A status says where named checks stand

Met.

- One runs and one waits, and a failed check read twice that ran once:
  `a_status_says_where_each_check_stands`. The exits, the words and the log:
  `check_status_says_where_checks_stand`.
- A status that waits: the same command test has clap refuse `--wait`,
  `--timeout` and both. It asserts a parse error, not the number `64`, which the
  binary gives to a line it cannot read.

### A status changes nothing

Met.

- A check that never ran, and a quiet lead: `a_status_changes_nothing`, which
  compares the records, the host's files and its note of the lead, and counts
  the fetches and the asks of the runner.
- No host: `a_status_of_checks_is_sent_as_a_read` and
  `a_read_no_host_process_answers_exits_3_saying_so`.
- A host that does not know the read: `Request::CheckStatus` is a request of its
  own, and a host answers one it does not know with an error. Read in the code.

### A status is read from the records alone

Met, all four scenarios by `a_status_says_where_each_check_stands`. No test
reads the status of a trusted fail that nobody asked for. `run_answer` gives
that record's answer, failed, before it reaches not asked.

### A check with no result and no ask is not asked

Met, all three scenarios by `a_status_says_where_each_check_stands`, and the
`--json` form by `check_status_prints_the_example_of_each_state`.

### A status refuses a revision that the branch does not hold

Met.

- A commit that has not landed, and a tag that only the remote has:
  `a_status_refuses_a_revision_the_branch_does_not_hold` and
  `a_tag_only_the_remote_holds_is_not_named_here`.
- Another branch holds it: `check_status_says_where_checks_stand` compares the
  command that the refusal names.

### The three modified requirements

Met.

- sluice check asks for named checks at a landed revision, and the revision is
  one that the branch holds: an ask still reads the remote's tag, as
  `a_status_refuses_a_revision_the_branch_does_not_hold` shows, and the tests of
  an ask that were there pass unchanged.
- The answer is one document for a tool:
  `check_status_prints_the_example_of_each_state` compares all five states with
  their examples, and `check_prints_the_example_of_each_state` the four of an
  ask, its time limit and its refusal. `CheckAnswer::of` puts failed before
  running, as "Two systems that differ" says.

## host-clients against the work

A read starts no sluice host: met. The command is in `is_read`, so it goes by
`asked_read`, which starts no host.

## Not run here

- `a_read_with_no_host_starts_none_and_changes_nothing` and
  `a_read_beside_a_host_changes_nothing`, which gain the command, drive real
  tools and are in no gate. They were read here. Task 2.5 records their run by
  hand in the apply stage.
- `vale` on the site's commands page, which task 3.1 records.

## The docs

The site's commands page and the `using-sluice` skill were read against the
spec, and agree with it. `the_site_gives_each_key_of_a_checks_answer` and
`both_skills_give_sluice_check` pass.
