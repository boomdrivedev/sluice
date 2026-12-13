# Tasks

Each slow check runs through sluice: `sluice exec main -- <command>`.

## 1. One reading of the host's system

- [x] 1.1 A conformance test fails on main: under a policy whose signer `sessions` may claim `macos-arm64` alone, on a macOS host, a pass that `sluice exec` records does not prove the gate's replay of the same key, and the landing reads `#gate` unsigned. Check: `cargo test -p sluice-conformance --test peers a_pass_a_worktrees_run_signs_proves_the_gates_replay_on_its_system`.
- [x] 1.2 `record_session` in `crates/sluice-core/src/session.rs` writes the system that `home_system` reads at the plan's revision, which is the reading the gate's run uses, and writes none where the policy names no system for the host (spec: "Every result records its system"). Check: the test of 1.1 passes, and `cargo test -p sluice-core -p sluice-conformance -p sluice-fakes` and `cargo test -p sluice --lib --test exec` pass.
- [x] 1.3 A conformance test fails on main: a pass a host signs on no system backs a macOS host's replay of the key. The run reads the replay proven, and the landing reads `#gate` not signed and blames the submission with nothing run again. Check: `cargo test -p sluice-conformance --test peers a_signed_pass_on_no_system_proves_no_replay_on_a_named_one`.
- [x] 1.4 `read` in `crates/sluice-core/src/verdict.rs` reads a signed line on the system its signer claimed, and only a line of the host's own files that names none on the host's system (spec: "A claim counts only when its signer may make it"). Check: the test of 1.3 passes, and `cargo nextest run -p sluice -E 'not test(sandbox) and not test(speed)'` passes but for `refused_alone::status_amend_and_withdraw_answer_as_when_every_branch_reads`, whose span compare fails on main on this host too.
- [x] 1.5 A unit test across both readers fails on main: a run's end and the landing of the same combination give one verdict on a replay that only a worktree's signed pass can prove, proven where the pass names the host's system and unproven by both where it names none. On main the run's end reads it proven and the landing does not. Check: `cargo test -p sluice-core --lib a_runs_end_and_its_landing_agree_on_a_replay_only_a_session_pass_proves`.
- [x] 1.6 `ResultLine::system_as_read` in `crates/sluice-core/src/records.rs` is the one reading of a result's system. `read` in `crates/sluice-core/src/verdict.rs` and `unsigned_checks` in `crates/sluice-core/src/step.rs` call it for every comparison of a result's system and every claim check, and the landing passes the host's system that `home_system` reads at the branch's revision (design, decision 2). Check: the tests of 1.1, 1.3 and 1.5 pass, and so do `cargo test -p sluice-core -p sluice-conformance -p sluice-fakes`.
- [x] 1.7 The state reference says that a signed result names the system the policy names for the host that ran it, for `sluice exec` and for a combination's run, under `any` where it names none, and that every host reads a signed result on the system it names, in `site/src/content/docs/reference/state.md`. Check: `vale site/src/content/docs/reference/state.md` gives no warning.

## 2. The change

- [x] 2.1 Run `openspec validate a-hosts-results-name-its-system-one-way --strict`, and the gate. Check: `sluice exec main`.
- [x] 2.2 Archive the change with `openspec archive a-hosts-results-name-its-system-one-way`.
