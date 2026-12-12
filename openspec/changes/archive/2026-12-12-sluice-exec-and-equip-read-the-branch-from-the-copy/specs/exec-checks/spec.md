## ADDED Requirements

### Requirement: exec says how old this host's copy of the branch is
For a branch on a remote, `sluice exec` SHALL say first, once it does
not refuse the run, `read <branch> at <revision> from this host's copy: `
and the copy's words as the overview says them, `<remote> as fetched at
<began>` or `<remote> never fetched on this host`, with the first line
of a refusal that stands. `--json` SHALL give `copy`, as an entry of the
overview's `copies`, or `null` for a branch in this host's own refs
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: A branch on a remote
- **WHEN** `main` is on `origin`, this host's last answered fetch of `origin` began at `2026-12-12T09:58:02Z` with `main` at `c41e8f2`, and `sluice exec main` runs
- **THEN** its first line is `read main at c41e8f2 from this host's copy: origin as fetched at 2026-12-12T09:58:02Z`, and under `--json` its document's `copy` is `{"remote": "origin", "began": "2026-12-12T09:58:02Z", "ended": <ended>, "refused": null}` (`exec_says_how_old_the_copy_is` in `crates/sluice/tests/exec.rs`)

#### Scenario: A refusal that stands
- **WHEN** a later fetch of `origin` was refused with `remote: Repository not found.`, and `sluice exec main` runs
- **THEN** its first line ends ` · its last fetch was refused: remote: Repository not found.`, and the run goes on (`exec_says_how_old_the_copy_is`)

#### Scenario: A branch in this host's own refs
- **WHEN** `main` is on no remote, and `sluice exec main --json` runs
- **THEN** it says no line of a copy, and its document's `copy` is `null` (`exec_says_how_old_the_copy_is`)

#### Scenario: A run carried through a hand-over
- **WHEN** a host process passes a run of `sluice exec main --json` on `origin` on at a hand-over, and the next one follows it on
- **THEN** the run's document gives the `copy` it was started under; a run passed on by an older host process, which kept no copy, gives `null` (`where_an_exec_had_got_reads_back_as_written` in `crates/sluice/src/host_process/commands.rs`)

### Requirement: exec's forecast forms on what this host last fetched
`sluice exec`'s forecast SHALL form on the branch's revision its run is
held to and on the submissions and combinations as this host last
fetched them, and SHALL fetch nothing. Where this host lacks a
submission's head or a combination it would form on, exec SHALL form no
forecast, say nothing of one, give `forecast` as `null`, and run as it
would otherwise
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: Another host's submission this host lacks
- **WHEN** `main` is on `origin`, another host queued `#4` on it, this host's records name `#4` but this host lacks `#4`'s head, and `sluice exec main --json` runs
- **THEN** nothing is fetched, the document's `forecast` is `null`, and the checks run and decide the exit (`exec_forms_no_forecast_on_work_this_host_lacks` in `crates/sluice/tests/exec.rs`)

#### Scenario: Work this host holds
- **WHEN** this host holds the head of every submission queued on `main`, one of which changed `a.txt` differently from the worktree's head, and `sluice exec main` runs
- **THEN** it says `would conflict: a.txt with #<n> (<agent>, <worktree>)`, nothing is fetched, and the checks run (`exec_forms_no_forecast_on_work_this_host_lacks`)
