# Verify

The change `sluice-host-fetches-a-repository-only-when-an-act-asks`, on
`fix/main--sluice-host-fetches-a-repository-only-when-an-act-asks` at
`3f28994ec`, cut from `main` at `480fd070d`. Verified 2026-12-11.

The work holds. The checks pass, every task is done, the change is valid,
and every requirement and scenario is met.

## The whole checks

`sluice exec main` ran once and passed with exit 0. It ran the gate
`#check-static` for the projects that the branch affects since
`480fd07`:

- `cli:count` passed: 7 tests run, 7 passed, among them
  `under_load_a_repository_asks_its_remote_only_for_an_act` and
  `reads_call_no_remote`.
- `root:format` and `root:lint` passed.
- `models:typecheck`, `nix:lint`, `nix:typecheck` and
  `plugin-board:typecheck` passed.

sluice recorded 7 results under their keys for `3f28994`.

The workspace's tests outside the gate, `cargo nextest run --workspace -E
'not test(sandbox) and not test(speed)'`, ran 2,253 tests: 2,252 passed.
`refused_alone::status_amend_and_withdraw_answer_as_when_every_branch_reads`
in `crates/sluice/tests/cli.rs` failed on this host, and fails the same
way on `main` at `480fd07`: two submissions' random trace spans differ.

## OpenSpec

- Tasks 1.1 to 6.2 are done, 9 of 9.
- `openspec validate sluice-host-fetches-a-repository-only-when-an-act-asks --strict`
  says the change is valid, with exit 0.
- `sh check-changes.sh` passes this change. It fails two other open
  changes, `sluice-host-makes-each-change` and
  `the-git-hook-asks-sluice-host`, as on `main`.

## Requirements

- reader-tick, "sluice host asks a remote only for an act" and its
  scenario "Ten minutes under load":
  `under_load_a_repository_asks_its_remote_only_for_an_act`.
- reader-tick, "Asks within the floor make one call":
  `acts_within_a_floor_make_one_call`, `an_ask_in_flight_joins_the_call`,
  `an_ask_fetches_every_branch_and_the_records_in_one_call` and
  `reads_call_no_remote`.
- reader-tick, "A refused ask waits, and leaves each branch read as last
  fetched": `refusals_in_a_row_double_the_wait_to_a_minute`,
  `a_refused_ask_is_stale_with_why` and
  `a_refused_ask_leaves_every_branch_as_last_fetched`.
- reader-tick, "An ask sets the remote's HEAD where the host has none":
  `the_remotes_head_is_read_once_an_hour_where_unset`.
- reader-tick, "An idle tick starts no process" and "A tick fetches a
  branch only to act on it": `an_idle_repository_is_looked_at_once_a_minute`
  and the `reader_tick` tests.
- reader-tick, "The gate counts the calls to a remote under load": the
  gate's run of `cli:count` above.
- remote-branch, "Every round reads the branch from its remote", and
  remote-records, "The branch's state is one ref written only from the
  version read" and "A round that read the state last fetched advances
  nothing": `a_round_reads_the_state_as_last_asked`,
  `a_rounds_read_fetches_nothing`, `two_hosts_write_one_version_and_one_is_refused`
  and the conformance suite's `refused` and `copies` tests.
