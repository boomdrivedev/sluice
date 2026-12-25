# Spec Delta

## ADDED Requirements

### Requirement: The report names a failed settings check

Where a submission's combination failed the settings check, its report
SHALL name the settings check as what failed, with each file, line,
gate, entry and why, and SHALL list no required check as failed for it.

#### Scenario: A gate that names nothing

- **WHEN** #412 failed since the gate of `main` requires
  `#check-openspec` and no task of its tree has that tag
- **THEN** its report gives one failure, the settings check, with
  `.config/sluice.toml`, the entry's line, the gate `main`,
  `#check-openspec` and why

### Requirement: The report says a dropped check was not asked for

Where a combination's tree dropped a required check together with its
task, the report SHALL list that check as not asked for, saying that the
tree's policy drops it and no task gives it.

#### Scenario: A check removed with its task

- **WHEN** a submission that removes `old:test` and its entry lands
- **THEN** its report lists `old:test` as not asked for, and as neither
  passed nor failed
