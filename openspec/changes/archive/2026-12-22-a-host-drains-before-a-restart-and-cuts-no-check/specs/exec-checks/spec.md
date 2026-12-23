# Spec Delta

## ADDED Requirements

### Requirement: The host line says that the host is drained

While the host is drained, the host line of `sluice status` with no target and `sluice overview` SHALL end with `drained`, and SHALL stand though no run holds room or waits.

#### Scenario: A drained host with nothing running

- **WHEN** the allocation is twelve cores and 48 GiB, nothing runs or waits, and the host is drained
- **THEN** the host line stands, and ends with ` · drained`

#### Scenario: An open host with nothing running

- **WHEN** nothing runs or waits, and the host is not drained
- **THEN** no host line is printed
