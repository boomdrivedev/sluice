# Tasks

## 1. One reading of a result's system

- [x] 1.1 `verdict::system_of` reads a result's system as the one it names, or the host's own where it names none, and `verdict::read` reads through it. `choose_landing` passes the host's own system to `unsigned_checks`, which reads each result's system, its signer's claim of it and the proof of each replay through `system_of` (spec run-signing: "A landing reads a result's system as its round does", its scenario "A replay proven by a pass that names no system"). Proved by `cargo test -p sluice-core --lib a_landing_reads_a_pass_naming_no_system_as_the_round_does`.

## 2. The spec

- [x] 2.1 The change's delta spec passes the repository's check of open changes. Proved by `moon run root:changes`.
