# Tasks

## 1. The ask of every remote

- [x] 1.1 `Branch::ask_every_remote` in `crates/sluice-seams/src/lib.rs`, asking nothing by default, and `Branches` asking each of the repository's remotes through its one fetcher (spec run-claims: "A pool's job reads its claim's run as the remote holds it", its scenario "No revision of the branch to read its remote from"). Proved by `cargo test -p sluice --lib a_repository_that_holds_nothing_reads_the_records_once_it_asks_every_remote`.
- [x] 1.2 `World::holds_nothing_yet` in `crates/sluice-fakes/src/lib.rs`: the host reads none of the records a remote keeps until its ask of every remote, which `FakeBranch` answers as one call that brings every branch, candidate and record kept on a remote. Proved by 2.1's tests, which fail without 2.1's ask.

## 2. A pool's job asks first

- [x] 2.1 `job::run` in `crates/sluice/src/job.rs` asks every remote before every command but `release` (spec run-claims: "A pool's job reads its claim's run as the remote holds it", its scenarios "Each job on a machine that holds nothing yet" and "A CodeBuild sign build's empty repository"). Proved by `cargo test -p sluice --test cli a_pools_jobs_find_the_run_of_main_their_claim_holds_on_a_machine_that_holds_nothing` and `cargo test -p sluice --test cli job_record_build_ends_the_run_with_what_the_key_signed`.
- [x] 2.2 `site/src/content/docs/reference/commands.md` says that each `sluice job` command but `release` fetches every remote of its checkout first. Proved by `vale site/src/content/docs/reference/commands.md`, with no warning.

## 3. The spec

- [x] 3.1 The change's delta spec passes the repository's check of open changes. Proved by `openspec validate a-pools-job-asks-every-remote-before-it-reads --strict` and `moon run root:changes`.
