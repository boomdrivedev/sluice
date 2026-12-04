# Tasks

Each check runs through sluice: `sluice exec main -- <command>`.

## 1. The host process's log says a branch passed by once

- [x] 1.1 Add `Report::logged`, the pass's lines with their repository, in `crates/sluice/src/host_process/pass.rs`, and have `Task::pass` log it and no line for each branch passed by, in `crates/sluice/src/host_process/tasks.rs`.
- [x] 1.2 Add `World::put_file` to `crates/sluice-fakes`, a state file as a host of another release wrote it.
- [x] 1.3 Pass a repository twenty times with `main`'s state as sluice 0.93.2 wrote it. Check: `sluice exec main -- cargo test -p sluice --test reader_tick a_branch_whose_records_cannot_be_read_is_refused_alone`.

## 2. The change

- [x] 2.1 Run `openspec validate sluice-host-says-a-branch-it-cannot-read-once --strict`. Check: `sluice exec main -- moon run root:specs root:changes`.
- [x] 2.2 Run the gate's checks: `sluice exec main`.
- [x] 2.3 Archive the change with `openspec archive sluice-host-says-a-branch-it-cannot-read-once`.
