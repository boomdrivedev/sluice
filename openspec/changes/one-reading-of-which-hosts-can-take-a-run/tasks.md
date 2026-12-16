# Tasks

## 1. One reading of the hosts

- [x] 1.1 `Sluice::live_hosts` and `LiveHost::takes` in `crates/sluice-core/src/step.rs`, with `runs_of`, which `Sluice::runs_system` reads through too, and `pool_for`; `launch_on_pools` counts a host's room for a run only where `LiveHost::takes` says it can take it, and `takeable` asks the same (spec run-claims: "Runs go to standing hosts before pools", and "A live host can take a run of its systems that it has not turned down", its scenarios "The host with room turned the run down" and "A host's systems name the run's"). Proved by `cargo test -p sluice-conformance --test engine a_host_that_turned_the_run_down_leaves_it_to_the_pool` and `cargo test -p sluice-conformance --test peers a_host_whose_systems_name_the_runs_takes_it_before_the_pool`, which fail without it, and by the suites `engine`, `peers` and `run_life`, unchanged.
- [x] 1.2 `site/src/content/docs/guides/pools.md` says that a host that turned a run down leaves it to the pool, and that a host's `[runs] systems` counts. Proved by `vale site/src/content/docs/guides/pools.md`, with no warning.

## 2. The spec

- [x] 2.1 The change's delta spec passes the repository's check of open changes. Proved by `openspec validate one-reading-of-which-hosts-can-take-a-run --strict`, and by `moon run root:changes`, which names nothing of this change.
