## Why

Every run that main's lead gave timber's Actions pool on 2026-12-15
failed before it ran a check: GitHub runs `sluice pool/forge/33` to
`/41` in boomdrivedev/timber. The run job said `no run of main waits
for its job under pool/forge/35`, and the sign job `main's records hold
no revision yet`, though the lead had written the run under that claim
to `refs/sluice/state/main` on origin before it dispatched the job. A
pool's job reads a branch's records as its checkout last fetched them,
and its checkout has fetched none of them.

## The cause

Since v0.125.2 a read of a remote's records reads
`refs/sluice-fetched/<remote>/` with no fetch, and only an act's ask
fills it
(`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`).
`sluice host` asks for its acts. A pool's machine runs no `sluice host`,
and the checkout it made holds none of sluice's refs: `actions/checkout`
fetches one revision, and a CodeBuild sign build's repository is empty
but for the remote `origin`. So `sluice job run`, `job sign` and `job
record` each read empty records: no run under their claim, and no
revision of the branch. A pull request's head run met the same cause
one step sooner: `sluice-pr`'s checkout holds no revision of `main`, so
the job could not read `main`'s remote from its policy, and said `no
branch main`.

The decision says a pool's job fetches from the remote what it runs
(item 16), and
`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@31f5f6683fe2`
says a combination is on the remote before a pool's job can take a run
of it. Nothing made the job ask. The pool had never run live
(`sluices-actions-pool-is-proven-live`), and in the fakes every host
reads one copy of the records, so no test met it.

## What Changes

- **A pool's job asks every remote first.** `sluice job run`, `job
  sign` and `job record`, under a claim, a head or a CodeBuild build,
  ask each remote of their repository once before they read anything,
  through the repository's one fetcher, and read the branch, its
  records and the run their claim holds from what that ask brought.
  `job release` reads only the checkout the job kept, and asks nothing.
  A refused ask fails the command, exit 3.
- **The branch seam asks every remote.** `Branch::ask_every_remote`
  asks each of the repository's remotes as `Branch::ask` asks one,
  needing no revision of a branch to read its remote from.
- **The fakes hold a pool's machine.** `World::holds_nothing_yet` makes
  a host read none of the records a remote keeps, and makes no ask of
  one branch bring them, until it asks every remote.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-claims`: a pool's job reads the run its claim holds as the
  remote holds it.

## Out of scope

- **The workflows' pinned release.** timber's and sluice's own
  `.github/workflows/sluice.yml` and `sluice-pr.yml` install sluice
  0.126.0, which lacks this change. Each repository takes it when its
  pin moves to the release that carries it, through `sluice init
  actions --force`. A pool's sluice writes the records whole, so a
  release older than the lead's drops a field the lead's release added:
  0.126.0 drops the `made_from` and `owed_takes` that 0.133.0 writes.
  Each pin moves to the lead's release or a newer one.
- **A store home.** Once a branch's records are events in sluice's
  store (`a-branchs-records-are-events-in-sluices-store@bd11b38b9043`),
  a pool's job reads none of them. The change
  `sluice-keeps-a-branchs-records-and-signs-of-life-in-its-store-alone`
  moves the job off the records. This change reads the records where
  they are now, the remote's refs.

## Impact

- `crates/sluice-seams/src/lib.rs`: `Branch::ask_every_remote`.
- `crates/sluice/src/profiles/branches.rs`: it asks each remote.
- `crates/sluice/src/job.rs`: every command but `release` asks first.
- `crates/sluice-fakes/src/lib.rs`: `World::holds_nothing_yet`.
- `site/src/content/docs/reference/commands.md`: the job fetches every
  remote of its checkout first.
- A job's checkout fetches every branch and sluice's refs of its
  remote, one call, where it fetched one revision before.
