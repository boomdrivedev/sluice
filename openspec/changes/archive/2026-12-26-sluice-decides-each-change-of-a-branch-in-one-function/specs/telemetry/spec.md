## ADDED Requirements

### Requirement: A signal that cannot be sent is said once

One function SHALL build the exporters of every signal, for a command
and for sluice host alike. Where an exporter cannot be built, sluice
SHALL say so in one line on stderr, with the signal and why. The command
SHALL do its work, and exit as it would with no telemetry.

#### Scenario: An address that no exporter takes

- **WHEN** a command's collector address is one that no exporter can be
  built from
- **THEN** the command does its work and exits 0, and one line on stderr
  names the signal and why
