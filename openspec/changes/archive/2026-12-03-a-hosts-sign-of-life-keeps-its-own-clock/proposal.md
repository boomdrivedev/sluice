## Why

A host's live claims lapse while it is alive. A host's sign of life is
written only inside its rounds, and `sluice host`'s pass releases the
abandoned checkouts and then runs one branch's round at a time. A long
release or a long round leaves the sign of life standing, and another
host's lead lapses this host's claims. afterthought found it on a client's machine,
and boomdrive-design confirmed it on sluice main 730b7e1a: on
chuck-sluice-alpha, on 2026-12-02, a pass of 13 s was thrown away. That
breaks `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`.

## What Changes

- `sluice host` shows a host's sign of life on a clock of its own, at
  most half the sign-of-life bound apart, while the repository has work
  in play, whatever a round or a release takes. It shows the sign of
  life that the last round showed, with its room and its time read
  afresh. Each round still shows it too.
- A host writes its sign of life one write at a time on each remote, so
  the one on its own clock and a round's never push the ref at once.
- `sluice host` releases the places whose worktree is gone and the
  previews nobody can use apart from its passes, one release at a time,
  begun at a pass. A long release holds no round. The pass after the
  release ends says what it released first. A round of `sluice host`'s
  pass releases none of them itself. A round of `sluice step` releases
  them as before, one at a time with the release apart. Where `sluice
  host` passes only when asked, each pass releases first itself.

## Capabilities

### Modified Capabilities

- `run-claims`: a host's sign of life keeps its own clock, at most half
  the bound apart, whatever a round or a release takes.
- `held-worktrees`: the next pass of `sluice host` releases a removed
  worktree, apart from its rounds.
- `preview-release`: `sluice host` releases a preview nobody can use
  apart from its rounds.

## Impact

- `crates/sluice-core`: `SignOfLife`, `Sluice::showing`,
  `Sluice::show_alive_again` and `Sluice::releasing_apart`.
- `crates/sluice/src/host_process/tasks.rs`: the worker's keeper and its
  release apart from the passes.
- `crates/sluice/src/host_process/pass.rs`: the pass tells what the
  release apart freed; `pass::release` is that release.
- `crates/sluice/src/profiles/remote_refs.rs`: one beat at a time.
- `crates/sluice/src/host_process/mod.rs` is unchanged.
