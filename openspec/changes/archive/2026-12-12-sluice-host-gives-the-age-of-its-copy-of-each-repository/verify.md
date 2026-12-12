# Verify

The change `sluice-host-gives-the-age-of-its-copy-of-each-repository`,
on `fix/main--sluice-host-gives-the-age-of-its-copy-of-each-repository`
at `6958994ad`, cut from `main` at `34f630230`. Verified 2026-12-12.

The work holds. The checks pass, every task is done, the change is valid,
and every requirement and scenario is met.

## The whole checks

`sluice exec main` ran once and passed with exit 0. It ran the gate
`#check-static` for the projects that the branch affects since
`34f6302`:

- `cli:count` passed.
- `root:format` and `root:lint` passed.
- `nix:typecheck` passed.

sluice recorded 4 results under their keys for `6958994`.

The workspace's tests outside the gate, `sluice exec main -- cargo
nextest run --workspace -E 'not test(sandbox) and not test(speed)'`,
ran 2,255 tests: 2,254 passed.
`refused_alone::status_amend_and_withdraw_answer_as_when_every_branch_reads`
in `crates/sluice/tests/cli.rs` failed on this host, as it does on
`main` at `480fd07`: two submissions' random trace spans differ.

## OpenSpec

- Tasks 1.1 to 3.1 are done, 4 of 4.
- `openspec validate sluice-host-gives-the-age-of-its-copy-of-each-repository --strict`
  says the change is valid, with exit 0.
- `sh check-changes.sh` passes this change.

## Requirements

- overview, "The overview gives the age of this host's copy of each
  remote": its scenario "A fetch answered, then one refused" and "A
  remote never fetched" by `the_age_of_the_copy_is_kept_across_a_restart`
  and `an_ask_fetches_every_branch_and_the_records_in_one_call`; "The
  text" by
  `a_copys_line_says_when_it_was_fetched_and_a_refusal_that_stands`.
