# Spec Delta

## MODIFIED Requirements

### Requirement: The run job hands over an artifact of its run

In a pool on GitHub, the run job SHALL hand its report and the files that
its run left to the sign job as one artifact of their workflow run. The artifact SHALL end
after one day.

#### Scenario: The next job

- **WHEN** the run job ended with success
- **THEN** the sign job reads the report and the files from the
  artifact, as data

### Requirement: The workflow run holds the signed result

In a pool on GitHub, the sign job SHALL leave the signed result as the
artifact `sluice-signed` of its workflow run. The host that leads the branch
SHALL take it from there and record it whole. A run that is started
again SHALL leave a result of its own
(`the-leading-host-records-a-pools-signed-result@493f8781b50e`).

#### Scenario: A second attempt

- **WHEN** the workflow run is started again and passes
- **THEN** the lead reads the newest `sluice-signed` whose bundle the
  pool's signer signed of that very run

### Requirement: The lead keeps only a bundle that it verified

Before the lead records a pool's signed result, it SHALL verify the whole
of it against the workflow or the key that the pool's signer names. It SHALL
then record the statement and all that proves its signature in the
branch's events. What the event says
of the run SHALL equal what was signed. Where the two differ, the
result SHALL not count.

#### Scenario: A bundle of another workflow

- **WHEN** a workflow run's signed result was signed by a workflow that
  the policy does not name
- **THEN** the lead records no result from it

#### Scenario: An event that says more

- **WHEN** an event names a pass that its bundle did not sign
- **THEN** the result counts as missing
