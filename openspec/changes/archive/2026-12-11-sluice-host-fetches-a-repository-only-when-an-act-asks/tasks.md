# Tasks

## 1. One fetcher for each repository and remote

- [x] 1.1 `crates/sluice/src/profiles/fetches.rs` keeps one `Fetcher` for each repository's canonical common git directory and remote in the process (design.md D1). An ask while a call is under way joins it and gets its answer; an ask within `FLOOR`, 10 seconds, of the last call's start gets that call's answer; after a refused call the remote goes unasked for one floor, doubled at each further refusal in a row, to `LONGEST_WAIT`, a minute, and an answered call sets the wait back to the floor; a call that panics ends its flight as a refusal. Its clock is tokio's (spec: "Asks within the floor make one call", "A refused ask leaves each branch read as last fetched"). Proved by `cargo test -p sluice --lib fetches::tests`.
- [x] 1.2 `PushedRefs::ask` makes design.md D2's one fetch with `--prune` through the fetcher, and `PushedRefs::refusal` gives the refusal that stands. `Branch::read` of a branch on a remote is that ask and its tracking ref, naming the branch in a refusal; `Branch::held` reads the tracking ref alone; a leased push the remote took sets the tracking ref, and one it refused at the ref fetches the branch at once (spec: "Asks within the floor make one call"). Where the host has no `refs/remotes/<remote>/HEAD`, the ask reads the remote's HEAD with `git ls-remote --symref`, one time in each hour at most, and points the ref at its branch (spec: "An ask sets the remote's HEAD where the host has none"). Proved by `cargo test -p sluice --lib an_ask_fetches_every_branch_and_the_records_in_one_call` and `the_remotes_head_is_read_once_an_hour_where_unset`.

## 2. The records read the copy

- [x] 2.1 `RemoteRefs` reads a branch's state, the runs and the signs of life from the refs the last ask fetched, and fetches none; a write whose lease the remote refused fetches its ref again; an add and a count take the copy first and fetch again only after a refused lease; a branch is stale while the fetcher's refusal stands; `fetch_heads` and `fetch_candidates` ask; `Records::branches` lists the copy with no `git ls-remote`; `State::refresh` asks each remote through its fetcher (design.md D4; spec remote-records: "The branch's state is one ref written only from the version read", "A round that read the state last fetched advances nothing"). Proved by `cargo test -p sluice --lib reads_call_no_remote`, `a_rounds_read_fetches_nothing`, `a_round_reads_the_state_as_last_asked` and `a_refused_ask_is_stale_with_why`.

## 3. A round asks only where it acts

- [x] 3.1 `Branch::ask` is a seam method, answered by the router for the branch's remote, a branch in the host's own refs needing none, and by the fakes as one counted fetch that brings every branch kept on a remote (design.md D3). Proved by `cargo test -p sluice --lib under_load_a_repository_asks_its_remote_only_for_an_act`.
- [x] 3.2 In `crates/sluice-core/src/step.rs`, `Sluice::acts` reads whether a round acts (design.md D5); a round that acts, and `sluice step`'s round, asks the branch's remote before it reads anything, the push of a landing asks again within the floor, and every round reads the branch as held; a round asks for heads and combinations only where it lacks one; `release_rules` and `landed_as` read the branch as held (spec remote-branch: "Every round reads the branch from its remote"; reader-tick: "sluice host asks a remote only for an act"). Proved by `cargo test -p sluice --lib under_load_a_repository_asks_its_remote_only_for_an_act`.

## 4. No reading asks

- [x] 4.1 In `crates/sluice/src/host_process/`, a pass, a look and `sluice step`'s round ask no remote; `Worker::pass` and the look lose their ask, the reading marks their last ask and the ask due, and `Tasks::due` goes; the look at a repository no worker holds is due once a minute, at once after a command's change; the minute's backstop runs from the last reading's start; a reading carries the refusal that stands (design.md D6; spec reader-tick: "An idle tick starts no process", "A tick fetches a branch only to act on it"). Proved by `cargo test -p sluice --lib an_idle_repository_is_looked_at_once_a_minute` and `under_load_a_repository_asks_its_remote_only_for_an_act`.

## 5. The gate counts the calls

- [x] 5.1 `crates/sluice/moon.yml`'s `count` task runs the count's tests, in a target folder of its own, tagged `check-static`, and `.moon/workspace.yml` says so (design.md D7; spec reader-tick: "The gate counts the calls to a remote under load"). Proved by `sluice exec main -- moon run cli:count`, and the target folder by `cargo test -p sluice --test gate_targets`.

## 6. The site and the specs

- [x] 6.1 The site's `reference/commands.md`, `reference/configuration.md`, `guides/github.md` and `guides/pull-requests.md` say that only a round that forms or lands, and a submit, fetch, that asks within 10 seconds share one fetch, and the waits after a refusal. Proved by `vale site/src/content/docs/reference/commands.md site/src/content/docs/reference/configuration.md site/src/content/docs/guides/github.md site/src/content/docs/guides/pull-requests.md`, with no warning.
- [x] 6.2 The change's delta specs pass the repository's check of open changes. Proved by `moon run root:changes`.
