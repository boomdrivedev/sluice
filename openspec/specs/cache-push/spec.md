# cache-push Specification

## Purpose
Lets a repository name, in one line of its policy, the command that
pushes the files a run's checks made to the cache, for every branch, on a
host and on a pool alike
(`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`).

## Requirements

### Requirement: The policy names the push to the cache in [cache]

The policy SHALL accept a table `[cache]` with one key, `push`, the
command that pushes a run's files, a string that holds `{folder}` where
the command takes the folder of those files. A `[cache]` with no `push`,
a `push` that is no string or holds no `{folder}`, and any other key
SHALL be refused, naming `[cache]` and the key.

#### Scenario: A push for every branch

- **WHEN** `.config/sluice.toml` has `[cache]` with
  `push = "scripts/push-cache {folder}"`
- **THEN** the policy reads that command as the repository's push

#### Scenario: A table with no push

- **WHEN** `[cache]` is empty
- **THEN** the policy is refused, and the message names `[cache]` and
  `push`

#### Scenario: A push that takes no folder

- **WHEN** `[cache]` has `push = "scripts/push-cache"`
- **THEN** the policy is refused, and the message names `[cache] push`
  and `{folder}`

#### Scenario: A push that is no string

- **WHEN** `[cache]` has `push = true`, or `push` as a list of words
- **THEN** the policy is refused, and the message names `[cache] push`

#### Scenario: A key it does not take

- **WHEN** `[cache]` has a `push` and `pull = "x"`
- **THEN** the policy is refused, and the message names `[cache]` and
  `pull`

### Requirement: A policy that names a push gates as one that names none

sluice SHALL give each branch of a policy that names a push the gate it
has where the policy has no `[cache]`.

#### Scenario: The same policy with and without the table

- **WHEN** two policies differ only in that one has `[cache]` with a
  `push`
- **THEN** each branch has the same gate, systems, signers and places
  under both, and neither warns of anything the other does not

### Requirement: A run pushes its files and its signed result once, after the signing

Each run of a branch that pushes its runs' files SHALL end with these
steps, on a computer and in a pool alike: its checks, the signing, the
policy's push once, and the record. The push SHALL get a folder with the
files and the signed result, as `signed-result.json`. A run whose checks
made no file SHALL run no push
(`a-run-takes-the-same-steps-on-every-machine@3b672e481dce`).

#### Scenario: A run on a computer

- **WHEN** a host's run of `#1`'s combination passed `cli:build`, which
  made a file, and `main`'s policy names a push
- **THEN** the host signs the result, runs the command once with a folder
  that holds the file and `signed-result.json`, and then records the run

#### Scenario: A run in a pool

- **WHEN** the same run ends in a pool
- **THEN** its sign job signs, runs the command once with a folder of the
  same form, and then hands the signed result to the lead

#### Scenario: No file

- **WHEN** a run's checks declare no outputs
- **THEN** no push runs, and the run is recorded with its signed result

### Requirement: A branch pushes its runs' files where its results count signed

A branch SHALL push its runs' files where its policy names a push and its
gate counts signed results. A branch with no signers or no remote has no
signed result to push, so it SHALL push nothing, whatever `[cache]` says,
and its landing commits SHALL say `none`.

#### Scenario: A branch that only one computer has

- **WHEN** the policy names a push, and `scratch` is on no remote
- **THEN** a run for `scratch` pushes nothing, and its passes count as
  before

### Requirement: An agent's own run and a pull request's own run push nothing

A run of `sluice exec` and the run of a pull request's own head SHALL push
nothing. The record SHALL say so, and their passes of a check that makes
files SHALL answer nothing on a branch that pushes its runs' files. Their
passes of every other check SHALL count as on any branch.

#### Scenario: An agent tested first

- **WHEN** an agent's `sluice exec main` passed `cli:build` and
  `cli:lint`, and the same tree is submitted
- **THEN** the combination's run runs `cli:build` with no saved answer,
  and takes `cli:lint`'s

### Requirement: A file holds nothing of what its check printed

The file of a check that sluice pushes SHALL hold nothing of what the check
printed, and the pass SHALL name the digest of the file as the push gets it
(`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`, point 2).

#### Scenario: The runner's archive holds a log

- **WHEN** `cli:build` made a file and printed a line, and the runner's
  archive holds both
- **THEN** the push gets a file with what `cli:build` made alone, whose
  digest the pass names, and the runner's own archive keeps the log
  (`a_checks_file_holds_nothing_of_what_it_printed` in
  `crates/sluice/src/profiles/moon.rs`)

### Requirement: The files of a run are those that its passed checks made

sluice SHALL take the files of each check that ran in the run and passed,
whatever its other checks came to, once each process of the run has ended.
It SHALL take regular files alone and follow no link. A check that
declares outputs and left no file SHALL have no pass. A check answered
from the runner's cache SHALL name no file.

#### Scenario: A run with a failed check

- **WHEN** `cli:build` passed and left its file, and `cli:test` failed
- **THEN** `cli:build`'s file is pushed, and both results are signed

#### Scenario: A link in place of a file

- **WHEN** `cli:build` passed, and left a link where its file belongs
- **THEN** nothing is pushed of it, and it has no outcome, with why

#### Scenario: A process that outlives its check

- **WHEN** a check leaves a process that goes on writing its file
- **THEN** the process is ended before the file is taken

### Requirement: A host takes a run's files into a folder of its own

A host SHALL copy a run's files into a folder that no check can write. The
copy SHALL be able to read only what the run's checks could read, and to
write that folder alone. A file that moon keeps by digest SHALL be read only
as a regular file inside moon's store, every link followed, and taken only
with the digest and the size that moon's manifest gives it.

#### Scenario: A file that the check could not read

- **WHEN** a check of a sandboxed run puts in place of its file a link to
  a file that its sandbox does not open
- **THEN** the copy cannot read it, and the check has no pass

#### Scenario: A credential of the computer

- **WHEN** a run's files are copied, under the sandbox or under the open
  executor
- **THEN** the copy is kept from each credential that the run was kept from
  (`the_copy_of_a_runs_files_reaches_no_credential` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A check of a later run

- **WHEN** another run starts while the files of the first are pushed
- **THEN** it cannot write the folder that is pushed

### Requirement: The push is the branch's own, and no check can reach it

On a host the push SHALL run outside the run's executor, in a checkout of
the branch's current revision, and its command SHALL be that of the policy
there. No combination SHALL change the command that pushes its own files.

#### Scenario: Work that changes the push

- **WHEN** `#1` changes `[cache] push`, and its combination's run ends on a
  host
- **THEN** the command of `main`'s policy runs, in a checkout of `main`

### Requirement: A pass counts only after its push

A host SHALL record a run that made files only after its push exited 0. A
signature whose push did not finish SHALL be thrown away. The push SHALL
hold up no other work of the branch.

#### Scenario: The host stops between the signing and the push

- **WHEN** `sluice host` stops after it signed and before the push ended,
  and starts again
- **THEN** no record holds the first signature, the run is signed and
  pushed again, and it is recorded once

#### Scenario: A slow registry

- **WHEN** the push of `#1`'s run takes two minutes
- **THEN** another combination of the branch starts and lands meanwhile
  where it may, and the status shows `#1`'s run as running

### Requirement: A failed push gives a run no outcome

A push that exits with another status than 0, that takes longer than 15
minutes, or that would write more than 2 GiB of files SHALL be a failed
push. A host SHALL record the run as lost, `push failed`, with what the
command said, and sign nothing of it. It SHALL count toward the runs in a
row and blame nobody. In a pool the job SHALL fail and its claim lapse.

#### Scenario: The registry refuses

- **WHEN** the push of a host's run exits 1 and says "quota exceeded"
- **THEN** the run is lost with those words, no signed result of it is
  recorded, and a follow-up run holds its checks

#### Scenario: Three in a row

- **WHEN** the push fails for `main + #1`'s run and for each follow-up,
  three runs in a row
- **THEN** no further run starts, `#1` fails, and it is told each check
  with the push's words

#### Scenario: More than 2 GiB

- **WHEN** the files of one run are 3 GiB
- **THEN** no command runs, and the run is lost with the size and the bound

### Requirement: A failed push's words hold no secret

What a push that failed said SHALL be cleaned, on the computer that ran
it and before it is cut, of the secrets that a failed check's output is
cleaned of, in the same forms
(`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
Where the host's settings do not read, its words SHALL say that what it
said is not shown.

#### Scenario: The registry's refusal repeats a password

- **WHEN** the push exits 1 and prints a value that the host's
  `[[caches]]` give every run as `CACHE_PASSWORD`
- **THEN** the run's record and a pool job's log hold `[redacted]` in its
  place (`a_failed_pushs_words_hold_no_secret` in
  `crates/sluice/src/run_push.rs`)

### Requirement: A saved answer of a run whose push failed does not count

The runner can still hold the answers of a run whose push failed. A run that
finds them there SHALL count none of them, since no record holds the run
that they are of, and SHALL NOT count toward the runs in a row. A follow-up
run SHALL then hold those checks with no saved answer.

#### Scenario: The runner still holds the lost run's answers

- **WHEN** the push of a run failed, and the follow-up run answers each
  check from what the runner saved
- **THEN** no answer of it counts, it pushes nothing, and the next run
  holds those checks with no saved answer

### Requirement: The branch's records say whether a run pushed

The record of a run whose results name files SHALL say whether the run
pushed them and its signed result. For a run of a pool on GitHub, the lead
SHALL read that from the policy at the commit that GitHub names as the
workflow run's own, and never from what the job says. A record that does
not say it SHALL read as not pushed.

#### Scenario: A policy that names no push

- **WHEN** a run's `cli:build` passed, and the policy names no push
- **THEN** its signed result names the file and its digest, and the record
  says that nothing was pushed

#### Scenario: The workflow's own commit names no push

- **WHEN** `bolt/x`'s policy names a push, and the workflow ran from a
  commit of `main` whose policy names none
- **THEN** the record says that the run pushed nothing

### Requirement: A pool that does not push gets no run of a check that makes files

Where a branch pushes its runs' files, and the policy that a pool's
workflow runs from names no push, the lead SHALL start no run of a check
that makes files on that pool. The submission SHALL say so, and name the
file of the default branch where the line belongs. Once that file names
the push, the run SHALL go to the pool.

#### Scenario: The default branch has no line yet

- **WHEN** `bolt/x`'s policy names a push, `main`'s names none, and
  `cli:build` may run only on the pool `forge`
- **THEN** no job starts for it, and `#1`'s status says that `forge` runs
  from `main`, whose `.config/sluice.toml` names no `[cache] push`

#### Scenario: The line lands

- **WHEN** `main`'s `.config/sluice.toml` names the push
- **THEN** the next round starts the job
