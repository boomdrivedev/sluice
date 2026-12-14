# Spec Delta

## MODIFIED Requirements

### Requirement: A claim is kept in sluice's store on every host and nowhere in the worktree

`sluice host` SHALL keep each claim as an event of sluice's store of the
host, `sluice_host`, which belongs to no drive and never syncs,
committed as each event of the store is, on every host. No drive's
store SHALL hold a claim's event. No file in the worktree and no setting
of git SHALL hold it. A claim SHALL stand while `sluice host` stops and
starts again.

#### Scenario: The host starts again

- **WHEN** `W` is claimed for `S`, and `sluice host` stops and starts again
- **THEN** a submission from `W` by a process that does not serve `S` is refused

#### Scenario: The worktree holds nothing of it

- **WHEN** `W` is claimed for `S`
- **THEN** no file under `W` and no setting that `git config --list` reads in `W` names `S` or the claim

#### Scenario: An attached host keeps its claims apart from every drive

- **WHEN** an account's `host.toml` names the drive `d1`, a submission that names `d1` and one that names no drive are written, and `W` is claimed for `S`, then released
- **THEN** the store of the host holds the `v5.WorktreeClaimed` and the `v5.WorktreeReleased` of `W`, and has no backend; and neither `sluice_d1` nor `sluice_local` holds an event of a claim

#### Scenario: A claim through the real sluice host

- **WHEN** through the real `sluice host`, the process serving `S` claims `W` on `change/x` for `S`; `sluice submit main --no-wait` and `sluice submit main --check` run in `W`; `sluice host` stops and starts again and `sluice submit main --no-wait` runs in `W` again; then the process serving `S` submits `W` to `main` and releases its claim
- **THEN** the claim and the release are taken; each `sluice submit main --no-wait` in `W` exits `7` and queues nothing; the `--check` answers as in a worktree no submitter claims; the submitter's submission is queued; the store of the host holds one `v5.WorktreeClaimed` of `W` for `S` on `change/x`, and one `v5.WorktreeReleased` of `W` for `S` naming `released`; and the store of `local` holds no event of a claim
