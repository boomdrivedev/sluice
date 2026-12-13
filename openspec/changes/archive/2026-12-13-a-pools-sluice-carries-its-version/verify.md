# Verify

The change `a-pools-sluice-carries-its-version`, on
`fix/sluice-is-released-by-timbers-publish--a-pools-sluice-carries-its-version`
at `ed391f24a`, cut from `bolt/sluice-is-released-by-timbers-publish`
at `dba55f40e`. Verified 2026-12-13.

The work holds. The checks pass, every task is done, the change is valid,
and every requirement and scenario is met.

## The whole checks

`sluice exec bolt/sluice-is-released-by-timbers-publish` ran once at
`ed391f2` and passed with exit 0. It ran the gate `#check-static` for the
projects that the branch affects: 4 tasks passed, and sluice recorded 4
results under their keys for `ed391f2`.

The workspace's tests outside the gate, `sluice exec
bolt/sluice-is-released-by-timbers-publish -- cargo nextest run
--workspace --no-fail-fast -E 'not test(sandbox) and not test(speed)'`,
ran 2,266 tests: 2,265 passed.
`refused_alone::status_amend_and_withdraw_answer_as_when_every_branch_reads`
in `crates/sluice/tests/cli.rs` failed on this host, as it does on
`main`: two submissions' random trace spans differ.

The first run found
`host_process::tests::a_request_of_another_release_is_refused_naming_both_versions`
failing on the bolt since `61a535331`. That commit has `request_of` take
each side's naming, and the test still passed bare versions. `3ab2f672d`
passes the namings, and the test passes.

## OpenSpec

- Tasks 1.1 to 3.1 are done, 5 of 5.
- `openspec validate a-pools-sluice-carries-its-version --strict` says
  the change is valid, with exit 0.
- `moon run root:changes` passes this change. It fails on the open
  changes `sluice-host-makes-each-change`, `the-git-hook-asks-sluice-host`
  and `a-places-scratch-fits-a-socket`, which the bolt holds as they were
  and this change does not touch.

## Requirements

- actions-pool, "Each install in a pool's workflows writes the version
  it downloaded": its scenario "Each install writes the version" by
  `each_install_writes_the_version_it_downloaded_beside_sluice`, which
  fails on the workflows as the bolt holds them.
- codebuild-pool, "Each build of a pool's stack writes the version it
  downloaded": its scenarios "Each build writes the version" and "A run
  build downloads only for another version" by
  `each_build_writes_the_version_it_downloaded_beside_sluice`, which
  fails on the stack as the bolt holds it.
- codebuild-pool, "sluice init codebuild and sluice pool check need a
  sluice with a version": "A sluice with a version" by
  `init_codebuild_pins_the_version_its_package_names`; "A sluice of no
  version", with `--stack` and without, by
  `pool_setup_refuses_a_sluice_of_no_version`.
- The site pages `guides/pools.md` and `reference/commands.md` pass
  Vale with no warning or error.
