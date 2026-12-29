# failed-check-output Specification

## Purpose

Keeps what a failed check printed where its submitter can read it
through sluice, for as long as someone may still mend the failure.

## Requirements

### Requirement: The last twenty failed combinations keep their output

sluice SHALL keep the output of the failed checks of a branch's last
twenty failed combinations on the host that ran them, saved before the
checkout is released
(`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations@6bd9c49fb96a`).
No status SHALL name a failed check without the place of its output. A
passed check SHALL keep no output.

#### Scenario: The twenty-first

- **WHEN** twenty-one combinations of `main` have failed
- **THEN** the output of the last twenty is kept

#### Scenario: The place

- **WHEN** `a:test` failed
- **THEN** the status names `a:test` with where its output is

### Requirement: The kept output names each secret that sluice knows

In the kept output, `[redacted: <variable>]` SHALL stand in the place of
each secret that sluice knows: those of its own environment, of the
host's `[[caches]]` and of what `[tests] toolchain` gave that run
(`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`). What only
looks like a secret SHALL stay in it. The digest that the record names
SHALL be of the output as it is kept.

#### Scenario: A known secret and a token's shape

- **WHEN** a failed check prints the value of `NPM_TOKEN`, which the
  toolchain gave its run, and a word shaped as a GitHub token that no
  variable holds
- **THEN** the kept output holds `[redacted: NPM_TOKEN]` and the word, and
  the digest is of those bytes
  (`a_kept_output_is_cleaned_and_its_digest_is_of_what_is_kept` in
  `crates/sluice/src/profiles/checks.rs`)

### Requirement: A copy that leaves the computer is cleaned of both

A copy of a kept output that leaves the computer, on a pull request, in
telemetry or on a remote, SHALL hold neither a secret that sluice knows
nor what only looks like one, with `[redacted]` in the place of each and
no variable named there.

#### Scenario: A kept output is copied

- **WHEN** a kept output holds `[redacted: NPM_TOKEN]` and a word shaped
  as a GitHub token, and a copy of it leaves
- **THEN** the copy holds `[redacted]` in the place of both
  (`a_kept_output_names_the_variable_and_a_copy_that_leaves_does_not` in
  `crates/sluice/src/scrub.rs`)

### Requirement: A failure is read through sluice

A person SHALL find a failure's output through sluice, and not by a
fetch. Where another host ran the check, the status SHALL name that
host.

#### Scenario: Another host

- **WHEN** a check failed on `studio`, and the submitter works on
  another host of the drive
- **THEN** the status there names the check, and `studio` as where its
  output is
