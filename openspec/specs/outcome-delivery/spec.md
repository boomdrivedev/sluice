# outcome-delivery Specification

## Purpose
How a submission's outcome is delivered to the session that submitted
it: the session recorded at submit, a notice pushed into its pane by the
round that decides the outcome, a reporting wait, and the submission
marked delivered only on a carrier's word, pending until then (20, 50,
51, the C.5 worktrunk row; rule core.31; ADRs 0068, 0070).

## Requirements

### Requirement: A submission records the session that submitted it

A submit run in a herdr pane SHALL record, on the submission, the host
it ran on and the session as herdr names it: the herdr server and the
pane. A submit run in no multiplexer SHALL record no session. The
session SHALL be shown in the submission's record in `sluice wait
--json` and `sluice status --json`.

#### Scenario: A submit in a herdr pane records its pane

- **WHEN** `wt submit main --no-wait --json` runs in herdr pane `w1:p2`
  of the herdr server whose socket is `/run/herdr.sock`, on host `deneb`
- **THEN** the submission's record names host `deneb` and a session
  naming that server and pane `w1:p2`

#### Scenario: A submit outside any multiplexer records no session

- **WHEN** `sluice submit main --no-wait --json` runs with no herdr
  variables in its environment
- **THEN** the submission's record names no session

### Requirement: The round that decides an outcome pushes a notice into the submitter's pane

When a round decides a submission landed, failed or conflicted, and the
submission recorded a session on this host, the round SHALL push a
notice into that pane as a prompt to the agent there, a line opening
`[sluice]`, naming the submission's number, its branch and its outcome,
and for a landing the revision it landed as, for a failure the failed
checks or that the time limit ended it, for a conflict the submissions
it conflicts with. No other session SHALL be sent the notice.

#### Scenario: A landing is pushed into the submitting pane

- **WHEN** submission 12, submitted from herdr pane `w1:p2` on this
  host, lands on `main` as `abc1234`
- **THEN** the round prompts the agent in pane `w1:p2` once, with a line
  naming `#12`, `main`, `landed`, `abc1234` and `sluice confirm
  12:landed`

#### Scenario: A failure is pushed with its failed checks

- **WHEN** submission 13, submitted from a herdr pane on this host, is
  blamed for `cli:test`
- **THEN** the line pushed into its pane names `#13`, `failed`,
  `cli:test` and `sluice confirm 13:failed`

#### Scenario: No other pane is prompted

- **WHEN** submissions 12 and 13 are tested together and 13 is blamed
- **THEN** only 13's pane is sent the failure, and 12's pane is sent
  nothing of it

#### Scenario: A round run from another pane reaches the recorded server

- **WHEN** the round that decides submission 12 runs in a herdr pane of
  another server
- **THEN** the prompt goes to the server and pane submission 12
  recorded, and none of the round's own pane

### Requirement: The notice names the key that confirms its outcome

The line the round pushes SHALL end by naming `sluice confirm <key>` for
the outcome's key (51; record 0102).

#### Scenario: A landing's notice names its key

- **WHEN** submission 12, submitted from herdr pane `w1:p2` on this
  host, lands on `main`
- **THEN** the line pushed into pane `w1:p2` names `sluice confirm
  12:landed` after its outcome

### Requirement: A failure is handed over with what its checks printed last

Where a submission failed on a check whose output this computer keeps,
the notice the round pushes, the `notice` of `sluice inbox --json` and
of `sluice wait --json`, and the words a wait or a waiting submit
reports the failure with SHALL end with the newest lines of each failed
check's output, under the check's name. Where this computer keeps no
output of the check, the words SHALL be the notice alone.

#### Scenario: A failure ends with its check's output

- **WHEN** submission 13 from `unit-a` failed on `cli:test`, whose kept
  output ends with the line `greeting: no name given`, and `sluice inbox
  --json` runs in that worktree
- **THEN** its element's `notice` opens with the line naming `#13` and
  `cli:test` and ends with `greeting: no name given`

#### Scenario: A pool's run

- **WHEN** the check failed in a run of a pool, whose output is not on
  this computer
- **THEN** the words are the notice alone

### Requirement: The output handed over is short and holds no secret

The output handed over with a failure SHALL be at most 20 lines and 2 KB
for all of its failed checks together, and SHALL be cleaned of secrets
before it is cut, on the host that keeps it, so no reader cleans it
again.

#### Scenario: A secret in the output

- **WHEN** the last lines of the kept output hold a GitHub token
- **THEN** the words hold `[redacted]` in its place

#### Scenario: A long output

- **WHEN** the kept output of the failed check has 5 MB
- **THEN** the words hold at most its last 20 lines, and at most 2 KB of
  it

### Requirement: The output is cleaned of the secrets the host holds

Beside what reads as a secret by its shape, the output handed over SHALL
be cleaned of each secret, of any shape, that sluice's environment or the
`env` of the host's `[[caches]]` holds: the value of a variable whose
name says it is secret, a header's value as it is given and as it is
sent, with no escape and without its scheme, an address's password, and
what a part `key=value` gives a key whose name says so
(`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).

#### Scenario: A secret of no known shape

- **WHEN** a `[[caches]]` entry's `env` gives every run `CACHE_PASSWORD`,
  and the failed check printed its value split by a colour code
- **THEN** the words hold `[redacted]` in its place
  (`no_secret_the_host_gives_a_run_is_given` in
  `crates/sluice/src/failed_output.rs`)

#### Scenario: A header as it is sent

- **WHEN** `OTEL_EXPORTER_OTLP_HEADERS` gives `Authorization` the value
  `Basic%20<credentials>`, and a check prints `Authorization: Basic
  <credentials>`
- **THEN** `[redacted]` stands in the credentials' place
  (`a_header_is_known_as_it_is_sent` in `crates/sluice/src/scrub.rs`)

### Requirement: A credential changed while a run goes is taken out

What a run printed SHALL be cleaned of the secrets that it was given as it
started, as its own request holds them, and of the present ones.

#### Scenario: The settings change during a run

- **WHEN** a run starts with one value of `CACHE_PASSWORD`, the settings
  then give another, and the run prints both
- **THEN** neither is in its output
  (`a_credential_changed_while_a_run_goes_is_taken_out` in
  `crates/sluice/src/profiles/checks.rs`)

### Requirement: A secret is found in each form a tool prints it in

A secret SHALL be replaced as it was given, and where the check printed
it URL-encoded, in base64, escaped in JSON as Go, .NET, PHP and Python
write it, or split by a colour code.

#### Scenario: A secret in another form

- **WHEN** the check printed that value URL-encoded, or in base64 behind a
  user's name
- **THEN** the words hold `[redacted]` in its place
  (`a_given_secret_is_replaced_in_each_form` in
  `crates/sluice/src/scrub.rs`; `a_secret_is_known_by_each_writers_escapes`)

### Requirement: A known secret is taken out whole and first

A known secret SHALL be taken out whole, and before what only looks like
one is looked for; two that overlap SHALL leave no part of either. Of a
secret of several lines, each line of eight bytes or more SHALL be taken
out where it stands alone too, but for the first and the last line of a
private key, which every key of its kind shares.

#### Scenario: Another private key

- **WHEN** a run is given one private key and prints another of its kind
- **THEN** what is handed over holds `[redacted]` in that key's place
  (`a_known_private_key_hides_no_other_of_its_kind` in
  `crates/sluice/src/scrub.rs`)

#### Scenario: A key of several lines

- **WHEN** the host gives every run a key of several lines, and a check
  prints it whole and then with each line indented
- **THEN** neither the kept output nor what is handed over holds a line of
  it of eight bytes or more (`no_line_of_a_key_is_in_a_runs_logs` in
  `crates/sluice/src/profiles/checks.rs`;
  `each_line_of_a_known_key_is_taken_out` and
  `known_values_that_overlap_are_taken_out_whole` in
  `crates/sluice/src/scrub.rs`)

### Requirement: A secret too short to take out is named

A secret under eight bytes SHALL be replaced only where it is assigned
to its variable's name. Where the host's `[[caches]]` give one, the words
SHALL say so by the variable's name, never by its value.

#### Scenario: A secret too short to be told from a word

- **WHEN** the `env` gives `CACHE_TOKEN` a value of four bytes
- **THEN** the value is replaced in `CACHE_TOKEN=<value>` alone, and the
  words name `CACHE_TOKEN` as too short, without its value
  (`a_short_secret_is_said_by_its_name` in `crates/sluice/src/scrub.rs`)

### Requirement: The output is cleaned of what its toolchain gave the run

What a run printed SHALL be cleaned, as sluice reads it from the run's
folder and before it is kept, handed over, posted or sent, of each secret
that `[tests] toolchain` gave that run, in the same forms
(`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`). One too
short to take out SHALL be named by its variable in the output's last
line. What the toolchain gave SHALL be known from the run's folder, so a
host process that starts later knows it too.

#### Scenario: A secret that only the toolchain gives

- **WHEN** the toolchain gives a run `SHELL_PASSWORD`, no setting and no
  variable of sluice's holds its value, and a check prints it
- **THEN** the output is kept with `[redacted: SHELL_PASSWORD]` in its
  place and handed over with `[redacted]` there, after a restart of
  `sluice host` too
  (`no_secret_that_only_the_toolchain_gives_is_read` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: Such a secret inside an address, on a pull request

- **WHEN** a check prints `https://ci:<value>@files.example/a`, whose
  value the toolchain alone gave its run, and the policy posts output
- **THEN** the report holds `https://ci:[redacted]@files.example/a`
  (`a_pull_requests_report_holds_no_secret_of_the_toolchain` in
  `crates/sluice/src/profiles/checks.rs`;
  `a_toolchains_secret_is_taken_out_of_a_longer_word` in
  `crates/sluice/src/scrub.rs`)

### Requirement: The run's own shell writes what its toolchain gave it

The shell that runs a run's command, or its release's, SHALL write the
environment that the command starts in, once it has entered the toolchain,
into a file of the run's folder that its user alone reads: a toolchain can
give each shell another value.

#### Scenario: A toolchain that makes a secret anew for each shell

- **WHEN** the toolchain's script gives each shell that enters it another
  `SHELL_TOKEN`, and the run prints its own, in the sandbox or out of it
- **THEN** the output is kept with `[redacted: SHELL_TOKEN]` in its place
  (`a_secret_made_anew_by_each_shell_is_taken_out_in_the_sandbox_or_out_of_it`
  in `crates/sluice/tests/end_to_end/processes.rs`)

### Requirement: An output whose toolchain is not known is kept back

Where what the toolchain gave a run is not known, its output SHALL be
kept with a last line that says so, and what is handed over or posted
SHALL say where it is kept and hold none of it.

#### Scenario: A run of an older sluice

- **WHEN** a run's folder holds what its toolchain printed and not what
  that gave the run
- **THEN** the words say that the variables are not known and where the
  output is kept (`an_output_is_kept_back_where_its_toolchain_is_not_known`
  in `crates/sluice/src/failed_output.rs`)

### Requirement: What a run left beside its output holds no secret

The files that a run's report gives as changed, what the sandbox refused
the run, why a key or a check's files were not taken, and the file that a
refused key names SHALL be cleaned of the secrets that the run's output is
cleaned of, before they are in a result, an answer or a log
(`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`). Where what the
toolchain gave the run is not known, they SHALL say so instead.

#### Scenario: A path named for a secret

- **WHEN** the sandbox refuses a run a write to a path that holds a secret its toolchain gave it
- **THEN** the run's result names the path with `[redacted]` there (`what_a_run_left_names_no_secret_it_was_given` and `a_proofs_words_name_no_secret_the_run_was_given` in `crates/sluice/src/profiles/checks.rs`)

### Requirement: Settings that do not read keep the output back

Where the host's settings do not read, the words SHALL say where the
output is kept and hold none of it.

#### Scenario: Settings that do not read

- **WHEN** the host's settings file does not read as the failure is
  handed over
- **THEN** the words say where the output is kept, and hold none of it
  (`an_output_is_kept_back_where_the_settings_do_not_read` in
  `crates/sluice/src/failed_output.rs`)

### Requirement: No event holds the output handed over

The output SHALL be read as the outcome is handed over, and no event of
sluice's store SHALL hold it: the delivery's message, `sluice outcomes`
and `sluice status` keep the one line.

#### Scenario: The status keeps one line

- **WHEN** `sluice inbox --json` handed submission 13's failure over with
  its check's output, and `sluice status 13 --json` runs
- **THEN** its `notice` is the one line

### Requirement: An outcome is pushed once

A round SHALL push an outcome at most once: one its carrier refused
SHALL NOT be pushed again by a later round, and none SHALL be pushed for
an outcome already handed to its reader by any way, or whose delivery
its reader's position has reached. A round that stopped between a push
and its record MAY push it again under the same key.

#### Scenario: A pending outcome is not pushed again

- **WHEN** the push for submission 15 was refused, and three later
  rounds run on `main`
- **THEN** no later round prompts any pane for submission 15, and the
  log holds one `pending` line for it

#### Scenario: An outcome already delivered is not pushed

- **WHEN** `sluice inbox` in submission 17's worktree handed over its
  landing before the round that would push it
- **THEN** the round prompts no pane for 17, and 17's `delivery` holds
  the one hand-over by `inbox`

#### Scenario: An outcome a confirmation passed is not pushed

- **WHEN** submission 18 from `unit-a` lands on `main`, and before the
  round that would push it `unit-a` confirms a later delivery on `main`
- **THEN** the round prompts no pane for 18

### Requirement: A wait marks nothing that is not its own to deliver

A wait that reports an outcome whose delivery its reader's position has
reached SHALL report it as it stands and record nothing. A wait on
another worktree's submission, or one that ends undecided, SHALL record
no hand-over and move no position.

#### Scenario: A wait on another's submission marks nothing

- **WHEN** `sluice wait 13` runs in worktree `unit-b` and reports
  submission 13, submitted from `unit-a`, failed
- **THEN** 13's `delivery` holds no hand-over by `wait`

#### Scenario: A wait reads an outcome already delivered

- **WHEN** `unit-a` confirmed `12:landed`, and the session then runs
  `sluice wait 12 --json`
- **THEN** it reports 12 landed with its `delivery` as it stood, and
  records nothing

### Requirement: A wait where no files are checked out reads as a worktree on its branch

A wait or a waiting submit run in a folder with no files checked out, a
bare repository or a git directory, SHALL read whose its submission is
as the worktree on the branch the folder's `HEAD` names would, reading
neither the folder's files nor `HEAD`'s commit, and SHALL hand over what
that worktree's wait would, and nothing else. It SHALL NOT fail, nor
say an outcome stays owed, because no files are checked out (2, 51;
record 0099).

#### Scenario: Another worktree's landing read in the git directory

- **WHEN** submission 12 from worktree branch `unit-a` landed and is
  owed, and `sluice wait 12` runs in the repository's git directory,
  whose `HEAD` names `main`
- **THEN** it reports 12 landed and exits 0, says nothing of 12 owed, of
  `git status` or of files checked out, and records nothing; `sluice
  inbox` in `unit-a`'s worktree then hands it over

#### Scenario: The git directory's own landing

- **WHEN** submission 12 from worktree branch `unit-a` landed and is
  owed, and `sluice wait 12` runs with `SLUICE_AGENT` `agent-a` and no
  multiplexer in `unit-a`'s own git directory, which has no files
  checked out and whose `HEAD` names `unit-a`
- **THEN** it reports 12 landed, 12's `delivery` holds a hand-over by
  `wait`, and the host's log says 12's hand-over by `wait` reached
  `agent-a`

#### Scenario: A HEAD whose branch has no commit

- **WHEN** submission 12 landed, and `sluice wait 12` runs in a folder
  with no files checked out whose `HEAD` names a branch with no commit
- **THEN** it reports 12 landed and exits 0, says nothing of what it
  could not read, and records nothing

### Requirement: A repository with no files checked out is read with no git status

The worktrunk driver SHALL read a repository with no files checked out,
a bare repository or a checkout's git directory, with no `git status`,
as holding nothing beyond its commits and naming no path (2).

#### Scenario: A bare clone

- **WHEN** the driver reads the session of a bare clone, or of a
  checkout's git directory while the checkout holds an untracked file
- **THEN** it runs no `git status`, and reads nothing held beyond the
  commits and no path

### Requirement: A hand-over is recorded on its carrier's word and confirms nothing

A hand-over SHALL be committed as a `v4.Handover` in its delivery's
store by `weir-delivery`'s `deliver` only when a carrier handed the
outcome over, by its way: `notice` (herdr took the prompt),
`pull-request` (the driver posted it), `inbox` or `wait`. It SHALL leave
the outcome owed unless its call says its reader confirms on receipt.
An outcome not handed over SHALL stay owed with none, and one `pending`
line in the branch's log saying why in the carrier's words (51; weir
103, 109).

#### Scenario: A notice taken into the pane

- **WHEN** herdr takes the prompt for submission 12 into pane `w1:p2`
- **THEN** 12's `delivery` is `owed`, with one hand-over by `notice`,
  and the host's log says 12's hand-over by `notice` reached `w1:p2`

#### Scenario: A submission outside any multiplexer

- **WHEN** submission 14, which recorded no session, lands
- **THEN** no pane is prompted, 14's `delivery` is `owed` with no
  hand-over, and the branch's log has one `pending` line for 14

#### Scenario: A refused prompt records nothing

- **WHEN** herdr refuses the prompt for submission 15 with `agent is
  blocked`
- **THEN** 15's `delivery` holds no hand-over, and the branch's log has
  one `pending` line for it holding `agent is blocked`

#### Scenario: A session on another host is not prompted from this one

- **WHEN** the round that decides submission 16 runs on a host other
  than the one 16 recorded
- **THEN** no pane is prompted, and 16's `delivery` holds no hand-over

### Requirement: The log says where each hand-over reached

`sluice host` SHALL say each hand-over on its log as one line naming
the repository, the branch, the submission, the key, the way and where
it reached, the pane, the request, the path or the agent; and each
confirmation as one line naming the submission, the key, the reader and
who confirmed it: `confirm`, `operator`, `resubmission`, a wait or a post
(`sluice-says-where-a-hand-over-reached-on-the-hosts-log`). The branch's log SHALL hold neither, and no store
SHALL hold where a hand-over reached.

#### Scenario: A collect outside any multiplexer

- **WHEN** `sluice inbox` runs with no multiplexer in worktree
  `/w/unit-a` and hands over submission 12's landing
- **THEN** the host's log holds a line naming #12, `12:landed`, `inbox`
  and `/w/unit-a`, `main`'s log holds no `handed` line, and no event of
  the store holds `/w/unit-a`

### Requirement: A pull request's post confirms on receipt

The pull request driver's post of an outcome on its request SHALL be a
hand-over by `pull-request` that confirms on receipt: the hand-over and
the request's confirmation SHALL be committed to the delivery's store
as one act, since the request keeps the post for whoever reads it (51,
C.5).

#### Scenario: A request's landing is posted

- **WHEN** the pull request driver posts submission 20's landing on
  pull request 41
- **THEN** 20's `delivery` is `done`, its reader `pull/41`, with one
  hand-over by `pull-request` and its confirmation, and `sluice inbox`
  in a worktree on the request's head branch gives nothing of 20

#### Scenario: A post that fails

- **WHEN** the post of submission 21's blame on pull request 42 fails
  and the driver answers that it did not deliver it
- **THEN** 21 stays owed to `pull/42` with no hand-over

### Requirement: A wait hands over its own submission's outcome

When `sluice wait`, a waiting `sluice submit` or `wt submit` reports an
owed landed, failed or conflicting submission whose reader the waiting
worktree reads as (its branch, or the request opened from it), it SHALL
record a hand-over by `wait` once its report is written, and leave the
outcome owed. With `--confirm`, the call SHALL commit the reader's
confirmation with the hand-over as one act. `wt submit` SHALL do so for
a landing whose worktree it removes, since the worktree goes with it.

#### Scenario: A waiting submit hands over its landing

- **WHEN** `sluice submit main --json` in worktree `/w/unit-a`, with no
  multiplexer, waits and reports submission 12 landed
- **THEN** 12's `delivery` is `owed` with one hand-over by `wait`, and
  `sluice inbox` in that worktree then hands 12 over again

#### Scenario: A wait that confirms on receipt

- **WHEN** `sluice wait 12 --confirm --json` in worktree `unit-a`
  reports submission 12 landed
- **THEN** 12's `delivery` holds a hand-over by `wait` and `unit-a`'s
  confirmation, and `sluice inbox` in that worktree prints nothing of 12

#### Scenario: wt submit removes a landed worktree

- **WHEN** `wt submit main` in worktree `unit-a` reports submission 12
  landed and removes the worktree
- **THEN** 12's `delivery` holds a hand-over by `wait` and `unit-a`'s
  confirmation

#### Scenario: wt submit reports a blame

- **WHEN** `wt submit main` in worktree `unit-a` reports submission 13
  blamed, and keeps the worktree
- **THEN** 13's `delivery` is `owed` with one hand-over by `wait`

### Requirement: A notice's push holds no inbox

A round SHALL decide to push an outcome from what its store holds, and SHALL record what became of the push after it. `sluice inbox`, a wait's hand-over, a confirmation and a submit SHALL NOT wait for the push. Where `sluice inbox` hands over an outcome while its push runs, the outcome SHALL hold both hand-overs. (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`)

#### Scenario: An inbox during a push

- **WHEN** the push of `12:landed` into its submitter's pane has not been answered, and `sluice inbox` runs in submission 12's worktree
- **THEN** the inbox gives `12:landed` before the push ends, and once the push is taken 12's `delivery` holds one hand-over by `inbox` and one by the push
  (`an_inbox_waits_for_no_push_of_a_notice` in `crates/sluice-core/src/step.rs`)

#### Scenario: A confirmation during a push

- **WHEN** 12's reader confirms `12:landed` while its push runs, and the push is then taken
- **THEN** 12's outcome stays confirmed at the time of that confirmation, with no hand-over by the push, and no later round pushes it
  (`a_confirmation_during_a_push_stands` in `crates/sluice-core/src/step.rs`)
