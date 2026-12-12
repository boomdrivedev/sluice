## Why

The count of a repository's calls under load drove stand-ins: a worker
that ran the core's rounds in place of sluice host's pass, a look that
always found work in play, a wait that was the scheduler's follow alone,
and no pull request intake. It counted asks of the fakes, not calls, so
the fetcher's floor and waits stood outside it, and its load ran one
submission under test with no refused call. Four reviews of the code
that landed under
`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7` found
it, and the decision's new version,
`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`, item
13, says the count drives the tool's own pass, look, wait and intake,
never a stand-in.

The same reviews found fetch code that nothing needs: `State::refresh`
and `State::hold`, which no pass, look or read calls; two asks,
`fetch_heads` and `fetch_candidates`, that the fetcher answers with one
call; a `Branch::read` that fetches under a reader's name; a header of
`pushed_refs.rs` that says every read fetches; a check before the cloud's
preview asks that reads a refusal no pass fills; and a refused fetch that
failed for a cause of sluice's own, whose words a read never gave.

## What Changes

- **The count drives sluice host's own code.** The scheduler's worker of
  the repository under load runs `pass::pass`; its look is `pass::look`,
  which `index::in_play` runs once it binds a repository; each second's
  wait is `wait_step`; and the pass's intake is the pull request
  driver's, over the fakes and a fake of GitHub. Each call to the fakes' remote goes
  through a fetcher of sluice host's own, so the count counts calls. The
  load holds two submissions under test, as `parallel = 2` lets it, one
  queued and a pull request taken in; after ten minutes the runs end,
  the remote refuses each call for three minutes, each taking twenty
  seconds, and then answers.
- **No dead fetch code.** `State::refresh` and `State::hold` go.
  `fetch_heads` and `fetch_candidates` are one ask, `fetch_work`.
  `Branch::read` is `Branch::fetch`. The header of `pushed_refs.rs` says
  only an act fetches.
- **The preview asks' check reads the refusal.** The cloud's asks of a
  repository's previews are taken only while no refusal of the
  repository's remote holds an ask back, and once the wait after it
  passes.
- **A refusal of sluice's own keeps its words.** A fetch that failed for
  a cause of sluice's stands as the remote's refusal does, and a read
  says it in its own words.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `reader-tick`: the count's load and what it drives, and a refusal of
  sluice's own read as the remote's is.

## Out of scope

- The wait after a refused fetch counted from its end, and the bound on
  the host's fetches: change
  `sluice-host-bounds-its-fetches-across-the-whole-host`. The count holds
  the calls to the floor from each one's start, as the fetcher does now.
- A preview taken for the cloud that fetches before it reads the
  revision: change `sluice-host-fetches-only-for-the-acts-it-names`.

## Impact

- `crates/sluice-seams/src/lib.rs`: `State` and `Branch`.
- `crates/sluice-core`, `crates/sluice-store`, `crates/sluice-fakes`,
  `crates/sluice-conformance`: the seams' callers and fakes; the fakes
  put each call to their remote through a test's way, `fetch_through`.
- `crates/sluice/src/profiles/`: `fetches.rs`, `pushed_refs.rs`,
  `branches.rs`, `remote_refs.rs`, `records.rs`, `local_files.rs`,
  `local_refs.rs`, `github/pulls.rs`.
- `crates/sluice/src/host_process/`: `pass.rs` (`look`), `index.rs`,
  `tasks.rs` (the preview asks' check and the count).
