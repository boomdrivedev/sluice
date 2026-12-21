## 1. The gate

- [x] 1.1 `.config/sluice.toml`: `bolt/*` and `main` each require `#check-fast` beside `#check-static`; the comment quotes the person's rulings of 2026-12-18 and 2026-12-03. Check: `root:release` passes.
- [x] 1.2 `moon.yml`: the file group `tree`, read by `root:format` and `root:commits`; `root:commits`, tagged check-fast and check-static, runs convco with `.versionrc` and `--ignore-reverts` over the commits since the newest `v*` tag. Check: `moon run root:commits` passes on the tree.
- [x] 1.3 `.moon/workspace.yml`: the tiers' comment says the gate requires the fast tier, and the slow tiers run by hand with `sluice exec`.

## 2. The workflows

- [x] 2.1 `ci.yml`: the `fast`, `linux` and `conventional` jobs and the `pull_request` trigger go; its header says why `landing`, `build` and `publish` stay.
- [x] 2.2 `pages.yml`: the `prose` job goes; its header says why the workflow stays.
- [x] 2.3 `check-release.sh` and `check-release-cases.sh`: every gate's tiers, the push by `boomdrivedev/timber-action/push`, the publish as one step of `boomdrivedev/timber-action`, and no job of `ci.yml` that runs a check; a case for each new break. Check: `root:release` and `root:release-cases` pass.

## 3. The fast tier passes on the tree

- [x] 3.1 The requirements of `branch-protection`, `forecast` and `overview-reader` past 500 characters are said within them. Check: `root:specs` passes once this change is archived.
- [x] 3.2 The open changes `a-places-scratch-fits-a-socket`, `sluice-host-makes-each-change` and `the-git-hook-asks-sluice-host` are refreshed against the specs that later changes archived. Check: `root:changes` passes.
- [x] 3.3 `refused_alone::status_amend_and_withdraw_answer_as_when_every_branch_reads` leaves each submission's span out of its comparison. Check: `cli:test` passes whole.

## 4. Docs

- [x] 4.1 `CLAUDE.md` and `CONTRIBUTING.md` say that every gate requires `#check-fast`, and that the slow tiers run by hand.

## 5. Verify

- [x] 5.1 Run the gate. Check: `sluice exec bolt/sluices-workflows-run-only-its-pool-and-timber-workflow`, and every check-fast task passes under `sluice exec`.
