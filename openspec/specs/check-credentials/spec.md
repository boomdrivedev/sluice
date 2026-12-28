# check-credentials Specification

## Purpose
Keeps the credentials of a computer from every check that sluice runs on
it, while the checks keep what they need: their toolchains, their caches,
their own folder and the network that the policy allows
(`a-check-never-reaches-a-credential-of-its-host`,
`an-open-run-is-never-confined-and-every-open-run-has-one-grant`).

## Requirements

### Requirement: One list names every place that a credential lies in

sluice SHALL hold one list of the places in which a computer keeps its
credentials, each with its name and the reason that no check needs it, in
`crates/sluice/src/credentials.rs`. A check's run SHALL reach none of
them under any executor: no file of the list, by its path or by a link,
nor the system's key store, nor the socket of an agent that holds keys.
The refusal SHALL stand over all else that the run's profile opens.

#### Scenario: Each place of the list

- **WHEN** a check in the sandbox, and one under the open executor, reads
  a file in each place of the list, asks a key store for a key and
  connects to an agent's socket
- **THEN** the system refuses each, and the check reads any other file of
  the home
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: Two computers with one list

- **WHEN** two computers keep one list, in two homes, one with a signing
  key of its own
- **THEN** a sandboxed run has one grant on both
  (`one_list_is_one_text_of_the_grant_wherever_the_home_is` in
  `crates/sluice/src/credentials.rs`)

### Requirement: No run is told where an agent is

A run SHALL get no variable that names an agent which holds keys,
whatever the computer's settings declare.

#### Scenario: An agent of ssh

- **WHEN** `SSH_AUTH_SOCK` is set where sluice starts, and a cache's `env`
  could set it for a run
- **THEN** the run's environment does not hold it
  (`a_given_file_is_told_to_one_repository_and_every_run_is_kept_from_the_same`
  in `crates/sluice/src/credentials.rs`)

### Requirement: The computer's settings add to the list

`[credentials] keep` of the host's own settings SHALL add its files and
folders to what no check reaches, and nothing SHALL take a place from it.
A `keep` that holds the whole home SHALL be refused, naming the key.

#### Scenario: A file of the computer's own

- **WHEN** `keep` names a file
- **THEN** the runs of every repository are kept from it
  (`a_given_file_is_told_to_one_repository_and_every_run_is_kept_from_the_same`)

### Requirement: A credential is given to one repository's checks

Each `[[credentials.give]]` of the host's own settings SHALL name a
credential made for the checks of one repository: the runs of its
`repository` alone SHALL get its `variable`, holding the path of its
`file`. sluice SHALL never read the file, and SHALL keep every open run
from the same places whatever is given. No repository's policy SHALL name
a credential.

#### Scenario: A credential made for one repository

- **WHEN** the settings give a file to one of two repositories
- **THEN** only that one's runs get the variable, and both are kept from
  the same places
  (`a_given_file_is_told_to_one_repository_and_every_run_is_kept_from_the_same`
  in `crates/sluice/src/credentials.rs`)

### Requirement: No setting gives what the list keeps

The settings SHALL be refused, naming the key, where a given `file` lies
in or holds a place that no check reaches, and where its `variable` is
one that sluice or a cache sets.

#### Scenario: A credential that cannot be given

- **WHEN** a `give` names a file of the list, of `keep` or of sluice's own
  keys
- **THEN** the settings are refused, naming the file and what holds it
  (`a_credential_the_settings_cannot_give_is_refused` in
  `crates/sluice/src/instance.rs`)

### Requirement: A check that reached for a credential is told so by its name

Where the system reports what it refused a run, on macOS, sluice SHALL
say beside the fail of a check that the run reached for a credential of
the computer, by the credential's name and the program that reached, and
never by its path or its content.

#### Scenario: A check that reads a key

- **WHEN** a check fails after it was refused a file among the keys of ssh
- **THEN** its words name the keys of ssh and the program, and not the
  file (`a_credential_that_a_run_reached_for_is_named_and_never_shown` in
  `crates/sluice/src/profiles/refusals.rs`)

### Requirement: Linux holds a run with bubblewrap

On Linux, sluice SHALL start each run in bubblewrap, found on its `PATH`,
with an empty folder over each folder of the list that is there, an empty
file over each other file or socket of it, and a view of the run's own
processes alone. It SHALL make nothing on the computer for a place that is
not there. The NixOS module SHALL install bubblewrap with sluice.

#### Scenario: What is there is hidden

- **WHEN** a folder, a file in it, a file beside it and a missing path are
  hidden
- **THEN** the folder and the file beside it are covered, once each, and
  the missing path stays missing (`bubblewrap_hides_what_is_there` in
  `crates/sluice/src/credentials.rs`)

### Requirement: What equips a checkout is held as its checks are

Each step that equips a working copy, each question that sluice asks the
runner there and the release command SHALL be kept from the same places,
since each runs the repository's own code.

#### Scenario: A toolchain

- **WHEN** a policy's `[tests] toolchain` reads a file of the list
- **THEN** the system refuses it, and the toolchain goes on without it
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential`)

### Requirement: The open executor confines nothing else

An open run that is kept from the credentials SHALL be refused nothing
else but to have a service of the system start a program for it, which
would run outside the hold. It SHALL be recorded as open, with the one
grant of every open run and no claim that it was confined.

#### Scenario: The tools of a check

- **WHEN** a check under the open executor runs git, cargo and moon
- **THEN** each runs as before
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential`)

### Requirement: A computer that cannot hold a run says so

Where the system of a computer cannot keep its credentials from a run,
the process that starts the runs SHALL say so and why, once as it starts,
and SHALL record nowhere that it did.

#### Scenario: A process that is itself in a sandbox

- **WHEN** sluice's host process starts where macOS lets it start no
  sandbox
- **THEN** its log says once that this computer's credentials are not
  kept from the checks it runs, with the system's words

### Requirement: A machine made for one run holds none

On a machine that is made for the one run and gone after it, sluice SHALL
start the run in no hold, since the machine holds no credential of
anyone's (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine`).

#### Scenario: A pool's runner

- **WHEN** a run starts on its own machine
- **THEN** its command starts as the policy writes it
  (`a_held_command_starts_under_its_profile` in
  `crates/sluice/src/credentials.rs`)
