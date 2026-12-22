# Spec Delta

## ADDED Requirements

### Requirement: A check that waits outlives the service's restart

Where the host's settings say `[daemon] managed` and the host process stops while a `sluice exec` or `sluice preview` waits for room, the command SHALL say so once, wait for the next host process, and ask it again. Where none answers within three minutes it SHALL fail as every command does there. Elsewhere it SHALL fail when the host process stops, as a command whose check runs does everywhere.

#### Scenario: The service restarts while an agent waits

- **WHEN** the host's settings say `[daemon] managed = true`, a `sluice exec main` waits on a drained host, and the service is stopped and started
- **THEN** the command says that it waits for sluice's host process, its check starts on the next one, and it exits with the check's result

#### Scenario: The service does not come back

- **WHEN** the host's settings say `[daemon] managed = true`, a `sluice exec main` waits, the service is stopped, and no host process answers for three minutes
- **THEN** the command fails, naming the socket and the setting

#### Scenario: Stopped on purpose with no service

- **WHEN** the host's settings have no `[daemon]`, a `sluice exec main` waits, and `sluice host --stop` runs
- **THEN** the command fails, saying that the host process ended, and starts none
