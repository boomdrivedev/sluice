# Spec Delta

## ADDED Requirements

### Requirement: An inbox with no sluice host hands over nothing

`sluice inbox` SHALL start no `sluice host`. Where none answers, it SHALL hand over nothing, SHALL say that no sluice host runs, and SHALL exit 3, and each outcome SHALL stay owed. Where one answers, the inbox SHALL hand over and record as before, and `sluice host` SHALL put back no hook for it. (`a-read-of-sluice-changes-nothing`, `the-round-pushes-an-outcome-at-most-once@a0cf3c266a25`, `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms@7aafe19c8a43`)

#### Scenario: No host at a session's start

- **WHEN** no `sluice host` runs, submission 12's landing is owed to a worktree, and `sluice inbox` runs there
- **THEN** it says that no sluice host runs, exits 3, and starts none
- **AND** once a `sluice host` runs, the next `sluice inbox` in that worktree prints 12's landing
