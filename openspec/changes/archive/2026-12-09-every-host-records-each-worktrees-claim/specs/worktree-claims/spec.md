## REMOVED Requirements

### Requirement: A claim is kept in sluice's store and nowhere in the worktree

**Reason**: boomdrive-cloud's pin on main marks version 5 of sluice's
store spoken, so the versions that sluice gives as spoken name 5 in
every build, and no host is left whose store refuses a claim
(`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it@37ee35a78192`,
`each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`).
"A claim is kept in sluice's store on every host and nowhere in the
worktree" holds the rest of this requirement, without its condition on
version 5 and without its scenario of a store that does not speak it.

**Migration**: Nothing to migrate. A host that ran a release speaking
versions 1 to 4 refused each claim and recorded nothing, so no claim
waits to be recorded, and a resident claims a worktree again through
the release that speaks 5.

## ADDED Requirements

### Requirement: A claim is kept in sluice's store on every host and nowhere in the worktree

`sluice host` SHALL keep each claim as an event of sluice's store for the
drive `local`, committed as each event of the store is, on every host.
No file in the worktree and no setting of git SHALL hold it. A claim
SHALL stand while `sluice host` stops and starts again.

#### Scenario: The host starts again

- **WHEN** `W` is claimed for `S`, and `sluice host` stops and starts again
- **THEN** a submission from `W` by a process that does not serve `S` is refused

#### Scenario: The worktree holds nothing of it

- **WHEN** `W` is claimed for `S`
- **THEN** no file under `W` and no setting that `git config --list` reads in `W` names `S` or the claim

#### Scenario: A claim through the real sluice host

- **WHEN** through the real `sluice host`, the process serving `S` claims `W` on `change/x` for `S`; `sluice submit main --no-wait` and `sluice submit main --check` run in `W`; `sluice host` stops and starts again and `sluice submit main --no-wait` runs in `W` again; then the process serving `S` submits `W` to `main` and releases its claim
- **THEN** the claim and the release are taken; each `sluice submit main --no-wait` in `W` exits `7` and queues nothing; the `--check` answers as in a worktree no submitter claims; the submitter's submission is queued; and the store of `local` holds one `v5.WorktreeClaimed` of `W` for `S` on `change/x`, and one `v5.WorktreeReleased` of `W` for `S` naming `released`
