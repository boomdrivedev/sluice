## Purpose

Keeps what a failed check printed where its submitter can read it
through sluice, for as long as someone may still mend the failure.

## ADDED Requirements

### Requirement: The last twenty failed combinations keep their output

sluice SHALL keep the output of the failed checks of a branch's last
twenty failed combinations, private to the drive, saved before the
checkout is released. No status SHALL name a failed check without the
place of its output. A passed check SHALL keep no output.

#### Scenario: The twenty-first

- **WHEN** twenty-one combinations of `main` have failed
- **THEN** the output of the last twenty is kept

#### Scenario: The place

- **WHEN** `a:test` failed
- **THEN** the status names `a:test` with where its output is

### Requirement: A failure is read through sluice

A person SHALL read a failure's output through sluice, and not by a
fetch.

#### Scenario: Another host

- **WHEN** a check failed on `studio`, and the submitter works on
  another host of the drive
- **THEN** sluice's command prints the output there
