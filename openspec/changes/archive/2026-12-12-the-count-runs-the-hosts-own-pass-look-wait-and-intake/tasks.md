# Tasks

## 1. No dead fetch code

- [x] 1.1 `State::refresh` and `State::hold` leave the seam and every profile, the fakes and the store's `Recorded`; `fetch_heads` and `fetch_candidates` are one ask, `State::fetch_work`, which a round and a forecast make where a head or a combination is lacking, and the fakes count as a fetch where the branch is on a remote. Tests that asked through `refresh` ask through `fetch_work`, a refused ask its error (spec: "A refused ask waits, and leaves each branch read as last fetched"). Proved by `cargo nextest run -p sluice --lib -E 'test(/profiles::(records|remote_refs|fetches|pushed_refs)::/)'` and `cargo nextest run -p sluice-fakes -p sluice-conformance -p sluice-core`.
- [x] 1.2 `Branch::read` is `Branch::fetch`; a caller that reads a branch in the host's own refs reads it `held`; `PushedRefs`' fetch of one branch outside the floor is `fetch_alone`, and the intake's seam that fetches each branch once is `FetchedOnce`. Proved by the runs of 1.1 and `cargo nextest run -p sluice --lib -E 'test(/profiles::(local_refs|branches|github::pulls)::/) | test(/protect/)'`.
- [x] 1.3 The header of `crates/sluice/src/profiles/pushed_refs.rs` says only an act asks the remote, through the repository's one fetcher, every other read reads the tracking refs as the last ask left them, and a refused write fetches its branch alone. Proved by reading it against `PushedRefs::ask`, `fetch_ref` and `leased`.

## 2. The refusal

- [x] 2.1 The fetcher keeps a refusal of sluice's own, in its own words, as it keeps the remote's, and `PushedRefs::refusal` gives it as a read that could not be made, so a stale read says it (spec: "A refused ask waits, and leaves each branch read as last fetched", its scenario "An ask that fails for a cause of sluice's"). Proved by `cargo nextest run -p sluice --lib -E 'test(/a_refusal_of_sluices_own_keeps_its_words$/)'`.
- [x] 2.2 The worker takes the cloud's asks of the repository's previews only where `Branches::holds_back` finds no refusal of a remote of the repository whose wait stands, the fetcher's `holds_back` (spec: "The cloud's asks of previews wait out a refusal"). Proved by `cargo nextest run -p sluice --lib -E 'test(/a_refused_ask_holds_asks_back_for_its_wait$/) | test(/host_process::pass::/)'`.

## 3. The count drives sluice host's own code

- [x] 3.1 `pass::look` is the host's look over a bound sluice, which `index::in_play` runs once it binds a repository.
- [x] 3.2 The fakes put each call to their remote through a test's way, `World::fetch_through`, each call one fetch that brings every branch and candidate.
- [x] 3.3 `under_load_a_repository_asks_its_remote_only_for_an_act` in `crates/sluice/src/host_process/tasks.rs` drives the scheduler with a worker whose pass is `pass::pass` and a look that is `pass::look`, the pull request driver over a fake of GitHub, a wait's step by `wait_step`, and each call to the fakes' remote through a `Fetcher`; its load is the spec's (spec: "sluice host asks a remote only for an act", both scenarios; "The count drives sluice host's own code"). Proved by `sluice exec <base>`, whose gate runs `cli:count`, and by a pass made to ask the remote failing the test at second 10.

## 4. The spec

- [x] 4.1 The change's delta spec passes `openspec validate --strict` and the repository's check of open changes. Proved by `openspec validate the-count-runs-the-hosts-own-pass-look-wait-and-intake --strict` and `moon run root:changes`.
