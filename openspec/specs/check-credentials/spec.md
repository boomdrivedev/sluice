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
them, under any executor: neither a file of the list, nor a file that a
link of the list leads to, nor the system's key store. The refusal SHALL
stand over everything else that the run's profile opens.

#### Scenario: Each place of the list

- **WHEN** a check in the sandbox, and one under the open executor, reads
  a file in each place of the list and asks a key store for a key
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
