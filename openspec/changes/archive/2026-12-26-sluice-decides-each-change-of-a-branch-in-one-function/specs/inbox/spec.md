## MODIFIED Requirements

### Requirement: The round pushes nothing for a submission with no session

The round that decides a submission that recorded no session SHALL push
nothing, log one `pending` line, and try no more. `sluice step <branch>`
SHALL run one round of the branch's queue, and push each outcome that it
owes a pane.

#### Scenario: A failure with no session is pushed nowhere

- **WHEN** a caller runs `sluice submit main --no-wait --json` with no
  herdr variables, then `sluice step main` until submission 21 is blamed
  for `cli:test`
- **THEN** `main`'s log holds one `pending` line for 21 and no further
  attempt
