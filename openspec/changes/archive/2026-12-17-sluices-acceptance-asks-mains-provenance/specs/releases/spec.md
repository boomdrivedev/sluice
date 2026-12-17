## MODIFIED Requirements

### Requirement: A version is accepted on the pool's verdicts of the archives

`.config/timber.toml`'s `[acceptance]` SHALL require main's provenance
of every artifact and a verdict of each `cli:dist-<system>` by the
signer `forge`, the workflow identity of `.github/workflows/sluice.yml`
on `main`, which claims only those verdicts. The signer `main`, the
workflow identity of `.github/workflows/ci.yml` on `main`, claims
provenance and promotions and no verdict. main's counted provenance
tells each archive's output, so each is asked its own task's verdict
alone.

#### Scenario: The acceptance

- **WHEN** `root:release` reads both policies
- **THEN** `[acceptance]` requires main's provenance and a verdict of
  each output's task by `forge`, whose workflow and branch are those of
  sluice's `[signers.forge]`

#### Scenario: Another workflow as the verdicts' signer

- **WHEN** timber's `[signers.forge]` names `.github/workflows/ci.yml`
- **THEN** `root:release` fails, naming `forge` and both workflows

#### Scenario: An acceptance that asks no provenance

- **WHEN** timber's `[acceptance]` requires no provenance by `main`
- **THEN** `root:release` fails, saying that it requires no provenance
  by main
