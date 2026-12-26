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

### Requirement: A failure is read through sluice

A person SHALL find a failure's output through sluice, and not by a
fetch. Where another host ran the check, the status SHALL name that
host.

#### Scenario: Another host

- **WHEN** a check failed on `studio`, and the submitter works on
  another host of the drive
- **THEN** the status there names the check, and `studio` as where its
  output is
